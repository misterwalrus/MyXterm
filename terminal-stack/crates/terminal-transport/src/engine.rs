use terminal_core::input::{encode_key_event, KeyEvent};
use terminal_core::runtime::{TerminalEvent, TerminalRuntime};
use terminal_core::{Result, TerminalCore, TerminalError};

use crate::{SshConfig, SshPtySession, TransportManager};

pub struct HeadlessTerminalEngine {
    transport: TransportManager,
    session: Option<SshPtySession>,
    runtime: TerminalRuntime,
}

impl HeadlessTerminalEngine {
    pub fn new(cols: usize, rows: usize) -> Result<Self> {
        let core = TerminalCore::initialize()?;
        let transport = TransportManager::new(core);
        transport.health_check()?;

        Ok(Self {
            transport,
            session: None,
            runtime: TerminalRuntime::new(cols, rows),
        })
    }

    pub async fn open_ssh(&mut self, config: &SshConfig) -> Result<()> {
        if self.session.is_some() {
            return Err(TerminalError::TransportError(
                "session is already open".to_string(),
            ));
        }

        let session = self.transport.connect_ssh_pty(config).await?;
        self.session = Some(session);
        Ok(())
    }

    pub fn is_connected(&self) -> bool {
        self.session.is_some()
    }

    pub async fn send_input(&mut self, bytes: &[u8]) -> Result<()> {
        let session = self.require_session_mut()?;
        session.write_input(bytes).await
    }

    pub async fn send_key_event(&mut self, event: KeyEvent) -> Result<()> {
        let encoded = encode_key_event(event);
        if encoded.is_empty() {
            return Ok(());
        }
        self.send_input(&encoded).await
    }

    pub async fn poll_output(&mut self, max_bytes: usize) -> Result<Option<TerminalEvent>> {
        let session = self.require_session_mut()?;
        let bytes = session.read_stdout_chunk(max_bytes).await?;
        if bytes.is_empty() {
            return Ok(None);
        }

        Ok(self.runtime.ingest_output(&bytes))
    }

    pub fn get_screen(&self) -> String {
        self.runtime.screen_text()
    }

    pub fn cursor_position(&self) -> (usize, usize) {
        self.runtime.cursor_position()
    }

    pub fn resize(&mut self, cols: usize, rows: usize) {
        self.runtime.resize(cols, rows);
    }

    pub fn dimensions(&self) -> (usize, usize) {
        self.runtime.dimensions()
    }

    pub async fn close(&mut self) -> Result<()> {
        match self.session.take() {
            Some(session) => session.close().await,
            None => Ok(()),
        }
    }

    pub async fn terminate(&mut self) -> Result<()> {
        match self.session.take() {
            Some(session) => session.terminate().await,
            None => Ok(()),
        }
    }

    fn require_session_mut(&mut self) -> Result<&mut SshPtySession> {
        self.session
            .as_mut()
            .ok_or_else(|| TerminalError::TransportError("session is not open".to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::HeadlessTerminalEngine;

    #[test]
    fn creates_engine_with_disconnected_state() {
        let engine = HeadlessTerminalEngine::new(80, 24).expect("engine init should succeed");
        assert!(!engine.is_connected());
    }

    #[tokio::test]
    async fn send_input_without_session_fails() {
        let mut engine = HeadlessTerminalEngine::new(80, 24).expect("engine init should succeed");
        let err = engine
            .send_input(b"ls\n")
            .await
            .expect_err("send without session must fail");
        assert!(err.to_string().contains("session is not open"));
    }
}
