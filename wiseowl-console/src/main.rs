#![no_std]
#![cfg_attr(all(not(test), not(target_os = "linux")), no_main)]

extern crate alloc;

#[cfg(target_os = "linux")]
extern crate std;

#[cfg(target_os = "linux")]
use std::eprintln;
#[cfg(all(not(test), not(target_os = "linux")))]
use sunlight_ipc::{debug_log, process_yield, ProcessExit};
use sunlight_ui::{request_close, App, Canvas, Event, Theme};
#[cfg(all(not(test), not(target_os = "linux")))]
use sunlight_ui::{Window, WindowMaterial};
#[cfg(not(test))]
use sunlight_ui::{WindowConfig, WindowDecoration};

mod activity;
mod conversation;
mod health;
mod privacy;
mod transport;
mod ui;

const WIN_W: u32 = 900;
const WIN_H: u32 = 640;
const KEY_ESC: u8 = 0x01;

#[cfg(all(not(test), not(target_os = "linux")))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    debug_log("[WISEOWL-GUI] panic\n");
    loop {
        process_yield();
    }
}

struct WiseOwlApp {
    ui: ui::UiState,
}

impl WiseOwlApp {
    fn new() -> Self {
        Self {
            ui: ui::UiState::new(WIN_W, WIN_H),
        }
    }
}

#[cfg(feature = "conversation-v1-test")]
fn run_conversation_v1_gate() {
    ui::run_conversation_v1_gate();
}

#[cfg(all(not(test), feature = "delegated-session-lifecycle-ipc-v1-test"))]
fn run_delegated_session_lifecycle_gate() {
    use crate::transport::{
        ConversationTransport, NativeConversationTransport, WiseOwlConversationUiRequest,
        WiseOwlConversationUiResponse,
    };
    let mut transport = NativeConversationTransport::new();
    let response = transport.submit(WiseOwlConversationUiRequest::QueryConversationState {
        conversation_id: transport::ConversationId(1),
        session_id: transport::SessionId(1),
    });
    if matches!(
        response,
        WiseOwlConversationUiResponse::Rejected { .. } | WiseOwlConversationUiResponse::Unavailable
    ) {
        debug_log("[WISEOWL-DELEGATION] CONSOLE_FIXTURE_FAILED\n");
    }
}

impl App for WiseOwlApp {
    fn window_event(&mut self, event: sunlight_ui::WindowEvent) -> bool {
        let sunlight_ui::WindowEvent::Resized { width, height } = event;
        self.ui.width = width;
        self.ui.height = height;
        true
    }

    fn view(&mut self, canvas: &mut Canvas, theme: &Theme) {
        self.ui.draw(canvas, theme);
    }

    fn update(&mut self, event: Event) -> bool {
        match event {
            Event::KeyPress {
                keycode,
                pressed: true,
                ..
            } if keycode == KEY_ESC => {
                request_close();
                false
            }
            _ => self.ui.update(event),
        }
    }
}

#[cfg(all(not(test), not(target_os = "linux")))]
#[no_mangle]
pub extern "C" fn _start(argc: u64, argv: *const *const u8, _envp: *const *const u8) -> ! {
    sunlight_libc::launch_trace::init_from_argv(argc, argv);
    debug_log("[WISEOWL-GUI] Starting Wise Owl Console\n");
    #[cfg(feature = "conversation-v1-test")]
    run_conversation_v1_gate();
    #[cfg(feature = "delegated-session-lifecycle-ipc-v1-test")]
    run_delegated_session_lifecycle_gate();

    let mut app = WiseOwlApp::new();
    let mut window = match Window::connect_with_material(
        WindowConfig {
            width: WIN_W,
            height: WIN_H,
            title: "Wise Owl",
            decoration: WindowDecoration::CompactCloseMinimize,
        },
        WindowMaterial::Opaque,
    ) {
        Some(window) => window,
        None => {
            debug_log("[WISEOWL-GUI] window connect failed\n");
            ProcessExit::exit(1);
        }
    };

    debug_log("[WISEOWL-GUI] WINDOW_CREATED PASS\n");
    window.run(&mut app);
    debug_log("[WISEOWL-GUI] exit\n");
    ProcessExit::exit(0);
}

#[cfg(all(not(test), target_os = "linux"))]
fn main() {
    let mut app = WiseOwlApp::new();
    let result = sunlight_ui::wayland::run(
        &mut app,
        WindowConfig {
            width: WIN_W,
            height: WIN_H,
            title: "Wise Owl",
            decoration: WindowDecoration::CompactCloseMinimize,
        },
    );
    if let Err(error) = result {
        eprintln!("wiseowl Wayland failed: {error}");
        std::process::exit(1);
    }
}
