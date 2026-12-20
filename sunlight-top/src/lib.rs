#![no_std]
#![cfg(feature = "ratatui-native")]

extern crate alloc;

pub use sunlight_tui::{backend, input};
pub mod view;

#[cfg(test)]
mod tests;
