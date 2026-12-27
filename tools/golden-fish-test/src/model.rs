use std::{collections::BTreeMap, path::PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const CAPABILITIES: &[&str] = &[
    "html",
    "dom",
    "css",
    "layout",
    "flex",
    "media_width",
    "png",
    "local_resources",
    "loopback_http",
    "sunjs",
    "sunjs_jobs",
    "dom_mutation",
    "click",
    "keyboard",
    "form_events",
    "explicit_completion",
    "resize",
    "scroll_paint",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Outcome {
    #[default]
    Pass,
    NotRun,
    Unsupported,
    Blocked,
    Fail,
    Timeout,
}

impl Outcome {
    pub fn exit(self) -> u8 {
        match self {
            Self::Pass => 0,
            Self::Fail => 1,
            Self::Unsupported | Self::Blocked | Self::NotRun => 3,
            Self::Timeout => 4,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Problem(pub Outcome, pub String);

impl Problem {
    pub fn fail(message: impl Into<String>) -> Self {
        Self(Outcome::Fail, message.into())
    }

    pub fn blocked(message: impl Into<String>) -> Self {
        Self(Outcome::Blocked, message.into())
    }

    pub fn unsupported(message: impl Into<String>) -> Self {
        Self(Outcome::Unsupported, message.into())
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Viewport {
    pub width: u32,
    pub height: u32,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            width: 800,
            height: 600,
        }
    }
}

impl Viewport {
    pub fn validate(self) -> Result<(), Problem> {
        if !(1..=2048).contains(&self.width) || !(1..=2048).contains(&self.height) {
            return Err(Problem::fail("viewport dimensions must be in 1..=2048"));
        }
        Ok(())
    }

    pub fn size(self) -> sunlight_ui::Size {
        sunlight_ui::Size::new(self.width, self.height)
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Source {
    File(String),
    Inline { inline: String },
    Loopback { loopback: String },
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Budget {
    pub timeout_ms: u64,
    pub document_bytes: usize,
    pub resource_bytes: usize,
    pub resource_count: usize,
    pub address_space_mib: u64,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            timeout_ms: 5000,
            document_bytes: 512 * 1024,
            resource_bytes: 4 * 1024 * 1024,
            resource_count: 32,
            address_space_mib: 384,
        }
    }
}

impl Budget {
    pub fn validate(&self) -> Result<(), Problem> {
        let limits = Self::default();
        for (limit, value, max) in [
            ("timeout_ms", self.timeout_ms, 30_000),
            (
                "document_bytes",
                self.document_bytes as u64,
                limits.document_bytes as u64,
            ),
            (
                "resource_bytes",
                self.resource_bytes as u64,
                limits.resource_bytes as u64,
            ),
            ("resource_count", self.resource_count as u64, 64),
        ] {
            if value == 0 || value > max {
                return Err(Problem::fail(format!("{limit} must be in 1..={max}")));
            }
        }
        if !(96..=768).contains(&self.address_space_mib) {
            return Err(Problem::fail("address_space_mib must be in 96..=768"));
        }
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fixture {
    pub id: String,
    pub document: Source,
    #[serde(default)]
    pub viewport: Viewport,
    #[serde(default)]
    pub budget: Budget,
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default)]
    pub steps: Vec<Step>,
    #[serde(default)]
    pub assertions: Vec<Assertion>,
    #[serde(default)]
    pub render: Option<Visual>,
}

impl Fixture {
    pub fn validate(&self) -> Result<(), Problem> {
        if self.id.is_empty() || self.id.len() > 128 {
            return Err(Problem::fail("fixture ID must be 1..=128 bytes"));
        }
        self.viewport.validate()?;
        self.budget.validate()?;
        if self.steps.len() > 128 || self.assertions.len() > 256 {
            return Err(Problem::fail(
                "fixture exceeds 128 steps or 256 final assertions",
            ));
        }
        if let Some(visual) = &self.render {
            if !matches!(visual.max_differing_fraction, 0.0..=1.0) {
                return Err(Problem::fail("max_differing_fraction must be in 0..=1"));
            }
            if visual.reference.is_none()
                && (visual.channel_tolerance > 0 || visual.max_differing_fraction > 0.0)
            {
                return Err(Problem::fail("comparison tolerance requires a reference"));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Step {
    RunScripts,
    Eval {
        source: String,
        #[serde(default)]
        expected: Option<Primitive>,
        #[serde(default)]
        error: Option<String>,
    },
    Click {
        selector: String,
    },
    ClickAt {
        x: i32,
        y: i32,
    },
    Key {
        key: Key,
    },
    Text {
        text: String,
    },
    Complete {
        success: bool,
    },
    Resize {
        width: u32,
        height: u32,
    },
    Scroll {
        y: u32,
    },
    Settle,
    Check {
        assertion: Assertion,
    },
    PointerMove {
        x: i32,
        y: i32,
    },
    AdvanceTime {
        ms: u64,
    },
    Navigate {
        url: String,
    },
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Key {
    Backspace,
    Delete,
    Left,
    Right,
    Home,
    End,
    Tab,
    ShiftTab,
    Enter,
    Space,
    Escape,
    Up,
    Down,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Primitive {
    Undefined,
    Null,
    Boolean(bool),
    Number(f64),
    NonFinite(String),
    String(String),
    Utf16(Vec<u16>),
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Assertion {
    Exists {
        selector: String,
        expected: bool,
    },
    Count {
        selector: String,
        expected: usize,
    },
    Attribute {
        selector: String,
        name: String,
        expected: Option<String>,
    },
    Text {
        selector: String,
        expected: String,
    },
    Parent {
        selector: String,
        parent: String,
    },
    Children {
        selector: String,
        expected: Vec<String>,
    },
    SelectorValid {
        selector: String,
        expected: bool,
    },
    Style {
        selector: String,
        property: String,
        expected: String,
    },
    Geometry {
        selector: String,
        #[serde(default)]
        rect: BoxKind,
        field: Axis,
        expected: f32,
        #[serde(default)]
        tolerance: f32,
    },
    Contains {
        outer: String,
        inner: String,
    },
    Position {
        selector: String,
        relative_to: String,
        relation: Relation,
    },
    Resource {
        url: String,
        expected: ResourceStatus,
    },
    SceneCount {
        kind: String,
        expected: usize,
    },
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoxKind {
    #[default]
    Border,
    Content,
    Padding,
    Margin,
}
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    X,
    Y,
    Width,
    Height,
}
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Relation {
    LeftOf,
    RightOf,
    Above,
    Below,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceStatus {
    Loaded,
    Denied,
    Missing,
    Limit,
    Invalid,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Resource {
    pub url: String,
    pub kind: &'static str,
    pub status: ResourceStatus,
    pub bytes: usize,
    pub detail: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Visual {
    pub reference: Option<String>,
    #[serde(default)]
    pub capture_on_step_failure: bool,
    #[serde(default)]
    pub background: Background,
    #[serde(default)]
    pub scroll_y: u32,
    #[serde(default)]
    pub channel_tolerance: u8,
    #[serde(default)]
    pub max_differing_fraction: f64,
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Background {
    #[default]
    White,
    Transparent,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum View {
    Inspect,
    All,
    Dom,
    Style,
    Layout,
    Render,
}

#[derive(Serialize, Deserialize)]
pub struct Job {
    pub root: PathBuf,
    pub loopback_port: Option<u16>,
    pub fixture: Fixture,
    pub view: Option<View>,
    pub selector: Option<String>,
    pub output: Option<PathBuf>,
    pub diff: Option<PathBuf>,
}

#[derive(Serialize)]
pub struct Check {
    pub phase: &'static str,
    pub outcome: Outcome,
    pub request: Value,
    pub expected: Value,
    pub observed: Value,
    pub detail: Option<String>,
}

#[derive(Serialize)]
pub struct Report {
    pub schema_version: u32,
    pub id: String,
    pub outcome: Outcome,
    pub build: Value,
    pub platform: Value,
    pub document: Option<String>,
    pub initial_viewport: Viewport,
    pub viewport: Viewport,
    pub timeout_ms: u64,
    pub budget: Budget,
    pub required_capabilities: Vec<String>,
    pub checks: Vec<Check>,
    pub unsupported: Vec<String>,
    pub diagnostics: Vec<String>,
    pub timings_us: BTreeMap<&'static str, u128>,
    pub resources: Vec<Resource>,
    pub measurements: Value,
    pub inspection: Value,
    pub visual: Value,
}

impl Report {
    pub fn new(fixture: &Fixture) -> Self {
        Self {
            schema_version: 1,
            id: fixture.id.clone(),
            outcome: Outcome::Pass,
            build: json!({
                "harness": env!("CARGO_PKG_VERSION"), "repository_revision": env!("GF_REVISION"),
                "profile": env!("GF_PROFILE"), "parser": golden_fish::VERSION,
                "browser_document_pipeline": rappid_rabbit::VERSION,
                "scene_format": rappid_rabbit::render::DOCUMENT_SCENE_FORMAT_VERSION
            }),
            platform: json!({
                "os": std::env::consts::OS, "arch": std::env::consts::ARCH,
                "rendering_backend": "Sunlight UI DocumentCanvas / CPU buffer",
                "compositor_required": false
            }),
            document: None,
            initial_viewport: fixture.viewport,
            viewport: fixture.viewport,
            timeout_ms: fixture.budget.timeout_ms,
            budget: fixture.budget.clone(),
            required_capabilities: fixture.requires.clone(),
            checks: Vec::new(),
            unsupported: Vec::new(),
            diagnostics: Vec::new(),
            timings_us: BTreeMap::new(),
            resources: Vec::new(),
            measurements: Value::Null,
            inspection: Value::Null,
            visual: Value::Null,
        }
    }

    pub fn record(&mut self, check: Check) {
        self.outcome = self.outcome.max(check.outcome);
        if check.outcome == Outcome::Unsupported {
            if let Some(detail) = &check.detail {
                if !self.unsupported.contains(detail) {
                    self.unsupported.push(detail.clone());
                }
            }
        }
        self.checks.push(check);
    }

    pub fn problem(&mut self, problem: Problem) {
        self.outcome = self.outcome.max(problem.0);
        if problem.0 == Outcome::Unsupported {
            self.unsupported.push(problem.1.clone());
        }
        self.diagnostics.push(problem.1);
    }
}
