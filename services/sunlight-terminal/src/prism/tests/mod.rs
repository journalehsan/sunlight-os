use super::*;
use chronos_core::DriveAccess;
use object::{PipelineObject as Object, PropertyValue as Value};
use std::path::PathBuf;
mod aliases;
mod capability;
mod cmdlets_errors;
mod cmdlets_file;
mod cmdlets_path;
mod format;
mod object_model;
mod regression;
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "prism-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn run(&self, lines: &[&str]) -> String {
        self.session(lines, DriveAccess::ReadWrite).0
    }
    fn session(&self, lines: &[&str], access: DriveAccess) -> (String, u8) {
        let mut console = Console {
            lines: lines.iter().rev().map(|s| s.to_string()).collect(),
            out: String::new(),
            prompt: false,
            interactive: false,
        };
        let status = run_with(
            &mut console,
            &crate::profile::moonlight().prompt,
            Namespace::open(self.0.to_str().unwrap(), access).unwrap(),
        );
        (console.out.replace("\r\n", "\n"), status)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap()
    }
}
struct Console {
    lines: Vec<String>,
    out: String,
    prompt: bool,
    interactive: bool,
}
impl ConsoleApi for Console {
    fn interactive(&self) -> bool {
        self.interactive
    }
    fn write_console_w(&mut self, text: &str) {
        if !self.prompt {
            self.out.push_str(text)
        }
    }
    fn set_console_text_attribute(&mut self, _: u8) {}
    fn begin_prompt(&mut self) {
        self.prompt = true
    }
    fn prompt_ready(&mut self) {
        self.prompt = false
    }
    fn columns(&self) -> usize {
        112
    }
    fn read_console_w(&mut self) -> Input {
        self.lines.pop().map(Input::Line).unwrap_or(Input::Closed)
    }
    fn launch(&mut self, args: &[String], _: &str, _: &Environment) -> u8 {
        assert_eq!(args, &["child"]);
        23
    }
}
mod golden;
