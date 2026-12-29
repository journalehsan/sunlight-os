//! Linux runner for Sunlight UI apps. Uses one xdg-toplevel and opaque
//! shared-memory buffers. Keyboard is opt-in; cursor requests are unsupported.

#[cfg(feature = "wayland-keyboard")]
mod keyboard;

use crate::{
    app::take_close_requested, App, Canvas, Event, Theme, WindowAction, WindowConfig,
    WindowDecoration, WindowEvent,
};
use rustix::event::{poll, PollFd, PollFlags};
use std::{
    boxed::Box,
    fs::File,
    os::{fd::AsFd, unix::fs::FileExt},
    time::{Duration, Instant},
    vec,
    vec::Vec,
};
use wayland_client::{
    delegate_noop,
    globals::{registry_queue_init, GlobalListContents},
    protocol::{
        wl_buffer, wl_compositor, wl_pointer, wl_registry, wl_seat, wl_shm, wl_shm_pool, wl_surface,
    },
    Connection, Dispatch, Proxy, QueueHandle,
};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;
type Size = (u32, u32);

/// Run an app in the current Wayland session until the app accepts a close.
/// The compositor owns window placement and chrome.
pub fn run(app: &mut dyn App, config: WindowConfig) -> Result<()> {
    run_with_app_id(app, config, "")
}

/// Match the xdg-toplevel to its desktop file without the .desktop suffix.
pub fn run_with_app_id(app: &mut dyn App, config: WindowConfig, app_id: &str) -> Result<()> {
    let preferred = (config.width, config.height);
    buffer_layout(preferred)?;
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<Host>(&connection)?;
    let handle = queue.handle();
    let compositor: wl_compositor::WlCompositor = globals.bind(&handle, 1..=1, ())?;
    let shm = globals.bind(&handle, 1..=1, ())?;
    let shell: xdg_wm_base::XdgWmBase = globals.bind(&handle, 1..=1, ())?;
    let surface = compositor.create_surface(&handle, ());
    let xdg = shell.get_xdg_surface(&surface, &handle, ());
    let toplevel = xdg.get_toplevel(&handle, ());
    if !app_id.is_empty() {
        toplevel.set_app_id(app_id.into());
    }
    toplevel.set_title(config.title.into());
    let seat = globals
        .bind::<wl_seat::WlSeat, _, _>(&handle, 1..=3, ())
        .ok();
    surface.commit();
    take_close_requested();
    let mut ui = Ui { app, dirty: true };
    let mut host = Host {
        events: Vec::new(),
        surface,
        shm,
        pointer: None,
        #[cfg(feature = "wayland-keyboard")]
        keyboard: keyboard::Keyboard::default(),
        input: Pointer::default(),
        preferred,
        pending_size: preferred,
        maximized: false,
        size: None,
        slots: Vec::new(),
    };
    let theme = Theme::sunlight_dark();
    let mut ready = false;
    let mut last_tick = Instant::now();
    while !take_close_requested() {
        if host.present(&handle, &mut ui, &theme)? && !ready {
            ready = true;
            last_tick = Instant::now();
            connection.flush()?;
            ui.dirty |= ui.app.on_ready();
            continue;
        }
        queue.flush()?;
        if !ready {
            queue.blocking_dispatch(&mut host)?;
        } else if queue.dispatch_pending(&mut host)? == 0 {
            if let Some(reader) = queue.prepare_read() {
                let interval = Duration::from_millis(ui.app.poll_timeout_ms());
                let timeout = interval.saturating_sub(last_tick.elapsed()).try_into()?;
                let fd = reader.connection_fd();
                let mut fds = vec![PollFd::new(&fd, PollFlags::IN)];
                fds.extend(
                    ui.app
                        .wayland_inputs()
                        .into_iter()
                        .map(|fd| PollFd::from_borrowed_fd(fd, PollFlags::IN)),
                );
                match poll(&mut fds, Some(&timeout)) {
                    Ok(0) => (),
                    Ok(_) => {
                        let input_ready = fds[1..].iter().any(|fd| !fd.revents().is_empty());
                        if !fds[0].revents().is_empty() {
                            reader.read()?;
                            queue.dispatch_pending(&mut host)?;
                        } else {
                            drop(reader);
                        }
                        if input_ready {
                            ui.dispatch(HostEvent::Input(Event::Tick));
                            last_tick = Instant::now();
                        }
                    }
                    Err(rustix::io::Errno::INTR) => continue,
                    Err(error) => return Err(error.into()),
                }
            }
        }
        for event in host.events.drain(..) {
            let press = match &event {
                HostEvent::Press(_, serial) => Some(*serial),
                _ => None,
            };
            ui.dispatch(event);
            if config.decoration == WindowDecoration::Client {
                match ui.app.take_window_action() {
                    Some(WindowAction::Drag) => {
                        if let (Some(seat), Some(serial)) = (&seat, press) {
                            toplevel._move(seat, serial);
                        }
                    }
                    Some(WindowAction::Minimize) => toplevel.set_minimized(),
                    Some(WindowAction::MaximizeToggle) if host.maximized => {
                        toplevel.unset_maximized()
                    }
                    Some(WindowAction::MaximizeToggle) => toplevel.set_maximized(),
                    Some(WindowAction::Close) => ui.dispatch(HostEvent::Close),
                    None => {}
                }
            }
        }
        if ready && last_tick.elapsed() >= Duration::from_millis(ui.app.poll_timeout_ms()) {
            ui.dispatch(HostEvent::Input(Event::Tick));
            last_tick = Instant::now();
        }
    }
    toplevel.destroy();
    xdg.destroy();
    host.surface.destroy();
    for slot in host.slots {
        slot.buffer.destroy();
    }
    shell.destroy();
    connection.flush()?;
    Ok(())
}

