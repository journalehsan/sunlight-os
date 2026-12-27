use std::time::{Duration, Instant};

use rappid_rabbit::{
    css::StyleContext,
    document_canvas::{browser_canvas, RABBIT_FONTS},
    dom_fixture::{FixtureKey, FixtureSession},
    form::FormState,
    render::DocumentRenderState,
};
use serde::Serialize;
use serde_json::{json, Value};
use sunlight_http::ParsedUrl;
use sunlight_js::{Error, ErrorKind};
use sunlight_ui::{Point, Rect};

use crate::{
    inspect,
    model::{
        Check, Fixture, Job, Key, Outcome, Primitive, Problem, Report, ResourceStatus, Source,
        Step, Viewport, CAPABILITIES,
    },
    resources::Local,
    visual,
};

pub fn run(job: &Job) -> Report {
    let started = Instant::now();
    let mut report = Report::new(&job.fixture);
    let status = job.fixture.validate().and_then(|()| {
        let missing: Vec<_> = job
            .fixture
            .requires
            .iter()
            .filter(|name| !CAPABILITIES.contains(&name.as_str()))
            .map(|name| format!("required capability {name:?} is unavailable"))
            .collect();
        if !missing.is_empty() {
            report.unsupported.extend(missing);
            return Err(Problem::unsupported(
                "fixture needs unavailable capabilities",
            ));
        }
        run_document(job, &mut report)
    });
    if let Err(problem) = status {
        report.problem(problem);
        skip(&job.fixture, &mut report);
    }
    report
        .timings_us
        .insert("engine_fixture_total", started.elapsed().as_micros());
    let usage = crate::process::usage();
    if let Some((memory, user, system)) = usage {
        report.measurements["peak_process_rss_bytes"] = json!(memory);
        report.measurements["cpu_user_us"] = json!(user);
        report.measurements["cpu_system_us"] = json!(system);
    }
    report
}

