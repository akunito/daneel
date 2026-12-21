//! State model, action registry, config tree, error codes, `--json` envelope, logging, shell quoting.

pub mod action;
pub mod config;
pub mod detect;
pub mod error;
pub mod keymap;
pub mod log;
pub mod place;
pub mod quote;
pub mod redact;
pub mod state;
pub mod theme;

pub use error::{Code, Error, Exit};