struct Ui<'a> {
    app: &'a mut dyn App,
    dirty: bool,
}

enum HostEvent {
    Input(Event),
    Press(Event, u32),
    Configure(Option<WindowEvent>),
    Close,
}

impl Ui<'_> {
    fn dispatch(&mut self, event: HostEvent) {
        self.dirty |= match event {
            HostEvent::Input(event) | HostEvent::Press(event, _) => {
                crate::DesktopShortcut::from_event(event)
                    .and_then(|shortcut| self.app.desktop_shortcut(shortcut))
                    .unwrap_or_else(|| self.app.update(event))
            }
            HostEvent::Configure(event) => {
                if let Some(event) = event {
                    self.app.window_event(event);
                }
                true
            }
            HostEvent::Close => self.app.close_requested(),
        }
    }

    fn draw(&mut self, pixels: &mut [u32], (width, height): Size, theme: &Theme) {
        self.app
            .view(&mut Canvas::new(pixels, width, width, height), theme);
        self.dirty = false;
    }
}

#[derive(Default)]
struct Pointer {
    position: Option<(i32, i32)>,
    pressed: u8,
}

impl Pointer {
    fn enter(&mut self, x: f64, y: f64) -> Option<Event> {
        self.position = Some((0, 0));
        self.motion(x, y)
    }

    fn motion(&mut self, x: f64, y: f64) -> Option<Event> {
        let position = self.position.as_mut()?;
        *position = (x.floor() as i32, y.floor() as i32);
        Some(Event::mouse_move(position.0, position.1))
    }

    fn leave(&mut self) -> Option<Event> {
        self.pressed = 0;
        self.position.take()?;
        Some(Event::PointerOwnership {
            owned: false,
            captured: false,
        })
    }

    fn button(&mut self, code: u32, state: wl_pointer::ButtonState) -> Option<Event> {
        let (x, y) = self.position?;
        let button = match code {
            0x110..=0x112 => (code - 0x110) as u8,
            _ => return None,
        };
        let mask = 1 << button;
        match state {
            wl_pointer::ButtonState::Pressed => {
                self.pressed |= mask;
                Some(Event::mouse_down(x, y, button))
            }
            wl_pointer::ButtonState::Released if self.pressed & mask != 0 => {
                self.pressed &= !mask;
                Some(if button == 0 {
                    Event::click(x, y)
                } else {
                    Event::mouse_up(x, y, button)
                })
            }
            _ => None,
        }
    }
}

struct Slot {
    size: Size,
    file: File,
    buffer: wl_buffer::WlBuffer,
    busy: bool,
}

fn buffer_layout((width, height): Size) -> Result<(i32, i32)> {
    let pixels = u64::from(width) * u64::from(height);
    if pixels == 0 || pixels > (64 * 1024 * 1024) / 4 {
        return Err("Wayland window size is outside the shared-memory limit".into());
    }
    Ok(((width * 4) as i32, (pixels * 4) as i32))
}

struct Host {
    events: Vec<HostEvent>,
    surface: wl_surface::WlSurface,
    shm: wl_shm::WlShm,
    pointer: Option<wl_pointer::WlPointer>,
    #[cfg(feature = "wayland-keyboard")]
    keyboard: keyboard::Keyboard,
    input: Pointer,
    preferred: Size,
    pending_size: Size,
    maximized: bool,
    size: Option<Size>,
    slots: Vec<Slot>,
}