fn run_document(job: &Job, report: &mut Report) -> Result<(), Problem> {
    let fixture = &job.fixture;
    let mut local = Local::new(&job.root, fixture.budget.clone(), job.loopback_port)?;
    let started = Instant::now();
    let (base, html) = match &fixture.document {
        Source::File(path) => (Local::base(path)?, local.document(path)?),
        Source::Inline { inline } => (Local::base("inline.html")?, inline.as_bytes().to_vec()),
        Source::Loopback { loopback } => local.http_document(loopback)?,
    };
    if html.len() > fixture.budget.document_bytes {
        return Err(Problem::blocked("document exceeds its byte budget"));
    }
    let document_url = rappid_rabbit::format_url(&base);
    report.document = Some(document_url.clone());
    report
        .timings_us
        .insert("document_load", started.elapsed().as_micros());
    let text = std::str::from_utf8(&html)
        .map_err(|error| Problem::fail(format!("HTML is not UTF-8: {error}")))?;
    let started = Instant::now();
    let dom = golden_fish::parse_html_document(text, golden_fish::ParseLimits::default())
        .map_err(|error| Problem::fail(error.to_string()))?;
    report
        .timings_us
        .insert("html_parse_and_dom_build", started.elapsed().as_micros());
    let sheets = local.stylesheets(&dom, &base, fixture.viewport.width);
    let started = Instant::now();
    let styles = StyleContext::build_with_viewport(&dom, &sheets, fixture.viewport.width);
    report
        .timings_us
        .insert("initial_style_resolution", started.elapsed().as_micros());
    let images = local.images(&dom, &styles, &sheets, &base);
    let mut state = DocumentRenderState::new_with_images(
        1,
        document_url,
        dom,
        styles,
        fixture.viewport.size(),
        &RABBIT_FONTS,
        images,
    );
    report
        .timings_us
        .insert("initial_layout", state.render_timings.layout.as_micros());
    report.timings_us.insert(
        "initial_retained_scene_build",
        state.render_timings.scene_build.as_micros(),
    );
    let mut forms = FormState::new();
    forms.build_from_dom(&state.dom);
    for (id, control) in forms.controls {
        state.patch_control(id, &control, false, &RABBIT_FONTS);
    }
    let mut page = Page {
        state,
        base,
        local,
        session: None,
        script_eval: Duration::ZERO,
        script_lex: Duration::ZERO,
        script_parse: Duration::ZERO,
        script_execute: Duration::ZERO,
        script_attempts: Vec::new(),
        event_turn: Duration::ZERO,
        completion_turn: Duration::ZERO,
        mutation_flush: Duration::ZERO,
        viewport_update: Duration::ZERO,
        scroll_y: fixture.render.as_ref().map_or(0, |v| v.scroll_y),
        script_load_used: false,
    };
    let mut reviewed_resources = Vec::new();
    let mut stop = false;
    for step in &fixture.steps {
        if stop {
            report.record(not_run("step", step, step_expected(step)));
        } else if let Step::Check { assertion } = step {
            report.record(inspect::assertion(
                &page.state,
                assertion,
                &page.local.resources,
                &mut reviewed_resources,
            ));
        } else if let Step::Eval {
            source,
            expected,
            error,
        } = step
        {
            let check = page.eval_check(step, source, expected.as_ref(), error.as_deref());
            stop = check.outcome != Outcome::Pass;
            report.record(check);
        } else {
            let transitions = page.step(step);
            let check = match transitions {
                Ok(observed) => check_step(step, Outcome::Pass, observed, None),
                Err(Problem(outcome, detail)) => {
                    stop = true;
                    let observed = if matches!(step, Step::RunScripts) {
                        json!({"scripts": &page.script_attempts})
                    } else {
                        Value::Null
                    };
                    check_step(step, outcome, observed, Some(detail))
                }
            };
            report.record(check);
        }
    }
    for assertion in &fixture.assertions {
        let check = if stop {
            not_run(
                "assertion",
                assertion,
                inspect::assertion_expected(assertion),
            )
        } else {
            inspect::assertion(
                &page.state,
                assertion,
                &page.local.resources,
                &mut reviewed_resources,
            )
        };
        report.record(check);
    }
    let pending = page
        .session
        .as_ref()
        .map_or(0, FixtureSession::pending_completions);
    if pending > 0 {
        report.problem(Problem::blocked(format!(
            "{pending} fixture callback(s) await explicit completion"
        )));
    }
    for (index, resource) in page.local.resources.iter().enumerate() {
        if resource.status != ResourceStatus::Loaded && !reviewed_resources.contains(&index) {
            let outcome = if resource.status == ResourceStatus::Invalid {
                Outcome::Fail
            } else {
                Outcome::Blocked
            };
            report.problem(Problem(
                outcome,
                format!(
                    "{} resource {:?}: {:?}: {}",
                    resource.kind,
                    resource.url,
                    resource.status,
                    resource.detail.as_deref().unwrap_or_default()
                ),
            ));
        }
    }
    report.diagnostics.append(&mut page.local.diagnostics);
    for feature in &page.state.diagnostics.unsupported {
        report
            .unsupported
            .push(format!("Rabbit render diagnostic: {feature}"));
    }
    if page
        .state
        .layout_geometry
        .iter()
        .any(|b| b.detail.display == rappid_rabbit::layout::Display::Other)
    {
        report
            .unsupported
            .push("one or more layout boxes use Rabbit's fallback display mode".into());
    }
    report.viewport = Viewport {
        width: page.state.viewport.w,
        height: page.state.viewport.h,
    };
    if let Some(view) = &job.view {
        match inspect::output(
            &page.state,
            view,
            job.selector.as_deref(),
            &page.local.authored_sheets,
        ) {
            Ok(value) => report.inspection = value,
            Err(problem) => report.problem(problem),
        }
    }
    if let Some(visual_config) = &fixture.render {
        if stop && !visual_config.capture_on_step_failure {
            report.record(not_run("visual", visual_config, json!("render completed")));
        } else {
            let result = job
                .output
                .as_deref()
                .ok_or_else(|| Problem::blocked("PNG output path is unavailable"))
                .and_then(|output| {
                    visual::run(
                        &page.state,
                        visual_config,
                        page.scroll_y,
                        output,
                        job.diff.as_deref(),
                        &page.local,
                        report,
                    )
                });
            if let Err(Problem(outcome, detail)) = result {
                report.record(Check {
                    phase: "visual",
                    request: json!(visual_config),
                    expected: json!("render completed"),
                    observed: Value::Null,
                    outcome,
                    detail: Some(detail),
                });
            }
        }
    }
    report.timings_us.extend([
        ("stylesheet_parsing", page.local.css_time.as_micros()),
        ("resource_read", page.local.read_time.as_micros()),
        ("loopback_http", page.local.http_time.as_micros()),
        ("image_decode", page.local.decode_time.as_micros()),
        ("sunjs_evaluate", page.script_eval.as_micros()),
        ("sunjs_lex", page.script_lex.as_micros()),
        ("sunjs_parse", page.script_parse.as_micros()),
        (
            "sunjs_execute_and_checkpoint",
            page.script_execute.as_micros(),
        ),
        ("fixture_input_turn", page.event_turn.as_micros()),
        ("fixture_completion_turn", page.completion_turn.as_micros()),
        (
            "fixture_eval_dom_and_controls_flush",
            page.mutation_flush.as_micros(),
        ),
        ("viewport_update", page.viewport_update.as_micros()),
    ]);
    report.measurements = json!({
        "document_bytes": html.len(), "resource_bytes": page.local.resources.iter().map(|r| r.bytes).sum::<usize>(),
        "dom_arena_nodes": page.state.dom.node_count(), "connected_dom_nodes": inspect::walk(&page.state.dom, [page.state.dom.root()]).count(),
        "styled_elements": (0..page.state.dom.node_count()).filter(|&id| page.state.styles.style_for(id).is_some()).count(),
        "layout_boxes": page.state.layout_geometry.len(), "retained_scene_objects": page.state.diagnostics.object_count,
        "decoded_image_objects": page.state.diagnostics.image_count, "image_placeholders": page.state.diagnostics.placeholder_count,
        "dom_revision": page.state.dom_revision, "layout_runs": page.state.executed_layout_runs(),
        "scene_generation": page.state.scene_generation, "pending_fixture_callbacks": pending,
    });
    if let Some(mut session) = page.session.take() {
        let before = session_counts(&session);
        let active_rss = crate::process::resident_bytes();
        session
            .close_for_diagnostics()
            .map_err(|error| js_problem(&error))?;
        let after = session_counts(&session);
        drop(session);
        report.measurements["script_session"] = json!({
            "before_close": before,
            "after_close": after,
            "resident_worker_bytes_before_close": active_rss,
            "resident_worker_bytes_after_drop": crate::process::resident_bytes(),
        });
    }
    report.resources = page.local.resources;
    Ok(())
}

