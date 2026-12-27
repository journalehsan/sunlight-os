use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
};

use serde_json::{json, Value};

use crate::{
    model::{
        Background, Budget, Fixture, Job, Outcome, Source, View, Viewport, Visual, CAPABILITIES,
    },
    process,
};

const HELP: &str = "Golden Fish development and qualification harness (Linux)
Usage:
  golden-fish-test inspect PAGE [--width PX] [--height PX]
  golden-fish-test dom PAGE [--selector CSS] [--format json]
  golden-fish-test style PAGE --selector CSS [--format json]
  golden-fish-test layout PAGE [--selector CSS] [--width PX] [--height PX]
  golden-fish-test render PAGE --output PNG [--width PX] [--height PX]
                          [--background white|transparent] [--scroll-y PX]
  golden-fish-test run FIXTURE [--artifacts DIR] [--inspect all|dom|style|layout] [--selector CSS]
  golden-fish-test suite DIR [--artifacts DIR]
  golden-fish-test bench FIXTURE [--repeat N] [--artifacts DIR]
  golden-fish-test capabilities
Options:
  Direct PAGE commands accept --width, --height and --format json.
  All reports use JSON on stdout. Errors in CLI syntax use stderr.
  Fixture resources are read beneath the input file's directory.
  --artifacts chooses the output directory for fixture PNGs and diffs.
  --loopback-port PORT permits only the selected 127.0.0.1 HTTP origin
    for fixtures with a loopback document. Local documents stay offline.
  --repeat defaults to 10 and accepts 2..=50; use a release binary.
Exit codes: 0 pass, 1 regression, 2 usage, 3 unsupported/blocked/not run, 4 timeout.
";

#[derive(Default)]
struct Options {
    artifacts: Option<PathBuf>,
    loopback_port: Option<u16>,
    output: Option<PathBuf>,
    selector: Option<String>,
    view: Option<View>,
    width: Option<u32>,
    height: Option<u32>,
    repeat: Option<usize>,
    scroll_y: Option<u32>,
    background: Option<Background>,
}

pub fn main() -> Result<u8, String> {
    let mut args = std::env::args_os().skip(1).map(|arg| {
        arg.into_string()
            .map_err(|_| "arguments must be UTF-8".to_owned())
    });
    let Some(command) = args.next().transpose()? else {
        print!("{HELP}");
        return Ok(0);
    };
    match command.as_str() {
        "-h" | "--help" | "help" => {
            print!("{HELP}");
            return Ok(0);
        }
        "__worker" => {
            process::worker().map_err(|error| error.to_string())?;
            return Ok(0);
        }
        "capabilities" => {
            if args.next().is_some() {
                return Err("capabilities takes no arguments".into());
            }
            print_json(&json!({
                "supported": CAPABILITIES,
                "unavailable": ["grid_layout", "fixture_fonts",
                    "browser_timers", "browser_microtasks", "pointer_move", "navigation", "ordinary_page_scripts",
                    "device_scale_other_than_1", "web_storage", "live_compositor_in_harness"],
            }))?;
            return Ok(0);
        }
        "inspect" | "dom" | "style" | "layout" | "render" | "run" | "suite" | "bench" => {}
        _ => return Err(format!("unknown command {command:?}")),
    }
    let Some(path) = args.next().transpose()? else {
        return Err(format!("missing input path for {command}"));
    };
    if matches!(path.as_str(), "-h" | "--help") {
        print!("{HELP}");
        return Ok(0);
    }
    let path = PathBuf::from(path);
    let options = parse_options(&command, args.collect::<Result<Vec<_>, _>>()?)?;
    let (outcome, report) = match command.as_str() {
        "suite" => suite(&path, &options),
        "bench" => bench(&path, &options),
        "run" => run_fixture(&path, &options, None),
        _ => direct(&command, &path, options),
    };
    print_json(&report)?;
    Ok(outcome.exit())
}

