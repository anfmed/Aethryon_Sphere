//! Platform-independent foundation: errors, logging, configuration and the change journal.
#![forbid(unsafe_code)]

pub mod config;
mod error;
mod fsio;
pub mod journal;
pub mod log;
pub mod text_file;

pub use error::{Error, Result};
pub use fsio::write_atomic;
