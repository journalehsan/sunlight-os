use serde::{Deserialize, Serialize};
#[cfg(target_os = "linux")]
mod host;
mod ui;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
enum State {
    Queued,
    Connecting,
    Downloading,
    Pausing,
    Paused,
    Retry,
    Finalizing,
    Completed,
    Failed,
    Cancelling,
    Cancelled,
}
use State::*;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct Job {
    id: u64,
    url: String,
    name: String,
    folder: String,
    state: State,
    error: String,
    count: usize,
    tag: Option<String>,
    total: Option<u64>,
    parts: Vec<u64>,
    active: usize,
    speed: u64,
    history: Vec<u64>,
    tries: u8,
    digest: String,
    #[serde(default)]
    expected: String,
}
impl Job {
    fn bytes(&self) -> u64 {
        self.parts.iter().sum()
    }
    fn busy(&self) -> bool {
        matches!(
            self.state,
            Connecting | Downloading | Pausing | Finalizing | Cancelling
        )
    }
    fn pause(&self) -> bool {
        matches!(self.state, Queued | Retry) || self.state == Downloading && self.tag.is_some()
    }
    fn resume(&self) -> bool {
        matches!(self.state, Paused | Failed) && (self.tag.is_some() || self.bytes() == 0)
    }
    fn category(&self, k: usize) -> bool {
        match k {
            0 => true,
            1 => self.busy(),
            2 => matches!(self.state, Queued | Retry),
            3 => self.state == Completed,
            4 => self.state == Failed,
            _ => false,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct Queue {
    jobs: Vec<Job>,
    limit: usize,
    connections: usize,
    next: u64,
}
impl Default for Queue {
    fn default() -> Self {
        Self {
            jobs: vec![],
            limit: 2,
            connections: 4,
            next: 1,
        }
    }
}
#[derive(Debug, Serialize, Deserialize, Clone)]
enum Action {
    List,
    Add(String, String, String, String),
    Pause(u64),
    Resume(u64),
    Remove(u64),
    First(u64),
    Limit,
    Connections,
}
type Snapshot = (Queue, String);
#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use std::io::Read;
    let root = host::root()?;
    let arg = std::env::args().nth(1).unwrap_or_default();
    if arg == "--worker" {
        return host::serve(root);
    }
    let mut url = String::new();
    if arg == "--review" {
        std::io::stdin().take(2049).read_to_string(&mut url)?;
        sunlight_fetch::managed::source(&url).map_err(std::io::Error::other)?;
    }
    let (tx, rx) = host::client(root);
    if arg == "--add" || arg == "--list" || arg == "--cycle-connections" {
        if arg == "--cycle-connections" {
            tx.send(Action::Connections).unwrap();
        }
        if arg == "--add" {
            std::io::stdin().take(2049).read_to_string(&mut url)?;
            tx.send(Action::Add(
                url.trim().into(),
                String::new(),
                String::new(),
                String::new(),
            ))
            .unwrap();
        }
        loop {
            let (q, e) = rx.recv().map_err(std::io::Error::other)?;
            if !e.is_empty() {
                if e == "Added" || e == "Updated" {
                    break;
                }
                return Err(std::io::Error::other(e));
            }
            if arg == "--list" {
                for j in q.jobs {
                    println!("{} {:?} {} {}", j.id, j.state, j.bytes(), j.error)
                }
                break;
            }
        }
        return Ok(());
    }
    sunlight_ui::wayland::run_with_app_id(
        &mut ui::Manager::new(tx, rx, url),
        ui::config(),
        "org.sunlight.Downloads",
    )
    .map_err(|e| std::io::Error::other(e.to_string()))
}
#[cfg(not(target_os = "linux"))]
fn main() {
    let (tx, _) = std::sync::mpsc::sync_channel(1);
    let (_, rx) = std::sync::mpsc::channel();
    let mut app = ui::Manager::new(tx, rx, String::new());
    if let Some(mut window) = sunlight_ui::app::Window::connect(ui::config()) {
        window.run(&mut app);
    }
}
