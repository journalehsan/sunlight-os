//! Optional, immediate-mode Sunlight UI widgets. Keep one Controller per
//! independent transport. Multiple views can borrow its latest snapshot.
#![cfg_attr(target_os = "none", no_std)]
extern crate alloc;

mod platform;
mod session;
mod widgets;
pub use session::*;
pub use sunlight_media::{AudioStreamInfo, PlaybackState as State};
pub use widgets::*;

#[cfg(target_os = "linux")]
mod file;
#[cfg(target_os = "linux")]
pub use file::LocalFile;

mod media_bus;
pub use media_bus::VideoSessionLink;
