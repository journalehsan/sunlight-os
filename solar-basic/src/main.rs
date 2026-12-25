use std::ffi::OsStr;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

fn run(path: &Path) -> Result<(), String> {
    let source =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut stdout = io::stdout().lock();
    solar_basic::parse(&source)
        .and_then(|program| program.run(&mut stdout))
        .map_err(|diagnostic| {
            let (line, column) = diagnostic
                .span
                .line_column(&source)
                .expect("diagnostic span belongs to the parsed source");
            format!(
                "{}:{line}:{column}: {}: {}",
                path.display(),
                diagnostic.kind,
                diagnostic.message
            )
        })?;
    stdout.flush().map_err(|error| format!("stdout: {error}"))
}

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    match (args.next(), args.next(), args.next()) {
        (Some(command), Some(file), None) if command == OsStr::new("run") => {
            if let Err(message) = run(Path::new(&file)) {
                eprintln!("{message}");
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            }
        }
        _ => {
            eprintln!("usage: solar-basic run <file.bas>");
            ExitCode::from(2)
        }
    }
}
