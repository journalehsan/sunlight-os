//! Strict, explicitly bounded JavaScript subset. See docs/libc/javascript.md.
#![forbid(unsafe_code)]
mod ast;
mod lexer;
mod parser;
mod runtime;
mod value;
pub use runtime::{
    Context, EvalTimings, GcStats, HostRoot, IndexedProperties, Limits, PropertyDescriptor,
};
pub use value::{Error, ErrorKind, Handle, JsResult, Value};
