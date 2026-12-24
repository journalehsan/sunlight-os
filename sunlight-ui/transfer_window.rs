//! Shared native Files and Vertex transfer controller.
use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Condvar, Mutex, MutexGuard,
    },
    thread::{self, JoinHandle},
};

use sunlight_libc::file_ops::job::{
    self, Choice, Conflict, Counts, History, Observer, Outcome, Request, ResultSet, State,
};
use sunlight_ui::{
    app::{Window, WindowConfig},
    clipboard::{self, FileClipboard},
    Event, Point, Rect, WindowDecoration,
};

#[path = "transfer_view.rs"]
mod view;

const WIDTH: u32 = 552;
const COMPACT: u32 = 190;
const DETAILED: u32 = 450;
const QUEUE: usize = 3;
const PRESENT_DELAY_NS: u64 = 400_000_000;
static NEXT: AtomicU64 = AtomicU64::new(1);

fn now() -> u64 {
    sunlight_ipc::monotonic::monotonic_now_ns()
        .unwrap_or_else(|_| sunlight_ipc::monotonic_millis().saturating_mul(1_000_000))
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Command {
    #[default]
    Run,
    Pause,
    Cancel,
}

struct Status {
    state: State,
    command: Command,
    decision: Option<Choice>,
    apply: Option<Choice>,
    counts: Counts,
    current: String,
    conflict: Option<Conflict>,
    result: Option<ResultSet>,
    active_ns: u64,
    active_since: Option<u64>,
    paused_ns: u64,
    paused_since: Option<u64>,
    revision: u64,
}

impl Status {
    fn new() -> Self {
        Self {
            state: State::Queued,
            command: Command::Run,
            decision: None,
            apply: None,
            counts: Counts::default(),
            current: String::new(),
            conflict: None,
            result: None,
            active_ns: 0,
            active_since: None,
            paused_ns: 0,
            paused_since: None,
            revision: 0,
        }
    }

    fn change(&mut self, state: State) {
        if self.state == state {
            return;
        }
        let time = now();
        let active = matches!(
            state,
            State::Running | State::PauseRequested | State::Finalizing
        );
        if active {
            self.active_since.get_or_insert(time);
        } else if let Some(start) = self.active_since.take() {
            self.active_ns = self.active_ns.saturating_add(time.saturating_sub(start));
        }
        if state == State::Paused {
            self.paused_since.get_or_insert(time);
        } else if let Some(start) = self.paused_since.take() {
            self.paused_ns = self.paused_ns.saturating_add(time.saturating_sub(start));
        }
        self.state = state;
        self.revision += 1;
    }

    fn active(&self, time: u64) -> u64 {
        self.active_ns.saturating_add(
            self.active_since
                .map_or(0, |start| time.saturating_sub(start)),
        )
    }
}

struct Shared {
    status: Mutex<Status>,
    control: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Status> {
        self.status
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }
}

struct Worker {
    shared: Arc<Shared>,
    phase: State,
}

impl Worker {
    fn checkpoint_with(&self, commit: bool) -> bool {
        let mut status = self.shared.lock();
        while status.command == Command::Pause {
            status.change(State::Paused);
            status = self
                .shared
                .control
                .wait(status)
                .unwrap_or_else(|poison| poison.into_inner());
        }
        if status.command == Command::Cancel {
            status.change(State::Cancelling);
            return false;
        }
        status.change(if commit {
            State::Finalizing
        } else {
            self.phase
        });
        true
    }
}

impl Observer for Worker {
    fn phase(&mut self, phase: State) {
        self.phase = phase;
        let mut status = self.shared.lock();
        let next = if status.command == Command::Cancel && !phase.terminal() {
            State::Cancelling
        } else if status.command == Command::Pause && !phase.terminal() {
            State::PauseRequested
        } else {
            phase
        };
        status.change(next);
    }
    fn checkpoint(&mut self) -> bool {
        self.checkpoint_with(false)
    }
    fn begin_commit(&mut self) -> bool {
        self.checkpoint_with(true)
    }
    fn progress(&mut self, counts: Counts) {
        let mut status = self.shared.lock();
        status.counts = counts;
        status.revision += 1;
    }
    fn current(&mut self, path: &str) {
        let mut status = self.shared.lock();
        status.current.clear();
        status.current.push_str(path);
        status.revision += 1;
    }
    fn conflict(&mut self, conflict: Conflict) -> Choice {
        let mut status = self.shared.lock();
        if status.command == Command::Cancel {
            return Choice::Cancel;
        }
        if let Some(apply) = status.apply {
            return apply;
        }
        status.conflict = Some(conflict);
        status.change(State::WaitingForConflict);
        while status.decision.is_none() && status.command != Command::Cancel {
            status = self
                .shared
                .control
                .wait(status)
                .unwrap_or_else(|poison| poison.into_inner());
        }
        status.conflict = None;
        status.revision += 1;
        if status.command == Command::Cancel {
            Choice::Cancel
        } else {
            status.change(self.phase);
            status.decision.take().unwrap_or(Choice::Cancel)
        }
    }
}

struct Queued {
    request: Request,
    clipboard: FileClipboard,
}

struct Active {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
    clipboard: FileClipboard,
    id: u64,
    destination: String,
    start: u64,
    settled: Option<u64>,
    history: Box<History>,
}

impl Active {
    fn command(&self, command: Command) {
        let mut status = self.shared.lock();
        if status.state.terminal() || status.command == Command::Cancel {
            return;
        }
        status.command = command;
        match command {
            Command::Cancel => status.change(State::Cancelling),
            Command::Pause => status.change(State::PauseRequested),
            Command::Run => status.change(State::ResumeRequested),
        }
        self.shared.control.notify_all();
    }
}

pub struct Completion {
    pub message: String,
    pub success: bool,
}

pub struct TransferWindow {
    queue: VecDeque<Queued>,
    active: Option<Active>,
    window: Option<Window>,
    details: bool,
    focused: bool,
    focus: usize,
    pointer: Point,
    apply: bool,
    light: bool,
    close_confirm: bool,
    closing: bool,
    note: Option<&'static str>,
    last_paint: u64,
    painted_revision: u64,
}

impl TransferWindow {
    pub fn new() -> Self {
        Self {
            queue: VecDeque::new(),
            active: None,
            window: None,
            details: false,
            focus: 0,
            focused: false,
            pointer: Point::new(-1, -1),
            apply: false,
            light: false,
            close_confirm: false,
            closing: false,
            note: None,
            last_paint: 0,
            painted_revision: 0,
        }
    }

    pub fn enqueue(&mut self, item: FileClipboard, destination: &str) -> Result<(), &'static str> {
        if self.closing {
            return Err("Transfers are closing for this window");
        }
        if item.paths.len() > job::MAX_SOURCES {
            return Err("Select up to 64 items for one transfer");
        }
        if self.queue.len() >= QUEUE {
            return Err("The transfer queue is full");
        }
        let duplicate = |other: &FileClipboard, dir: &str| {
            item.id == other.id && (item.cut || dir == destination)
        };
        if self.active.as_ref().is_some_and(|active| {
            active.settled.is_none() && duplicate(&active.clipboard, &active.destination)
        }) || self
            .queue
            .iter()
            .any(|other| duplicate(&other.clipboard, &other.request.destination))
        {
            return Err("This transfer is already running or queued");
        }
        let id = sunlight_ipc::current_process_generation().rotate_left(32)
            ^ sunlight_libc::getpid().rotate_left(16)
            ^ NEXT.fetch_add(1, Ordering::Relaxed);
        let request = Request {
            id,
            cut: item.cut,
            paths: item.paths.clone(),
            destination: destination.to_owned(),
        };
        self.light = sunlight_libc::env::getenv(b"SUNLIGHT_THEME") == Some("light");
        self.queue.push_back(Queued {
            request,
            clipboard: item,
        });
        self.painted_revision = u64::MAX;
        Ok(())
    }

    pub fn poll_timeout(&self) -> u64 {
        if self.window.is_some() {
            45
        } else if self.active.is_some() || !self.queue.is_empty() {
            80
        } else {
            200
        }
    }

    pub fn busy(&self) -> bool {
        !self.queue.is_empty()
            || self
                .active
                .as_ref()
                .is_some_and(|active| active.settled.is_none())
    }

    pub fn request_host_close(&mut self) -> bool {
        if !self.busy() {
            return true;
        }
        if self.close_confirm {
            self.cancel_for_close();
        }
        self.close_confirm = true;
        self.note = Some("Close again to cancel transfers and close Files.");
        self.painted_revision = u64::MAX;
        false
    }

    pub fn cancel_for_close(&mut self) {
        self.closing = true;
        self.queue.clear();
        if let Some(active) = &self.active {
            active.command(Command::Cancel);
        }
    }

    pub fn can_close(&self) -> bool {
        self.closing && !self.busy()
    }

    pub fn reopen_admission(&mut self) {
        self.closing = false;
        self.close_confirm = false;
        self.note = None;
    }

    fn start(&mut self, queued: Queued, time: u64) -> Result<(), &'static str> {
        let Queued { request, clipboard } = queued;
        if clipboard.cut {
            if !clipboard::claim_cut(clipboard.id) {
                return Err("This cut selection changed or is already in use");
            }
            if !clipboard::get_files().is_ok_and(|current| current == clipboard) {
                clipboard::finish_cut_claim(clipboard.id, 0);
                return Err("The cut clipboard changed before the move started");
            }
        }
        let id = request.id;
        let destination = request.destination.clone();
        let shared = Arc::new(Shared {
            status: Mutex::new(Status::new()),
            control: Condvar::new(),
        });
        let mailbox = Arc::clone(&shared);
        let thread = thread::Builder::new()
            .name("file-transfer".into())
            .stack_size(384 * 1024)
            .spawn(move || {
                let mut worker = Worker {
                    shared: Arc::clone(&mailbox),
                    phase: State::Queued,
                };
                let result = job::run(&job::Native, &request, &mut worker);
                let mut status = mailbox.lock();
                status.result = Some(result);
                status.revision += 1;
            })
            .map_err(|_| {
                if clipboard.cut {
                    clipboard::finish_cut_claim(clipboard.id, 0);
                }
                "Cannot start a transfer worker"
            })?;
        self.active = Some(Active {
            shared,
            thread: Some(thread),
            clipboard,
            id,
            destination,
            start: time,
            settled: None,
            history: Box::new(History::default()),
        });
        self.note = None;
        self.apply = false;
        self.focus = 0;
        self.painted_revision = u64::MAX;
        Ok(())
    }

    fn settle(&mut self, time: u64) -> Option<Completion> {
        let active = self.active.as_mut()?;
        if !active.thread.as_ref()?.is_finished() {
            return None;
        }
        let joined = active.thread.take().unwrap().join().is_ok();
        let mut status = active.shared.lock();
        if !joined || status.result.is_none() {
            status.change(State::Failed);
            status.result = Some(ResultSet {
                state: State::Failed,
                outcomes: Vec::new(),
                error: Some("Transfer worker stopped unexpectedly"),
            });
        }
        let result = status.result.as_ref().unwrap();
        let moved = committed(&result.outcomes);
        let success = result.state == State::Completed;
        let mut message = if let Some(error) = result.error {
            error.to_owned()
        } else if result.state == State::Cancelled {
            "Transfer cancelled. Published items were kept.".into()
        } else {
            format!(
                "{} item(s) {}",
                moved.count_ones(),
                if active.clipboard.cut {
                    "moved"
                } else {
                    "copied"
                }
            )
        };
        if active.clipboard.cut && !clipboard::finish_cut_claim(active.clipboard.id, moved) {
            message.push_str(". Could not reconcile the cut clipboard.");
        }
        active.settled = Some(time);
        sunlight_ipc::debug_log(&format!(
            "[FILE-OPS] id={} state={:?} bytes={} items={} failed={} skipped={} active_ns={} paused_ns={}\n",
            active.id, result.state, status.counts.bytes, status.counts.done, status.counts.failed,
            status.counts.skipped, status.active(time), status.paused_ns,
        ));
        Some(Completion { message, success })
    }

    pub fn tick(&mut self) -> Option<Completion> {
        if self.active.is_none() {
            let queued = self.queue.pop_front()?;
            if let Err(error) = self.start(queued, now()) {
                return Some(Completion {
                    message: error.into(),
                    success: false,
                });
            }
        }
        let time = now();
        let completion = self.settle(time);
        let active = self.active.as_mut()?;
        let (state, revision, conflict, counts, elapsed) = {
            let status = active.shared.lock();
            (
                status.state,
                status.revision,
                status.conflict.is_some(),
                status.counts,
                status.active(time),
            )
        };
        let settled = active.settled.is_some();
        if settled
            && (self.closing
                || (state == State::Completed
                    && (self.window.is_none()
                        || !self.queue.is_empty()
                        || time.saturating_sub(active.settled.unwrap()) >= 850_000_000)))
        {
            self.active = None;
            if self.queue.is_empty() {
                self.window = None;
            }
            return completion;
        }
        let graph = if !settled && !active.clipboard.cut && counts.total.is_some() {
            active.history.record(time, elapsed, counts.bytes)
        } else {
            false
        };
        if self.window.is_none()
            && !self.closing
            && (conflict
                || self.close_confirm
                || (settled && state != State::Completed)
                || time.saturating_sub(active.start) >= PRESENT_DELAY_NS)
        {
            let height = if self.details || conflict {
                DETAILED
            } else {
                COMPACT
            };
            if let Some(window) = Window::connect(WindowConfig {
                width: WIDTH,
                height,
                title: "Sunlight File Operations",
                decoration: WindowDecoration::Normal,
            }) {
                window.manage_close();
                window.set_size_hints(sunlight_ipc::sgp::SizeHints {
                    min: [400, height as i32],
                    max: [0, 0],
                });
                self.window = Some(window);
                self.painted_revision = u64::MAX;
            } else {
                active.command(Command::Cancel);
            }
        }
        let mut redraw = false;
        if let Some(window) = self.window.as_mut() {
            let expected = if self.details || conflict {
                DETAILED
            } else {
                COMPACT
            };
            if window.height < expected || (window.height == DETAILED && expected == COMPACT) {
                window.set_size_hints(sunlight_ipc::sgp::SizeHints {
                    min: [400, expected as i32],
                    max: [0, 0],
                });
                redraw |= window.set_client_size_in_work_area(window.width, expected);
            }
            let event = window.poll_event_timeout(1);
            redraw |= window.take_window_event().is_some();
            let close = window.take_window_close_requested();
            if !window.is_valid() {
                self.window = None;
            } else if close {
                if settled {
                    self.active = None;
                    self.window = None;
                } else {
                    self.note = Some("Use Minimize to hide this window while the transfer runs.");
                    redraw = true;
                }
            } else {
                redraw |= self.input(event, conflict, settled, state);
            }
        }
        let animated =
            state == State::Preparing || (graph && state == State::Running && self.details);
        if self.active.is_some()
            && self.window.is_some()
            && (redraw
                || ((animated || revision != self.painted_revision)
                    && (time.saturating_sub(self.last_paint) >= job::SAMPLE_NS
                        || conflict
                        || settled)))
        {
            view::paint(self, time);
            self.painted_revision = revision;
            self.last_paint = time;
        }
        completion
    }

    fn buttons(window: &Window, conflict: bool) -> [Rect; 3] {
        let y = window.height as i32 - 50;
        let right = window.width as i32 - 20;
        if conflict {
            [
                Rect::new(20, y, 108, 32),
                Rect::new(right - 202, y, 114, 32),
                Rect::new(right - 78, y, 78, 32),
            ]
        } else {
            [
                Rect::new(20, y, 128, 32),
                Rect::new(right - 188, y, 96, 32),
                Rect::new(right - 80, y, 80, 32),
            ]
        }
    }

    fn input(&mut self, event: Event, conflict: bool, settled: bool, state: State) -> bool {
        let Some(window) = self.window.as_ref() else {
            return false;
        };
        let buttons = Self::buttons(window, conflict);
        let index = match event {
            Event::MouseMove { x, y } => {
                let changed = self.pointer.y != y || (self.pointer.x < 129) != (x < 129);
                self.pointer = Point::new(x, y);
                return changed && (self.details || conflict);
            }
            Event::FocusChanged { focused } => {
                self.focused = focused;
                return true;
            }
            Event::KeyPress {
                keycode: 0x0f,
                pressed: true,
                shift,
                ..
            } => {
                self.focus = (self.focus + if shift { 2 } else { 1 }) % 3;
                return true;
            }
            Event::Key('\n' | '\r' | ' ') => Some(self.focus),
            Event::Key('a' | 'A') if conflict => {
                self.apply = !self.apply;
                return true;
            }
            Event::Click { x, y } => {
                if conflict
                    && Rect::new(20, window.height as i32 - 86, 260, 24).contains(Point::new(x, y))
                {
                    self.apply = !self.apply;
                    return true;
                }
                buttons
                    .iter()
                    .position(|button| button.contains(Point::new(x, y)))
            }
            _ => None,
        };
        let Some(index) = index else {
            return false;
        };
        self.focus = index;
        let Some(active) = self.active.as_ref() else {
            return false;
        };
        if conflict {
            let choice = [Choice::Skip, Choice::KeepBoth, Choice::Cancel][index];
            if choice == Choice::Cancel {
                active.command(Command::Cancel);
            } else {
                let mut status = active.shared.lock();
                if status.state == State::WaitingForConflict {
                    status.decision = Some(choice);
                    if self.apply {
                        status.apply = Some(choice);
                    }
                    active.shared.control.notify_all();
                }
            }
        } else {
            match index {
                0 => self.details = !self.details,
                1 if !settled && matches!(state, State::Running | State::Preparing) => {
                    active.command(Command::Pause)
                }
                1 if !settled && matches!(state, State::Paused | State::PauseRequested) => {
                    active.command(Command::Run)
                }
                2 if settled => {
                    self.active = None;
                    self.window = None;
                }
                2 => active.command(Command::Cancel),
                _ => (),
            }
        }
        true
    }
}

impl Drop for TransferWindow {
    fn drop(&mut self) {
        self.cancel_for_close();
        if let Some(active) = self.active.as_mut() {
            if let Some(thread) = active.thread.take() {
                let _ = thread.join();
                if active.clipboard.cut {
                    if let Some(result) = &active.shared.lock().result {
                        clipboard::finish_cut_claim(
                            active.clipboard.id,
                            committed(&result.outcomes),
                        );
                    }
                }
            }
        }
    }
}

fn committed(outcomes: &[Outcome]) -> u64 {
    outcomes
        .iter()
        .take(job::MAX_SOURCES)
        .enumerate()
        .fold(0, |mask, (index, outcome)| {
            if *outcome == Outcome::Completed {
                mask | (1 << index)
            } else {
                mask
            }
        })
}