struct Page {
    state: DocumentRenderState,
    base: ParsedUrl,
    local: Local,
    session: Option<FixtureSession>,
    script_eval: Duration,
    script_lex: Duration,
    script_parse: Duration,
    script_execute: Duration,
    script_attempts: Vec<Value>,
    event_turn: Duration,
    completion_turn: Duration,
    mutation_flush: Duration,
    viewport_update: Duration,
    scroll_y: u32,
    script_load_used: bool,
}

fn session_counts(session: &FixtureSession) -> Value {
    let [objects, environments, wrappers, listeners, completions, jobs, collection_bytes, child_collections] =
        session.diagnostic_counts();
    json!({
        "objects": objects, "environments": environments, "wrappers": wrappers,
        "listeners": listeners, "pending_completions": completions, "pending_promise_jobs": jobs,
        "retained_collection_bytes": collection_bytes, "child_collections": child_collections
    })
}

impl Page {
    fn session(&mut self) -> Result<(&mut FixtureSession, &mut DocumentRenderState), Problem> {
        if self.session.is_none() {
            self.session =
                Some(FixtureSession::new(&self.state).map_err(|error| js_problem(&error))?);
        }
        Ok((
            self.session.as_mut().expect("fixture session initialized"),
            &mut self.state,
        ))
    }

