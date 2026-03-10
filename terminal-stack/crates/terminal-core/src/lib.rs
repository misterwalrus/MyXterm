//! Shared primitives for the terminal stack.

pub mod error;
pub mod input;
pub mod logging;
pub mod runtime;
pub mod screen_buffer;
pub mod vt_parser;

use std::time::SystemTime;

pub use error::{Result, TerminalError};

#[derive(Debug, Clone)]
pub struct TerminalCore {
    started_at: SystemTime,
}

impl TerminalCore {
    pub fn initialize() -> Result<Self> {
        logging::info("terminal-core initialized");
        Ok(Self {
            started_at: SystemTime::now(),
        })
    }

    pub fn started_at(&self) -> SystemTime {
        self.started_at
    }
}
