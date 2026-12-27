use std::{
    fs::File,
    io::{self, Read, Write},
    process::{Command, Stdio},
    sync::OnceLock,
    thread,
    time::{Duration, Instant},
};

use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::{
    engine,
    model::{Budget, Job, Outcome, Problem, Report},
};

pub const FIXTURE_BYTES: usize = 640 * 1024;
const WORKER_INPUT_BYTES: usize = 2 * FIXTURE_BYTES + 64 * 1024;
const WORKER_OUTPUT_BYTES: usize = 16 * 1024 * 1024;

pub fn worker() -> Result<(), Box<dyn std::error::Error>> {
    let input = read_bounded(io::stdin().lock(), WORKER_INPUT_BYTES)?;
    let job: Job = serde_json::from_slice(&input)?;
    job.fixture.budget.validate().map_err(|error| error.1)?;
    let report = match set_limits(&job.fixture.budget) {
        Ok(()) => engine::run(&job),
        Err(error) => failed(
            &job,
            Problem::blocked(format!("cannot set worker limits: {error}")),
        ),
    };
    serde_json::to_writer(io::stdout().lock(), &report)?;
    Ok(())
}

pub fn run(job: &Job) -> (Outcome, Value) {
    let binary = binary_digest();
    let started = Instant::now();
    let result = launch(job, started);
    let mut report = result.unwrap_or_else(|problem| json!(failed(job, problem)));
    report["build"]["executable_sha256"] = json!(binary);
    report["timings_us"]["worker_wall"] = json!(started.elapsed().as_micros());
    let outcome = match report["outcome"].as_str() {
        Some("PASS") => Outcome::Pass,
        Some("FAIL") => Outcome::Fail,
        Some("BLOCKED") => Outcome::Blocked,
        Some("TIMEOUT") => Outcome::Timeout,
        Some("NOT_RUN") => Outcome::NotRun,
        _ => Outcome::Unsupported,
    };
    (outcome, report)
}

fn binary_digest() -> Option<&'static str> {
    static DIGEST: OnceLock<Option<String>> = OnceLock::new();
    DIGEST
        .get_or_init(|| {
            let mut file = File::open("/proc/self/exe").ok()?;
            let mut digest = Sha256::new();
            io::copy(&mut file, &mut digest).ok()?;
            Some(format!("{:x}", digest.finalize()))
        })
        .as_deref()
}

fn failed(job: &Job, problem: Problem) -> Report {
    let mut report = Report::new(&job.fixture);
    report.problem(problem);
    engine::skip(&job.fixture, &mut report);
    report
}

fn launch(job: &Job, started: Instant) -> Result<Value, Problem> {
    job.fixture.validate()?;
    let request = serde_json::to_vec(job).map_err(|error| Problem::fail(error.to_string()))?;
    if request.len() > WORKER_INPUT_BYTES {
        return Err(Problem::fail(
            "fixture worker request exceeds its size limit",
        ));
    }
    let executable = std::env::current_exe().map_err(worker_io)?;
    let mut child = Command::new(executable)
        .arg("__worker")
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(worker_io)?;
    let mut stdin = child.stdin.take().expect("piped worker input");
    let stdout = child.stdout.take().expect("piped worker output");
    let stderr = child.stderr.take().expect("piped worker diagnostics");
    let input = thread::spawn(move || stdin.write_all(&request));
    let output = thread::spawn(move || read_bounded(stdout, WORKER_OUTPUT_BYTES));
    let diagnostic = thread::spawn(move || read_bounded(stderr, 64 * 1024));
    let deadline = started + Duration::from_millis(job.fixture.budget.timeout_ms);
    let mut timed_out = false;
    let status = loop {
        if Instant::now() >= deadline {
            timed_out = true;
            let _ = child.kill();
            break child.wait();
        }
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) => thread::sleep(Duration::from_millis(1)),
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                break Err(error);
            }
        }
    };
    let written = input
        .join()
        .map_err(|_| Problem::blocked("worker input thread failed"))?;
    let output = output
        .join()
        .map_err(|_| Problem::blocked("worker output thread failed"))?;
    let diagnostic = diagnostic
        .join()
        .map_err(|_| Problem::blocked("worker diagnostic thread failed"))?;
    let status = status.map_err(worker_io)?;
    use std::os::unix::process::ExitStatusExt;
    if timed_out || status.signal() == Some(libc::SIGXCPU) {
        return Err(Problem(
            Outcome::Timeout,
            format!(
                "worker exceeded {} ms execution budget",
                job.fixture.budget.timeout_ms
            ),
        ));
    }
    if !status.success() {
        let detail = match diagnostic {
            Ok(bytes) => String::from_utf8_lossy(&bytes).trim().to_owned(),
            Err(error) => error.to_string(),
        };
        return Err(Problem::blocked(format!(
            "fixture worker stopped ({status}): {detail}"
        )));
    }
    written.map_err(worker_io)?;
    let report: Value = serde_json::from_slice(&output.map_err(worker_io)?)
        .map_err(|error| Problem::blocked(format!("invalid worker report: {error}")))?;
    Ok(report)
}

pub fn read_bounded(mut reader: impl Read, max: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader
        .by_ref()
        .take(max as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > max {
        return Err(io::Error::other(format!("stream exceeds byte limit {max}")));
    }
    Ok(bytes)
}

fn worker_io(error: io::Error) -> Problem {
    Problem::blocked(format!("worker I/O: {error}"))
}

fn set_limits(budget: &Budget) -> io::Result<()> {
    let address_space = budget.address_space_mib * 1024 * 1024;
    let cpu_seconds = budget.timeout_ms.div_ceil(1000);
    for (resource, desired) in [
        (
            libc::RLIMIT_AS,
            libc::rlimit {
                rlim_cur: address_space as _,
                rlim_max: address_space as _,
            },
        ),
        (
            libc::RLIMIT_CPU,
            libc::rlimit {
                rlim_cur: cpu_seconds as _,
                rlim_max: (cpu_seconds + 1) as _,
            },
        ),
        (
            libc::RLIMIT_CORE,
            libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            },
        ),
    ] {
        let mut current = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        // SAFETY: Both pointers reference the layout required by libc.
        if unsafe { libc::getrlimit(resource, &mut current) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let limit = libc::rlimit {
            rlim_cur: desired.rlim_cur.min(current.rlim_cur),
            rlim_max: desired.rlim_max.min(current.rlim_max),
        };
        if unsafe { libc::setrlimit(resource, &limit) } != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

pub fn resident_bytes() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let rss = status
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))?;
    rss.split_whitespace()
        .next()?
        .parse::<u64>()
        .ok()?
        .checked_mul(1024)
}

pub fn usage() -> Option<(u64, u64, u64)> {
    let mut usage = std::mem::MaybeUninit::uninit();
    // SAFETY: libc initializes the rusage struct on success.
    if unsafe { libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) } != 0 {
        return None;
    }
    let usage = unsafe { usage.assume_init() };
    let micros = |time: libc::timeval| (time.tv_sec as u64) * 1_000_000 + time.tv_usec as u64;
    Some((
        usage.ru_maxrss as u64 * 1024,
        micros(usage.ru_utime),
        micros(usage.ru_stime),
    ))
}