    fn evaluate(
        &mut self,
        source: &str,
        name: &str,
    ) -> Result<
        (
            sunlight_js::JsResult<sunlight_js::Value>,
            sunlight_js::EvalTimings,
        ),
        Problem,
    > {
        let (session, state) = self.session()?;
        let started = Instant::now();
        let result = session.evaluate_named(state, source, name, &RABBIT_FONTS);
        let total = started.elapsed();
        let (stages, flush) = session.last_evaluation_timings();
        self.script_eval += total.saturating_sub(flush);
        self.script_lex += stages.lex.unwrap_or_default();
        self.script_parse += stages.parse.unwrap_or_default();
        self.script_execute += stages.execute.unwrap_or_default();
        self.mutation_flush += flush;
        Ok((result, stages))
    }

    fn eval_check(
        &mut self,
        step: &Step,
        source: &str,
        expected: Option<&Primitive>,
        error: Option<&str>,
    ) -> Check {
        let evaluation = if expected.is_some() && error.is_some() {
            Err(Problem::fail(
                "eval cannot expect both a primitive and an error",
            ))
        } else {
            self.evaluate(source, "<fixture expression>")
        };
        let (outcome, observed, detail) = match evaluation {
            Ok((Ok(value), _)) => {
                let observed = primitive(value);
                let matches = error.is_none()
                    && expected.is_none_or(|expected| observed.as_ref() == Some(expected));
                let outcome = if matches {
                    Outcome::Pass
                } else {
                    Outcome::Fail
                };
                let observed =
                    observed.map_or_else(|| json!({"kind": "object"}), |value| json!(value));
                (outcome, observed, None)
            }
            Ok((Err(observed), stages)) => {
                let outcome = if error == Some(js_kind(observed.kind)) {
                    Outcome::Pass
                } else {
                    js_problem(&observed).0
                };
                let detail = (outcome == Outcome::Unsupported).then(|| observed.to_string());
                (outcome, js_error(&observed, stages), detail)
            }
            Err(Problem(outcome, detail)) => (outcome, Value::Null, Some(detail)),
        };
        check_step(step, outcome, observed, detail)
    }

    fn run_scripts(&mut self) -> Result<Value, Problem> {
        if self.script_load_used {
            return Err(Problem::fail(
                "run_scripts can only be used once per document",
            ));
        }
        self.script_load_used = true;
        let scripts: Vec<_> = inspect::walk(&self.state.dom, [self.state.dom.root()])
            .filter(|&id| self.state.dom.tag_name(id) == Some("script"))
            .collect();
        let mut executed = Vec::new();
        for id in scripts {
            let dom = &self.state.dom;
            if !inspect::walk(dom, [dom.root()]).any(|node| node == id) {
                continue;
            }
            let script_type = dom
                .get_attribute(id, "type")
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase();
            if script_type == "module" {
                return Err(Problem::unsupported(
                    "module script scheduling is unavailable",
                ));
            }
            if !matches!(
                script_type.as_str(),
                "" | "text/javascript"
                    | "application/javascript"
                    | "text/ecmascript"
                    | "application/ecmascript"
            ) {
                continue;
            }
            let (source, name) = if let Some(raw) = dom.get_attribute(id, "src") {
                if dom.get_attribute(id, "async").is_some()
                    || dom.get_attribute(id, "defer").is_some()
                {
                    return Err(Problem::unsupported(
                        "async and defer script scheduling are unavailable",
                    ));
                }
                let resolved = Local::resolve(&self.base, raw, false);
                let Some((url, bytes)) = self.local.load(raw, resolved, "script", 256 * 1024)
                else {
                    return Err(Problem::blocked(format!(
                        "script {raw:?} could not be loaded"
                    )));
                };
                match String::from_utf8(bytes) {
                    Ok(source) => (source, url),
                    Err(_) => {
                        self.local.invalidate_last("script is not UTF-8");
                        return Err(Problem::fail(format!("script {raw:?} is not UTF-8")));
                    }
                }
            } else {
                (
                    dom.element_text_content(id).unwrap_or_default(),
                    format!("<inline script node {id}>"),
                )
            };
            let (result, stages) = self.evaluate(&source, &name)?;
            let error = result.as_ref().err().map(|error| js_error(error, stages));
            self.script_attempts
                .push(json!({"node": id, "source": name, "error": error}));
            result.map_err(|error| js_problem(&error))?;
            executed.push(json!({"node": id, "source": name}));
        }
        Ok(json!({"executed": executed, "scripts": &self.script_attempts}))
    }

