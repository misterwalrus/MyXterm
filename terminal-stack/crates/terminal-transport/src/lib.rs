use terminal_core::{logging, Result, TerminalCore, TerminalError};

#[derive(Debug)]
pub struct TransportManager {
    core: TerminalCore,
}

impl TransportManager {
    pub fn new(core: TerminalCore) -> Self {
        logging::info("terminal-transport initialized");
        Self { core }
    }

    pub fn health_check(&self) -> Result<()> {
        let _ = self.core.started_at();
        Ok(())
    }

    pub fn connect_placeholder(&self) -> Result<()> {
        Err(TerminalError::TransportError(
            "SSH transport is not implemented yet",
        ))
    }
}