fn parse_options(command: &str, values: Vec<String>) -> Result<Options, String> {
    let direct = matches!(command, "inspect" | "dom" | "style" | "layout" | "render");
    let mut values = values.into_iter();
    let mut seen = BTreeSet::new();
    let mut options = Options::default();
    while let Some(flag) = values.next() {
        let value = values
            .next()
            .ok_or_else(|| format!("{flag} requires a value"))?;
        if !seen.insert(flag.clone()) {
            return Err(format!("duplicate option {flag}"));
        }
        let number = || {
            value
                .parse::<u32>()
                .map_err(|_| format!("{flag} requires an unsigned integer"))
        };
        match flag.as_str() {
            "--width" if direct => options.width = Some(number()?),
            "--height" if direct => options.height = Some(number()?),
            "--format" if direct && value == "json" => {}
            "--selector" if matches!(command, "dom" | "style" | "layout" | "run") => {
                options.selector = Some(value)
            }
            "--output" if command == "render" => options.output = Some(value.into()),
            "--scroll-y" if command == "render" => options.scroll_y = Some(number()?),
            "--background" if command == "render" => {
                options.background = Some(match value.as_str() {
                    "white" => Background::White,
                    "transparent" => Background::Transparent,
                    _ => return Err("--background requires white or transparent".into()),
                });
            }
            "--artifacts" if matches!(command, "run" | "suite" | "bench") => {
                options.artifacts = Some(value.into())
            }
            "--inspect" if command == "run" => {
                options.view = Some(match value.as_str() {
                    "all" => View::All,
                    "dom" => View::Dom,
                    "style" => View::Style,
                    "layout" => View::Layout,
                    _ => return Err("--inspect requires all, dom, style or layout".into()),
                });
            }
            "--loopback-port" if matches!(command, "run" | "suite" | "bench") => {
                let port = value
                    .parse::<u16>()
                    .ok()
                    .filter(|port| *port != 0)
                    .ok_or("--loopback-port must be in 1..=65535")?;
                options.loopback_port = Some(port);
            }
            "--repeat" if command == "bench" => {
                let repeat = number()? as usize;
                if !(2..=50).contains(&repeat) {
                    return Err("--repeat must be in 2..=50".into());
                }
                options.repeat = Some(repeat);
            }
            _ => return Err(format!("invalid option {flag} for {command}")),
        }
    }
    if command == "render" && options.output.is_none() {
        return Err("render requires --output PNG".into());
    }
    if command == "style" && options.selector.is_none() {
        return Err("style requires --selector CSS".into());
    }
    if command == "run" && options.selector.is_some() && options.view.is_none() {
        return Err("--selector requires --inspect with run".into());
    }
    Ok(options)
}

fn parent(path: &Path) -> PathBuf {
    path.parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .into()
}

fn label(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

fn direct(command: &str, path: &Path, options: Options) -> (Outcome, Value) {
    let name = label(path);
    let defaults = Viewport::default();
    let fixture = Fixture {
        id: name.clone(),
        document: Source::File(name),
        viewport: Viewport {
            width: options.width.unwrap_or(defaults.width),
            height: options.height.unwrap_or(defaults.height),
        },
        budget: Budget::default(),
        requires: Vec::new(),
        steps: Vec::new(),
        assertions: Vec::new(),
        render: (command == "render").then(|| Visual {
            reference: None,
            capture_on_step_failure: false,
            background: options.background.unwrap_or_default(),
            scroll_y: options.scroll_y.unwrap_or_default(),
            channel_tolerance: 0,
            max_differing_fraction: 0.0,
        }),
    };
    let view = match command {
        "dom" => View::Dom,
        "style" => View::Style,
        "layout" => View::Layout,
        "render" => View::Render,
        _ => View::Inspect,
    };
    process::run(&Job {
        root: parent(path),
        loopback_port: None,
        fixture,
        view: Some(view),
        selector: options.selector,
        output: options.output,
        diff: None,
    })
}

fn load_fixture(path: &Path) -> Result<Fixture, (Outcome, String)> {
    use std::os::unix::fs::OpenOptionsExt;
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(path)
        .map_err(|error| (Outcome::Blocked, error.to_string()))?;
    let metadata = file
        .metadata()
        .map_err(|error| (Outcome::Blocked, error.to_string()))?;
    if !metadata.is_file() || metadata.len() > process::FIXTURE_BYTES as u64 {
        return Err((
            Outcome::Blocked,
            "fixture must be a regular file within the input size limit".into(),
        ));
    }
    let bytes = process::read_bounded(file, process::FIXTURE_BYTES)
        .map_err(|error| (Outcome::Blocked, error.to_string()))?;
    serde_json::from_slice(&bytes)
        .map_err(|error| (Outcome::Fail, format!("invalid fixture JSON: {error}")))
}

fn run_fixture(path: &Path, options: &Options, sequence: Option<usize>) -> (Outcome, Value) {
    let fixture = match load_fixture(path) {
        Ok(fixture) => fixture,
        Err((outcome, error)) => return error_result(path, outcome, error),
    };
    run_loaded(path, fixture, options, sequence)
}

fn run_loaded(
    path: &Path,
    fixture: Fixture,
    options: &Options,
    sequence: Option<usize>,
) -> (Outcome, Value) {
    let mut output = None;
    let mut diff = None;
    if let Some(visual) = &fixture.render {
        let default =
            PathBuf::from("target/golden-fish-test").join(format!("run-{}", std::process::id()));
        let mut directory = options.artifacts.clone().unwrap_or(default);
        if let Some(index) = sequence {
            directory.push(format!("{index:03}"));
        }
        if let Err(error) = fs::create_dir_all(&directory) {
            return error_result(
                path,
                Outcome::Blocked,
                format!("cannot create artifact directory: {error}"),
            );
        }
        output = Some(directory.join("actual.png"));
        diff = visual
            .reference
            .as_ref()
            .map(|_| directory.join("diff.png"));
    }
    let (outcome, mut report) = process::run(&Job {
        root: parent(path),
        loopback_port: options.loopback_port,
        fixture,
        output,
        diff,
        view: options.view.clone(),
        selector: options.selector.clone(),
    });
    report["fixture_path"] = json!(path);
    (outcome, report)
}

fn error_result(path: &Path, outcome: Outcome, error: impl Into<String>) -> (Outcome, Value) {
    (
        outcome,
        json!({
            "schema_version": 1, "id": label(path), "fixture_path": path,
            "outcome": outcome, "diagnostics": [error.into()]
        }),
    )
}

fn suite(path: &Path, options: &Options) -> (Outcome, Value) {
    let mut files = Vec::new();
    if let Err(error) = collect_fixtures(path, &mut files, 0) {
        return error_result(path, Outcome::Blocked, error.to_string());
    }
    if files.is_empty() {
        return error_result(path, Outcome::NotRun, "no .json fixtures found");
    }
    files.sort();
    let mut ids = BTreeSet::new();
    let mut results = Vec::with_capacity(files.len());
    for (index, file) in files.into_iter().enumerate() {
        let result = match load_fixture(&file) {
            Ok(fixture) if ids.insert(fixture.id.clone()) => {
                run_loaded(&file, fixture, options, Some(index))
            }
            Ok(fixture) => error_result(
                &file,
                Outcome::Fail,
                format!("duplicate fixture ID {:?}", fixture.id),
            ),
            Err((outcome, error)) => error_result(&file, outcome, error),
        };
        results.push(result);
    }
    aggregate("suite", path, results)
}

fn collect_fixtures(path: &Path, files: &mut Vec<PathBuf>, depth: usize) -> io::Result<()> {
    if depth > 16 {
        return Err(io::Error::other(
            "suite exceeds maximum directory depth of 16",
        ));
    }
    for entry in path.read_dir()? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            collect_fixtures(&entry.path(), files, depth + 1)?;
        } else if kind.is_file() && entry.path().extension().is_some_and(|ext| ext == "json") {
            if files.len() == 256 {
                return Err(io::Error::other("suite exceeds 256 fixture files"));
            }
            files.push(entry.path());
        }
    }
    Ok(())
}