impl Host {
    fn input(&mut self, event: Option<Event>) {
        self.events.extend(event.map(HostEvent::Input));
    }

    fn present(
        &mut self,
        handle: &QueueHandle<Self>,
        ui: &mut Ui<'_>,
        theme: &Theme,
    ) -> Result<bool> {
        let Some(size) = self.size.filter(|_| ui.dirty) else {
            return Ok(false);
        };
        self.slots.retain(|slot| {
            if !slot.busy && slot.size != size {
                slot.buffer.destroy();
                false
            } else {
                true
            }
        });
        let (stride, bytes) = buffer_layout(size)?;
        let slot = if let Some(index) = self.slots.iter().position(|slot| !slot.busy) {
            &mut self.slots[index]
        } else if self.slots.len() < 2 {
            let file = tempfile::tempfile()?;
            file.set_len(bytes as u64)?;
            let pool = self.shm.create_pool(file.as_fd(), bytes, handle, ());
            let buffer = pool.create_buffer(
                0,
                size.0 as i32,
                size.1 as i32,
                stride,
                wl_shm::Format::Xrgb8888,
                handle,
                (),
            );
            pool.destroy();
            self.slots.push(Slot {
                size,
                file,
                buffer,
                busy: false,
            });
            self.slots.last_mut().unwrap()
        } else {
            return Ok(false);
        };
        let mut pixels = vec![0u32; bytes as usize / 4];
        ui.draw(&mut pixels, size, theme);
        slot.file.write_all_at(bytemuck::cast_slice(&pixels), 0)?;
        self.surface.attach(Some(&slot.buffer), 0, 0);
        self.surface.damage(0, 0, size.0 as i32, size.1 as i32);
        self.surface.commit();
        slot.busy = true;
        Ok(true)
    }
}

delegate_noop!(Host: ignore wl_compositor::WlCompositor);
delegate_noop!(Host: ignore wl_surface::WlSurface);
delegate_noop!(Host: ignore wl_shm::WlShm);
delegate_noop!(Host: ignore wl_shm_pool::WlShmPool);

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Host {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<xdg_wm_base::XdgWmBase, ()> for Host {
    fn event(
        _: &mut Self,
        shell: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            shell.pong(serial);
        }
    }
}

impl Dispatch<xdg_toplevel::XdgToplevel, ()> for Host {
    fn event(
        host: &mut Self,
        _: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_toplevel::Event::Configure {
                width,
                height,
                states,
            } => {
                host.maximized = states.chunks_exact(4).any(|bytes| {
                    u32::from_ne_bytes(bytes.try_into().unwrap())
                        == xdg_toplevel::State::Maximized as u32
                });
                host.pending_size = (
                    u32::try_from(width)
                        .ok()
                        .filter(|&value| value != 0)
                        .unwrap_or(host.preferred.0),
                    u32::try_from(height)
                        .ok()
                        .filter(|&value| value != 0)
                        .unwrap_or(host.preferred.1),
                );
            }
            xdg_toplevel::Event::Close => host.events.push(HostEvent::Close),
            _ => {}
        }
    }
}

