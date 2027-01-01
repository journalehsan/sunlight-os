//! Prism Shell client. Console operations and process services are injected.
#![forbid(unsafe_code)]
mod format;
pub(crate) mod object;
use alloc::{collections::BTreeMap, format, string::String, vec::Vec};
use sunshell::{
    parser::{parse_line, AstNode},
    prompt::{Config, Palette, Snapshot, Theme},
};

pub type Environment = BTreeMap<String, String>;
pub enum Input {
    Line(String),
    Resized,
    Closed,
}
pub trait ConsoleApi {
    fn write_console_w(&mut self, text: &str);
    // Conhost multiplexes both channels onto its console writer.
    fn write_error(&mut self, text: &str) {
        self.write_console_w(text)
    }
    fn set_console_text_attribute(&mut self, attr: u8);
    fn read_console_w(&mut self) -> Input;
    fn begin_prompt(&mut self);
    fn prompt_ready(&mut self);
    fn columns(&self) -> usize;
    fn interactive(&self) -> bool {
        false
    }
    fn launch(&mut self, argv: &[String], cwd: &str, env: &Environment) -> u8;
}
fn prompt(api: &mut impl ConsoleApi, colors: &Palette, cwd: &str, status: u8) {
    #[cfg(target_os = "linux")]
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    #[cfg(target_os = "none")]
    let secs = sunlight_ipc::get_time_utc();
    let user = variable("USER", "user");
    let host = variable("HOSTNAME", "sunlight");
    let mut config = Config::default();
    config.theme = Theme::Sunrise;
    let snapshot = Snapshot {
        user: &user,
        host: &host,
        cwd,
        home: "/",
        status: Some(status.into()),
        time: Some(((secs / 3600 % 24) as u8, (secs / 60 % 60) as u8)),
        ..Default::default()
    };
    let frame = snapshot.render(config, api.columns(), false);
    for segment in frame.split('\t').skip(1) {
        let mut chars = segment.chars();
        if let Some(key) = chars.next() {
            let (fg, bg) = colors.segment_colors(key);
            api.set_console_text_attribute(crate::conhost::swap_rb(fg | (bg << 4)));
            api.write_console_w(chars.as_str());
            api.write_console_w(" ");
        }
    }
    api.set_console_text_attribute(7);
}
fn variable(key: &str, fallback: &str) -> String {
    #[cfg(target_os = "linux")]
    let value = std::env::var(key).ok();
    #[cfg(target_os = "none")]
    let value = sunlight_libc::env::getenv(key.as_bytes()).map(String::from);
    value.unwrap_or_else(|| fallback.into())
}
mod commands;
mod pipeline;
mod script;
use crate::scoped::Namespace;
use alloc::string::ToString;
use object::{PipelineObject, PropertyValue};
fn output(api: &mut impl ConsoleApi, text: &str) {
    api.write_console_w(&console_bytes(text));
}
fn console_bytes(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\n', "\r\n")
}
// Split only top-level statement separators. SunShell retains quote
// provenance and parses each complete pipeline.
fn statements(
    line: &str,
    pending: &mut String,
    ready: &mut alloc::collections::VecDeque<Option<String>>,
) {
    let mut quote = None;
    let mut escape = false;
    let mut pipe = false;
    let line = format!("{line}\n");
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if escape {
            escape = false;
            pipe = false
        } else if c == '\\' && quote != Some('\'') {
            escape = true;
            pipe = false
        } else if let Some(q) = quote {
            if c == q {
                quote = None
            }
        } else if matches!(c, '\'' | '"') {
            quote = Some(c);
            pipe = false
        } else if c == '{' {
            let start = line.len() - chars.as_str().len() - 1;
            let Some(token) = script::block(&line[start..]) else {
                pending.clear();
                ready.push_back(None);
                return;
            };
            // Protect all shell metacharacters, including single quotes.
            pending.push_str(" '");
            pending.push_str(&token.replace('\'', "'\\''"));
            pending.push_str("' ");
            chars = line[start + token.len()..].chars();
            pipe = false;
            continue;
        } else if c == '(' && chars.as_str().starts_with(')') {
            chars.next();
            pending.push_str("'()'");
            continue;
        } else if matches!(c, ';' | '\n') {
            if pipe && c == '\n' {
                pending.push(' ');
                continue;
            }
            if !pending.trim().is_empty() {
                ready.push_back(Some(core::mem::take(pending)))
            }
            pipe = false;
            continue;
        } else if !c.is_whitespace() {
            pipe = c == '|'
        }
        pending.push(c);
    }
    if quote.is_some() || escape {
        ready.push_back(Some(core::mem::take(pending)))
    }
}
pub fn run(
    api: &mut impl ConsoleApi,
    colors: &Palette,
    grant: Result<Namespace, crate::scoped::Failure>,
) -> u8 {
    match grant {
        Ok(ns) => run_with(api, colors, ns),
        Err(_) => {
            api.write_console_w("Prism: Storage unavailable.\r\n");
            1
        }
    }
}
fn run_with(api: &mut impl ConsoleApi, colors: &Palette, ns: Namespace) -> u8 {
    let mut errors = Vec::<PipelineObject>::new();
    let variables = pipeline::Variables::default();
    let mut success = true;
    let mut last = 0;
    let mut status = 0;
    let mut env = Environment::new();
    let mut cwd = String::from("/");
    let mut ready = alloc::collections::VecDeque::new();
    let mut pending = String::new();
    loop {
        while ready.is_empty() {
            api.begin_prompt();
            prompt(api, colors, &cwd, status);
            api.prompt_ready();
            let line = match api.read_console_w() {
                Input::Closed if !pending.trim().is_empty() => {
                    api.write_error("Prism: Incomplete pipeline.\r\n");
                    return 2;
                }
                Input::Closed => return status,
                Input::Resized => continue,
                Input::Line(s) => s,
            };
            if line.trim().is_empty() {
                continue;
            }
            statements(&line, &mut pending, &mut ready);
        }
        let Some(line) = ready.pop_front().unwrap() else {
            pipeline::parse_error(
                api,
                &mut errors,
                "Prism",
                "Missing closing '}' in statement block.",
            );
            status = 2;
            success = false;
            continue;
        };
        let line = line.trim();
        let (source, prop) = line
            .strip_prefix("(")
            .and_then(|s| s.rsplit_once(")."))
            .map_or((line, None), |(s, k)| (s, Some(k)));
        let Some(ast) = parse_line(source) else {
            let name = source.split_whitespace().next().unwrap_or("Prism");
            pipeline::parse_error(
                api,
                &mut errors,
                commands::resolve(name).unwrap_or("Prism"),
                "Invalid command.",
            );
            status = 2;
            success = false;
            continue;
        };
        let mut commands = match ast {
            AstNode::Command(c) => alloc::vec![c],
            AstNode::Pipeline(v) => v,
        };
        use sunshell::parser::{RedirectMode, Redirection};
        let mut redirect = None;
        if let Some(last) = commands.last_mut() {
            if let [Redirection::Open {
                fd: 1,
                mode: mode @ (RedirectMode::Truncate | RedirectMode::Append),
                path,
            }] = last.redirections.as_slice()
            {
                if path
                    .parts
                    .iter()
                    .all(|p| p.substitution.is_none() && p.arithmetic.is_none())
                {
                    redirect = Some((*mode, path.clone()));
                    last.redirections.clear();
                }
            }
        }
        if commands.is_empty()
            || commands.len() > 64
            || commands.iter().any(|cmd| {
                cmd.argv.is_empty()
                    || !cmd.redirections.is_empty()
                    || cmd
                        .argv
                        .iter()
                        .flat_map(|w| &w.parts)
                        .any(|p| p.substitution.is_some() || p.arithmetic.is_some())
            })
        {
            pipeline::parse_error(api, &mut errors, "Prism", "Unsupported syntax.");
            status = 2;
            success = false;
            continue;
        }
        let mut bad_variable = None;
        let mut stages: Vec<Vec<String>> = commands
            .into_iter()
            .enumerate()
            .map(|(index, cmd)| {
                let single = index == 0 && cmd.argv.len() == 1;
                cmd.argv
                    .into_iter()
                    .map(|w| {
                        w.parts
                            .into_iter()
                            .map(|p| {
                                use sunshell::parser::Quote;
                                if matches!(p.quote, Quote::Unquoted | Quote::Double) {
                                    if let Some(value) = script::constant(&p.text) {
                                        if single && p.quote == Quote::Unquoted {
                                            return p.text;
                                        }
                                        return value.to_string();
                                    }
                                    if p.text.eq_ignore_ascii_case("$Error.Count") {
                                        return errors.len().to_string();
                                    }
                                    if p.text == "$?" {
                                        return PropertyValue::Bool(success).to_string();
                                    }
                                    if p.text.eq_ignore_ascii_case("$LASTEXITCODE") {
                                        return last.to_string();
                                    }
                                    if p.text.starts_with('$')
                                        && !p.text.eq_ignore_ascii_case("$Error")
                                    {
                                        bad_variable = Some(script::unknown(&p.text));
                                    }
                                }
                                p.text
                            })
                            .collect()
                    })
                    .collect()
            })
            .collect();
        let redirected = redirect.is_some();
        if let Some((mode, path)) = redirect {
            let mut target = String::new();
            for part in path.parts {
                use sunshell::parser::Quote;
                if matches!(part.quote, Quote::Double | Quote::Unquoted)
                    && part.text.starts_with('$')
                {
                    bad_variable = Some(script::unknown(&part.text));
                }
                target.push_str(&part.text);
            }
            let mut stage = alloc::vec!["Out-File".into(), format!("-FilePath:{target}")];
            if mode == RedirectMode::Append {
                stage.push("-Append".into())
            }
            stages.push(stage);
        }
        if let Some(error) = bad_variable {
            pipeline::argument_error(api, &mut errors, error);
            success = false;
            status = 2;
            continue;
        }
        if let Some(value) = script::constant(line) {
            if value != PropertyValue::Null {
                output(api, &format!("{value}\n"))
            }
            success = true;
            status = 0;
            continue;
        }
        let args = &stages[0];
        let Some(name) = args.first() else { continue };
        let rest = args[1..].join(" ");
        let previous = status;
        status = 0;
        if commands::resolve(name).is_some()
            || stages.len() > 1
            || name.eq_ignore_ascii_case("$Error")
        {
            success = pipeline::execute(
                api,
                &ns,
                &mut cwd,
                &stages,
                prop,
                &mut errors,
                &variables,
                redirected,
            );
            continue;
        }
        if prop.is_some() {
            success = false;
            api.write_console_w("Unsupported expression\r\n");
            continue;
        }
        if line == "$?"
            || line.eq_ignore_ascii_case("$LASTEXITCODE")
            || line.eq_ignore_ascii_case("$Error.Count")
        {
            output(api, &format!("{name}\n"));
            success = true;
            continue;
        }
        match name.to_ascii_lowercase().as_str() {
            "echo" => api.write_console_w(&format!("{rest}\r\n")),
            "set" => {
                if let Some((key, value)) = rest.split_once('=').filter(|(k, _)| !k.is_empty()) {
                    env.insert(key.into(), value.into());
                } else {
                    for (k, v) in &env {
                        if k.starts_with(&rest) {
                            api.write_console_w(&format!("{k}={v}\r\n"))
                        }
                    }
                }
            }
            "help" => api.write_console_w(
                "Prism Shell   cd  pwd  echo  set NAME=value  help  exit [0-255]\r\n",
            ),
            "exit" => {
                if rest.is_empty() {
                    return previous;
                } else if let Ok(code) = rest.parse::<u8>() {
                    return code;
                } else {
                    api.write_console_w("Expected exit status 0-255\r\n");
                    status = 2
                }
            }
            _ => {
                status = ns
                    .child_cwd(&cwd)
                    .map_or(127, |dir| api.launch(&args, &dir, &env));
                last = status;
                if status == 127 {
                    api.write_console_w("Program unavailable\r\n")
                }
            }
        }
        success = status == 0;
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests;