    fn step(&mut self, step: &Step) -> Result<Value, Problem> {
        match step {
            Step::RunScripts => self.run_scripts(),
            Step::Click { selector } => {
                let node = inspect::select_one(&self.state.dom, selector)?;
                self.click(node)
            }
            Step::ClickAt { x, y } => {
                let viewport = self.state.viewport;
                let id = browser_canvas(Rect::new(0, 0, viewport.w, viewport.h))
                    .with_scene(&self.state.current_scene)
                    .with_scroll_y(self.scroll_y)
                    .hit_test(Point::new(*x, *y))
                    .map(|hit| hit.owner_node_id.0 as usize)
                    .ok_or_else(|| Problem::fail("canvas hit test found no target"))?;
                self.click(id)
            }
            Step::Key { key } => self.key(key.fixture()),
            Step::Text { text } => {
                if text.chars().count() > 256 || text.chars().any(char::is_control) {
                    return Err(Problem::fail(
                        "text input must be at most 256 non-control characters",
                    ));
                }
                for ch in text.chars() {
                    self.key(FixtureKey::Text(ch))?;
                }
                Ok(json!({"characters_dispatched": text.chars().count()}))
            }
            Step::Complete { success } => {
                let (session, state) = self.session()?;
                let started = Instant::now();
                let result = session.complete(state, *success, &RABBIT_FONTS);
                let pending = session.pending_completions();
                self.completion_turn += started.elapsed();
                if !result.map_err(|error| js_problem(&error))? {
                    return Err(Problem::fail("no fixture callback was queued"));
                }
                Ok(json!({"pending_callbacks": pending}))
            }
            Step::Resize { width, height } => {
                let viewport = Viewport {
                    width: *width,
                    height: *height,
                };
                viewport.validate()?;
                let started = Instant::now();
                let changed = self
                    .state
                    .update_for_viewport(viewport.size(), &RABBIT_FONTS);
                self.viewport_update += started.elapsed();
                self.scroll_y = self
                    .scroll_y
                    .min(self.state.current_scene.max_scroll_y(*height));
                Ok(json!({"viewport": viewport, "reflow": changed}))
            }
            Step::Scroll { y } => {
                self.scroll_y =
                    (*y).min(self.state.current_scene.max_scroll_y(self.state.viewport.h));
                Ok(json!({"scroll_y": self.scroll_y}))
            }
            Step::Settle => {
                let pending = self
                    .session
                    .as_ref()
                    .map_or(0, FixtureSession::pending_completions);
                if pending > 0 {
                    return Err(Problem::blocked(format!(
                        "{pending} explicit fixture callbacks remain pending"
                    )));
                }
                Ok(
                    json!({"pending_callbacks": 0, "mode": "synchronous local resources and completed fixture turns"}),
                )
            }
            Step::PointerMove { .. } => Err(Problem::unsupported(
                "fixture pointer-move dispatch is unavailable",
            )),
            Step::AdvanceTime { .. } => Err(Problem::unsupported(
                "browser timers and virtual time are unavailable",
            )),
            Step::Navigate { .. } => Err(Problem::unsupported(
                "fixture-driven navigation is unavailable",
            )),
            Step::Check { .. } | Step::Eval { .. } => unreachable!("runner handles these steps"),
        }
    }

    fn click(&mut self, node: usize) -> Result<Value, Problem> {
        let (session, state) = self.session()?;
        let started = Instant::now();
        let result = session.click(state, node, &RABBIT_FONTS);
        let revision = state.dom_revision;
        self.event_turn += started.elapsed();
        result.map_err(|error| js_problem(&error))?;
        Ok(json!({"target_node": node, "dom_revision": revision}))
    }

