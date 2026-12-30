use crate::conhost::{
    pipe::{self, Service},
    Event, Host, Read,
};
use crate::prism::{self, ConsoleApi, Environment, Input};
use alloc::{string::String, vec::Vec};
use core::cell::RefCell;
#[cfg(target_os = "none")]
use sunlight_libc as libc;

struct Session<'a, W> {
    host: Host<W>,
    service: &'a RefCell<Service>,
}

pub fn run(mut service: Service) -> u8 {
    let Ok(Some(Event::Resize(x, y))) = service.next_event(true) else {
        return 1;
    };
    let service = RefCell::new(service);
    let Ok(mut host) = Host::new(x, y, |bytes| {
        service.borrow_mut().send(bytes);
    }) else {
        return 1;
    };
    host.start_prism();
    let mut session = Session {
        host,
        service: &service,
    };
    prism::run(
        &mut session,
        &crate::profile::moonlight().prompt,
        crate::scoped::windows_session(),
    )
}
impl<W: FnMut(&[u8])> ConsoleApi for Session<'_, W> {
    fn write_console_w(&mut self, text: &str) {
        self.host.write_console_w(text)
    }
    fn set_console_text_attribute(&mut self, attr: u8) {
        self.host.set_console_text_attribute(attr)
    }
    fn begin_prompt(&mut self) {
        self.host.begin_prompt()
    }
    fn prompt_ready(&mut self) {
        self.host.prompt_ready()
    }
    fn interactive(&self) -> bool {
        true
    }
    fn columns(&self) -> usize {
        self.host.get_console_screen_buffer_info().size.0.into()
    }
    fn read_console_w(&mut self) -> Input {
        loop {
            match self.host.read_console_w() {
                Read::CtrlCEvent => continue,
                Read::Text(line) => return Input::Line(line),
                Read::Pending => {}
            }
            let Ok(Some(event)) = self.service.borrow_mut().next_event(true) else {
                return Input::Closed;
            };
            if matches!(event, Event::Resize(..)) {
                self.host.clear_prompt();
            }
            if self.host.enqueue(event).is_err() {
                return Input::Closed;
            }
            if matches!(event, Event::Resize(..)) {
                return Input::Resized;
            }
        }
    }
    fn launch(&mut self, argv: &[String], cwd: &str, env: &Environment) -> u8 {
        let Some(mut child) = Child::spawn(argv, cwd, env) else {
            return 127;
        };
        let mut bytes = [0; 4096];
        let mut carry = Vec::new();
        let mut osc = sunlight_ui_terminal::osc::OscParser::new();
        let mut interrupted = false;
        loop {
            // Check input even under sustained child output. Keep shell editing
            // and the private control channel out of the child's standard input.
            match self.service.borrow_mut().next_event(false) {
                Ok(Some(Event::CtrlCEvent)) => {
                    child.interrupt();
                    interrupted = true
                }
                Ok(Some(e @ Event::Resize(..))) => {
                    let _ = self.host.enqueue(e);
                }
                Ok(Some(Event::Key(c))) => child.key(c),
                Ok(Some(Event::Physical(key))) => {
                    if let Some(c) = crate::conhost::editing_char(key) {
                        child.key(c)
                    }
                }
                Ok(None) => {}
                Err(_) => {
                    child.stop();
                    return 130;
                }
            }
            for _ in 0..8 {
                let Some(n) = child.read(&mut bytes) else {
                    break;
                };
                if n == 0 {
                    break;
                }
                carry.extend_from_slice(&bytes[..n]);
                let len = match core::str::from_utf8(&carry) {
                    Err(e) if e.error_len().is_none() => e.valid_up_to(),
                    _ => carry.len(),
                };
                self.host
                    .write_child(&mut osc, &String::from_utf8_lossy(&carry[..len]));
                carry.drain(..len);
            }
            if let Some(code) = child.finished() {
                if !carry.is_empty() {
                    self.host
                        .write_child(&mut osc, &String::from_utf8_lossy(&carry))
                }
                if interrupted {
                    self.write_console_w("^C\r\n");
                    return 130;
                }
                return code;
            }
        }
    }
}

