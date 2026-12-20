#![no_std]
#![cfg(feature = "ratatui-native")]

extern crate alloc;

pub mod backend;
pub mod input;
pub mod view;

#[cfg(test)]
mod tests;