    fn key(&mut self, key: FixtureKey) -> Result<Value, Problem> {
        let (session, state) = self.session()?;
        let started = Instant::now();
        let result = session.key(state, key, &RABBIT_FONTS);
        let revision = state.dom_revision;
        self.event_turn += started.elapsed();
        result.map_err(|error| js_problem(&error))?;
        Ok(json!({"dom_revision": revision}))
    }
}

impl Key {
    fn fixture(self) -> FixtureKey {
        match self {
            Self::Backspace => FixtureKey::Backspace,
            Self::Delete => FixtureKey::Delete,
            Self::Left => FixtureKey::Left,
            Self::Right => FixtureKey::Right,
            Self::Home => FixtureKey::Home,
            Self::End => FixtureKey::End,
            Self::Tab => FixtureKey::Tab(false),
            Self::ShiftTab => FixtureKey::Tab(true),
            Self::Enter => FixtureKey::Enter,
            Self::Space => FixtureKey::Space,
            Self::Escape => FixtureKey::Escape,
            Self::Up => FixtureKey::Up,
            Self::Down => FixtureKey::Down,
        }
    }
}

fn primitive(value: sunlight_js::Value) -> Option<Primitive> {
    use sunlight_js::Value::*;
    Some(match value {
        Undefined => Primitive::Undefined,
        Null => Primitive::Null,
        Boolean(value) => Primitive::Boolean(value),
        Number(value) if value.is_finite() => Primitive::Number(value),
        number @ Number(_) => Primitive::NonFinite(number.display()),
        String(value) => match std::string::String::from_utf16(&value) {
            Ok(value) => Primitive::String(value),
            Err(_) => Primitive::Utf16(value),
        },
        Object(_) => return None,
    })
}

fn js_kind(kind: ErrorKind) -> &'static str {
    match kind {
        ErrorKind::Syntax => "syntax",
        ErrorKind::Reference => "reference",
        ErrorKind::Type => "type",
        ErrorKind::Range => "range",
        ErrorKind::Limit => "limit",
        ErrorKind::Unsupported => "unsupported",
        ErrorKind::Exception => "exception",
    }
}

fn js_error(error: &Error, stages: sunlight_js::EvalTimings) -> Value {
    let stage = if stages.execute.is_some() {
        "execute"
    } else if stages.parse.is_some() {
        "parse"
    } else if stages.lex.is_some() {
        "lex"
    } else {
        "admission"
    };
    json!({
        "error": js_kind(error.kind), "message": error.message,
        "stage": stage,
        "source": error.source, "line": error.line, "column": error.column, "offset": error.offset,
        "thrown": error.thrown.clone().and_then(primitive)
    })
}

fn js_problem(error: &Error) -> Problem {
    if error.kind == ErrorKind::Unsupported {
        Problem::unsupported(error.to_string())
    } else {
        Problem::fail(error.to_string())
    }
}

fn step_expected(step: &Step) -> Value {
    match step {
        Step::Eval {
            expected: Some(expected),
            ..
        } => json!(expected),
        Step::Eval {
            error: Some(error), ..
        } => json!({"error": error}),
        Step::Check { assertion } => inspect::assertion_expected(assertion),
        _ => Value::Null,
    }
}

fn check_step(step: &Step, outcome: Outcome, observed: Value, detail: Option<String>) -> Check {
    Check {
        phase: "step",
        request: json!(step),
        expected: step_expected(step),
        outcome,
        observed,
        detail,
    }
}

pub fn not_run(phase: &'static str, request: &impl Serialize, expected: Value) -> Check {
    Check {
        phase,
        request: json!(request),
        expected,
        outcome: Outcome::NotRun,
        observed: Value::Null,
        detail: Some("a dependent operation stopped before this check".into()),
    }
}

pub fn skip(fixture: &Fixture, report: &mut Report) {
    for step in &fixture.steps {
        report.record(not_run("step", step, step_expected(step)));
    }
    for assertion in &fixture.assertions {
        report.record(not_run(
            "assertion",
            assertion,
            inspect::assertion_expected(assertion),
        ));
    }
    if let Some(visual) = &fixture.render {
        report.record(not_run("visual", visual, json!("render completed")));
    }
}