impl Dispatch<xdg_surface::XdgSurface, ()> for Host {
    fn event(
        host: &mut Self,
        surface: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            surface.ack_configure(serial);
            let (width, height) = host.pending_size;
            let resized = host.size != Some((width, height));
            host.size = Some((width, height));
            host.events.push(HostEvent::Configure(
                resized.then_some(WindowEvent::Resized { width, height }),
            ));
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for Host {
    fn event(
        host: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities { capabilities } = event {
            let has_pointer = match capabilities {
                wayland_client::WEnum::Value(caps) => caps.contains(wl_seat::Capability::Pointer),
                wayland_client::WEnum::Unknown(bits) => {
                    bits & wl_seat::Capability::Pointer.bits() != 0
                }
            };
            #[cfg(feature = "wayland-keyboard")]
            {
                let has_keyboard = match capabilities {
                    wayland_client::WEnum::Value(caps) => {
                        caps.contains(wl_seat::Capability::Keyboard)
                    }
                    wayland_client::WEnum::Unknown(bits) => {
                        bits & wl_seat::Capability::Keyboard.bits() != 0
                    }
                };
                host.keyboard_capability(seat, handle, has_keyboard);
            }
            if has_pointer && host.pointer.is_none() {
                host.pointer = Some(seat.get_pointer(handle, ()));
            } else if !has_pointer {
                if let Some(pointer) = host.pointer.take() {
                    let input = host.input.leave();
                    host.input(input);
                    if pointer.version() >= 3 {
                        pointer.release();
                    }
                }
            }
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for Host {
    fn event(
        host: &mut Self,
        pointer: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if host.pointer.as_ref() != Some(pointer) {
            return;
        }
        let input = match event {
            wl_pointer::Event::Enter {
                surface,
                surface_x,
                surface_y,
                ..
            } if surface == host.surface => {
                host.input(Some(Event::PointerOwnership {
                    owned: true,
                    captured: false,
                }));
                host.input.enter(surface_x, surface_y)
            }
            wl_pointer::Event::Leave { surface, .. } if surface == host.surface => {
                host.input.leave()
            }
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => host.input.motion(surface_x, surface_y),
            wl_pointer::Event::Button {
                button,
                serial,
                state: wayland_client::WEnum::Value(state),
                ..
            } => {
                let event = host.input.button(button, state);
                if state == wl_pointer::ButtonState::Pressed {
                    host.events
                        .extend(event.map(|event| HostEvent::Press(event, serial)));
                    return;
                }
                event
            }
            wl_pointer::Event::Axis {
                axis: wayland_client::WEnum::Value(wl_pointer::Axis::VerticalScroll),
                value,
                ..
            } if value != 0.0 => host.input.position.map(|(x, y)| Event::MouseWheel {
                x,
                y,
                delta: if value > 0.0 { -1 } else { 1 },
            }),
            _ => None,
        };
        host.input(input);
    }
}

impl Dispatch<wl_buffer::WlBuffer, ()> for Host {
    fn event(
        host: &mut Self,
        buffer: &wl_buffer::WlBuffer,
        event: wl_buffer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_buffer::Event::Release = event {
            if let Some(slot) = host.slots.iter_mut().find(|slot| slot.buffer == *buffer) {
                slot.busy = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{widgets::Label, Rect};
    use wl_pointer::ButtonState::{Pressed, Released};

    struct Form(&'static str);

    impl App for Form {
        fn update(&mut self, event: Event) -> bool {
            if matches!(
                event,
                Event::Click {
                    x: 12..=40,
                    y: 8..=24
                }
            ) {
                self.0 = "42";
                return true;
            }
            false
        }

        fn view(&mut self, canvas: &mut Canvas, theme: &Theme) {
            let bounds = Rect::new(0, 0, 64, 32);
            canvas.fill_rect(bounds, theme.bg);
            Label::new(bounds, self.0).draw(canvas, theme);
        }
    }

    #[test]
    fn motion_then_click_repaints_the_updated_label() {
        let theme = Theme::sunlight_dark();
        let size = (64, 32);
        let mut ready = [0; 64 * 32];
        let mut actual = ready;
        let mut expected = ready;
        let mut form = Form("Ready");
        let mut ui = Ui {
            app: &mut form,
            dirty: true,
        };
        let mut pointer = Pointer::default();
        ui.draw(&mut ready, size, &theme);
        for event in [
            pointer.enter(1.0, 1.0),
            pointer.motion(18.5, 12.25),
            pointer.button(0x110, Pressed),
        ] {
            ui.dispatch(HostEvent::Input(event.unwrap()));
        }
        assert!(!ui.dirty);
        let click = pointer.button(0x110, Released).unwrap();
        assert_eq!(click, Event::click(18, 12));
        ui.dispatch(HostEvent::Input(click));
        assert!(ui.dirty);
        ui.draw(&mut actual, size, &theme);
        assert!(!ui.dirty);
        Form("42").view(&mut Canvas::new(&mut expected, 64, 64, 32), &theme);
        assert_ne!(actual, ready);
        assert_eq!(actual, expected);
    }

    #[test]
    fn leave_discards_press_and_only_enter_restores_focus() {
        let mut pointer = Pointer::default();
        assert_eq!(pointer.motion(2.0, 3.0), None);
        assert_eq!(pointer.button(0x110, Pressed), None);
        pointer.enter(18.0, 12.0);
        assert_eq!(
            pointer.button(0x110, Pressed),
            Some(Event::mouse_down(18, 12, 0))
        );
        assert_eq!(
            pointer.leave(),
            Some(Event::PointerOwnership {
                owned: false,
                captured: false
            })
        );
        assert_eq!(pointer.motion(19.0, 12.0), None);
        assert_eq!(pointer.button(0x110, Released), None);
        pointer.enter(19.0, 12.0);
        assert_eq!(pointer.button(0x110, Released), None);
    }
}
