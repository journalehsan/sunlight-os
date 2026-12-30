//! Compile the production console surface without the shell or GUI dependency tree.
extern crate alloc;
extern crate self as sunlight_tui;
extern crate self as sunlight_ui_terminal;

#[path = "../../../sunlight-tui/src/terminal_cell.rs"]
mod terminal_cell;
pub use terminal_cell::{paint_terminal_symbol, TermCell};
#[path = "../../../sunlight-tty/src/grid.rs"]
#[allow(dead_code)] // Shell result markers are outside the console surface.
pub mod grid;
#[path = "../../../sunlight-tty/src/vt100.rs"]
mod vt100;
#[path = "../../../sunlight-tui/src/width.rs"]
pub mod width;
pub use grid::TerminalGrid as TerminalCore;
#[path = "../../../ipc/src/winsize.rs"]
mod winsize;
pub use winsize::TerminalWinsize as Size;
#[path = "../../../sunlight-ui-terminal/src/contract.rs"]
mod contract;
pub use contract::{Error, PhysicalKey, PollState, TerminalBackend};
#[path = "../../../services/sunlight-terminal/src/conhost.rs"]
pub mod conhost;
#[path = "../../../sunlight-ui-terminal/src/osc.rs"]
pub mod osc;
