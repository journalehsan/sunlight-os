//! Prism Shell client. Console operations and process services are injected.
#![forbid(unsafe_code)]
mod format;
mod object;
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
use crate::scoped::Namespace;
use alloc::string::ToString;
use object::{PipelineObject, PropertyValue};
fn output(api: &mut impl ConsoleApi, text: &str) {
    api.write_console_w(&text.replace("\r\n", "\n").replace('\n', "\r\n"));
}
fn render(
    api: &mut impl ConsoleApi,
    cmd: &str,
    result: Result<Vec<PipelineObject>, PipelineObject>,
    property: Option<&str>,
) -> bool {
    let mut errors = Vec::new();
    match result {
        Err(e) => errors.push(e),
        Ok(rows) => {
            if let Some(key) = property {
                for row in rows {
                    let v = row.lookup(key, &mut errors);
                    if v != PropertyValue::Null {
                        output(api, &format!("{v}\n"))
                    }
                }
            } else if rows
                .first()
                .is_some_and(|r| matches!(r.type_name, "String" | "PathInfo" | "Bool"))
            {
                for row in rows {
                    if let Some(v) = row.get("Value").or_else(|| row.get("Path")) {
                        output(api, &format!("{v}\n"))
                    }
                }
            } else {
                let table = format::table(&rows, api.columns());
                output(api, &table)
            }
        }
    }
    for e in &errors {
        let message = e
            .get("Exception")
            .map(ToString::to_string)
            .unwrap_or_default()
            .replace(char::is_control, " ");
        output(api, &format!("{cmd}: {message}\n"));
    }
    errors.is_empty()
}
pub fn run(api: &mut impl ConsoleApi, colors: &Palette) -> u8 {
    match Namespace::session() {
        Ok(ns) => run_with(api, colors, ns),
        Err(_) => {
            api.write_console_w("Prism: Storage unavailable.\r\n");
            1
        }
    }
}
fn run_with(api: &mut impl ConsoleApi, colors: &Palette, ns: Namespace) -> u8 {
    let mut success = true;
    let mut last = 0;
    let mut status = 0;
    let mut env = Environment::new();
    let mut cwd = String::from("/");
    loop {
        api.begin_prompt();
        prompt(api, colors, &cwd, status);
        api.prompt_ready();
        let line = match api.read_console_w() {
            Input::Closed => return status,
            Input::Resized => continue,
            Input::Line(s) => s,
        };
        if line.trim().is_empty() {
            continue;
        }
        let line = line.trim();
        let (source, prop) = line
            .strip_prefix("(")
            .and_then(|s| s.rsplit_once(")."))
            .map_or((line, None), |(s, k)| (s, Some(k)));
        let Some(AstNode::Command(cmd)) = parse_line(source) else {
            api.write_console_w("Invalid command\r\n");
            status = 2;
            success = false;
            continue;
        };
        if !cmd.redirections.is_empty()
            || cmd
                .argv
                .iter()
                .flat_map(|w| &w.parts)
                .any(|p| p.substitution.is_some() || p.arithmetic.is_some())
        {
            api.write_console_w("Unsupported syntax\r\n");
            status = 2;
            success = false;
            continue;
        }
        let args: Vec<String> = cmd
            .argv
            .into_iter()
            .map(|w| {
                w.parts
                    .into_iter()
                    .map(|p| {
                        use sunshell::parser::Quote;
                        if matches!(p.quote, Quote::Unquoted | Quote::Double) {
                            if p.text == "$?" {
                                return PropertyValue::Bool(success).to_string();
                            }
                            if p.text.eq_ignore_ascii_case("$LASTEXITCODE") {
                                return last.to_string();
                            }
                        }
                        p.text
                    })
                    .collect()
            })
            .collect();
        let Some(name) = args.first() else { continue };
        let rest = args[1..].join(" ");
        let previous = status;
        status = 0;
        if let Some(cmd) = commands::resolve(name) {
            let result = commands::execute(&ns, &mut cwd, cmd, &args[1..], api);
            success = render(api, cmd, result, prop);
            continue;
        }
        if prop.is_some() {
            success = false;
            api.write_console_w("Unsupported expression\r\n");
            continue;
        }
        if line == "$?" || line.eq_ignore_ascii_case("$LASTEXITCODE") {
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