#[cfg(target_os = "linux")]
struct Child {
    process: std::process::Child,
    output: std::io::PipeReader,
    input: std::io::PipeWriter,
    eof: bool,
}
#[cfg(target_os = "linux")]
impl Child {
    fn spawn(args: &[String], cwd: &str, env: &Environment) -> Option<Self> {
        use std::os::unix::process::CommandExt;
        let (output, writer) = std::io::pipe().ok()?;
        let (reader, input) = std::io::pipe().ok()?;
        let process = std::process::Command::new(&args[0])
            .args(&args[1..])
            .current_dir(cwd)
            .envs(env)
            .process_group(0)
            .stdin(reader)
            .stdout(writer.try_clone().ok()?)
            .stderr(writer)
            .spawn()
            .ok()?;
        Some(Self {
            process,
            output,
            input,
            eof: false,
        })
    }
    fn read(&mut self, buf: &mut [u8]) -> Option<usize> {
        use std::io::Read;
        if !pipe::ready(&self.output, 1, 0).ok()? {
            return None;
        }
        let n = self.output.read(buf).ok()?;
        self.eof = n == 0;
        Some(n)
    }
    fn key(&mut self, c: char) {
        use std::io::Write;
        if pipe::ready(&self.input, 4, 0) == Ok(true) {
            let _ = self.input.write_all(c.encode_utf8(&mut [0; 4]).as_bytes());
        }
    }
    fn finished(&mut self) -> Option<u8> {
        if !self.eof {
            return None;
        }
        use std::os::unix::process::ExitStatusExt;
        let status = self.process.try_wait().ok()??;
        Some(
            status
                .code()
                .unwrap_or_else(|| 128 + status.signal().unwrap_or(0)) as u8,
        )
    }
    fn signal(&self, signal: i32) {
        // SAFETY: this unreaped child leads a private process group.
        unsafe {
            libc::kill(-(self.process.id() as i32), signal);
        }
    }
    fn interrupt(&self) {
        self.signal(libc::SIGINT)
    }
    fn stop(&mut self) {
        self.signal(libc::SIGKILL);
        let _ = self.process.wait();
    }
}

#[cfg(target_os = "none")]
struct Child {
    pid: u64,
    output: pipe::Owned,
    input: pipe::Owned,
    eof: bool,
}
#[cfg(target_os = "none")]
impl Child {
    fn spawn(args: &[String], _: &str, env: &Environment) -> Option<Self> {
        let (output, writer) = pipe::pair().ok()?;
        let (reader, input) = pipe::pair().ok()?;
        let argv: Vec<_> = args.iter().map(String::as_bytes).collect();
        let mut blob = Vec::new();
        for index in 0..sunlight_ipc::spawn_env::MAX_ENTRIES {
            // SAFETY: inherited, immutable environment initialized by crt0.
            let ptr = unsafe { libc::env::entry(index) };
            if ptr.is_null() {
                break;
            }
            let n = unsafe { libc::crt0::cstr_len(ptr, sunlight_ipc::spawn_env::MAX_ENTRY_BYTES) };
            let entry = unsafe { core::slice::from_raw_parts(ptr, n) };
            if core::str::from_utf8(entry)
                .ok()?
                .split_once('=')
                .is_some_and(|(key, _)| !env.contains_key(key))
            {
                blob.extend_from_slice(entry);
                blob.push(0)
            }
        }
        for (k, v) in env {
            blob.extend_from_slice(alloc::format!("{k}={v}\0").as_bytes())
        }
        let pid = ["/bin/", "/usr/bin/"].iter().find_map(|dir| {
            let path = if args[0].contains('/') {
                args[0].clone()
            } else {
                alloc::format!("{dir}{}", args[0])
            };
            libc::spawn_with_stdio_env(
                path.as_bytes(),
                &argv,
                Some(reader.0),
                Some(writer.0),
                Some(writer.0),
                &blob,
            )
            .ok()
        })?;
        Some(Self {
            pid,
            output,
            input,
            eof: false,
        })
    }
    fn read(&mut self, buf: &mut [u8]) -> Option<usize> {
        if !pipe::ready(self.output.0, 1, 0).ok()? {
            return None;
        }
        let n = libc::read(self.output.0, buf).ok()?;
        self.eof = n == 0;
        Some(n)
    }
    fn key(&mut self, c: char) {
        if pipe::ready(self.input.0, 4, 0) == Ok(true) {
            let _ = libc::write(self.input.0, c.encode_utf8(&mut [0; 4]).as_bytes());
        }
    }
    fn finished(&mut self) -> Option<u8> {
        if !self.eof {
            return None;
        }
        libc::try_waitpid(self.pid).ok()?.map(|n| n as u8)
    }
    fn interrupt(&self) {
        let _ = libc::kill(self.pid, 2);
    }
    fn stop(&mut self) {
        let _ = libc::kill(self.pid, 9);
        let _ = libc::waitpid(self.pid);
    }
}