fn bench(path: &Path, options: &Options) -> (Outcome, Value) {
    let fixture = match load_fixture(path) {
        Ok(fixture) => fixture,
        Err((outcome, error)) => return error_result(path, outcome, error),
    };
    let results: Vec<_> = (0..options.repeat.unwrap_or(10))
        .map(|index| run_loaded(path, fixture.clone(), options, Some(index)))
        .collect();
    let mut stage_samples: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    for (outcome, result) in &results {
        if *outcome == Outcome::Pass {
            if let Some(timings) = result["timings_us"].as_object() {
                for (key, value) in timings {
                    if let Some(us) = value.as_u64() {
                        stage_samples.entry(key.clone()).or_default().push(us);
                    }
                }
            }
        }
    }
    let mut stats = BTreeMap::new();
    for (stage, mut times) in stage_samples {
        times.sort_unstable();
        let size = times.len();
        let median = (times[(size - 1) / 2] as f64 + times[size / 2] as f64) / 2.0;
        stats.insert(
            stage,
            json!({
                "samples": size, "median": median,
                "p95": times[(95 * size).div_ceil(100) - 1]
            }),
        );
    }
    let (outcome, mut report) = aggregate("bench", path, results);
    report["profile"] = json!(env!("GF_PROFILE"));
    report["timing_statistics_us"] = json!(stats);
    (outcome, report)
}

fn aggregate(command: &str, path: &Path, results: Vec<(Outcome, Value)>) -> (Outcome, Value) {
    let mut counts = BTreeMap::from([
        ("PASS".to_owned(), 0),
        ("FAIL".to_owned(), 0),
        ("UNSUPPORTED".to_owned(), 0),
        ("BLOCKED".to_owned(), 0),
        ("TIMEOUT".to_owned(), 0),
        ("NOT_RUN".to_owned(), 0),
    ]);
    let mut outcome = Outcome::Pass;
    let results: Vec<_> = results
        .into_iter()
        .map(|(status, value)| {
            if let Some(name) = value["outcome"].as_str() {
                *counts.entry(name.into()).or_default() += 1;
            }
            outcome = outcome.max(status);
            value
        })
        .collect();
    (
        outcome,
        json!({
            "schema_version": 1, "command": command, "input": path, "outcome": outcome,
            "summary": counts, "results": results,
        }),
    )
}

fn print_json(value: &Value) -> Result<(), String> {
    serde_json::to_writer_pretty(io::stdout().lock(), value).map_err(|error| error.to_string())?;
    println!();
    Ok(())
}
