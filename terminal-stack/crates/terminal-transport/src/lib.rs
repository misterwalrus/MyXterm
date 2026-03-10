use std::process::Stdio;

pub mod engine;

use terminal_core::{logging, Result, TerminalCore, TerminalError};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

#[derive(Debug, Clone)]
pub struct SshConfig {
    pub target: String,
    pub port: u16,
    pub remote_command: Option<String>,
    pub disable_pubkey_auth: bool,
    pub identity_file: Option<String>,
    pub batch_mode: bool,
}

impl SshConfig {
    pub fn new(target: impl Into<String>, port: u16) -> Result<Self> {
        let target = target.into();
        if target.trim().is_empty() {
            return Err(TerminalError::InvalidInput(
                "SSH target cannot be empty".to_string(),
            ));
        }

        Ok(Self {
            target,
            port,
            remote_command: None,
            disable_pubkey_auth: false,
            identity_file: None,
            batch_mode: false,
        })
    }
}

#[derive(Debug)]
pub struct SshPtySession {
    child: Child,
    stdin: ChildStdin,
    stdout: ChildStdout,
}

impl SshPtySession {
    pub async fn write_input(&mut self, bytes: &[u8]) -> Result<()> {
        self.stdin.write_all(bytes).await?;
        self.stdin.flush().await?;
        Ok(())
    }

    pub async fn read_stdout_chunk(&mut self, max_bytes: usize) -> Result<Vec<u8>> {
        let mut buf = vec![0_u8; max_bytes.max(1)];
        let n = self.stdout.read(&mut buf).await?;
        buf.truncate(n);
        Ok(buf)
    }

    pub async fn close(mut self) -> Result<()> {
        // Ensure remote shell receives EOF.
        self.stdin.shutdown().await?;

        let status = self.child.wait().await?;
        if status.success() {
            Ok(())
        } else {
            Err(TerminalError::TransportError(format!(
                "ssh process exited with status {status}"
            )))
        }
    }

    pub async fn terminate(mut self) -> Result<()> {
        self.child.kill().await?;
        let _ = self.child.wait().await?;
        Ok(())
    }
}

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

    pub async fn connect_ssh_pty(&self, config: &SshConfig) -> Result<SshPtySession> {
        let mut cmd = Command::new("ssh");
        cmd.arg("-tt")
            .arg("-p")
            .arg(config.port.to_string());

        if config.disable_pubkey_auth {
            cmd.arg("-o")
                .arg("PubkeyAuthentication=no");
        }

        if let Some(identity_file) = &config.identity_file {
            cmd.arg("-i")
                .arg(identity_file)
                .arg("-o")
                .arg("IdentitiesOnly=yes");
        }
        if config.batch_mode {
            cmd.arg("-o").arg("BatchMode=yes");
        }

        cmd.arg(&config.target);

        if let Some(remote_command) = &config.remote_command {
            cmd.arg(remote_command);
        }

        cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());

        let mut child = cmd.spawn().map_err(|err| {
            TerminalError::TransportError(format!("failed to launch ssh process: {err}"))
        })?;

        let stdin = child.stdin.take().ok_or_else(|| {
            TerminalError::TransportError("failed to capture ssh stdin".to_string())
        })?;
        let stdout = child.stdout.take().ok_or_else(|| {
            TerminalError::TransportError("failed to capture ssh stdout".to_string())
        })?;

        Ok(SshPtySession {
            child,
            stdin,
            stdout,
        })
    }

    pub async fn run_ssh_tty_passthrough(&self, config: &SshConfig) -> Result<()> {
        let mut cmd = Command::new("ssh");
        cmd.arg("-tt")
            .arg("-p")
            .arg(config.port.to_string());

        if config.disable_pubkey_auth {
            cmd.arg("-o").arg("PubkeyAuthentication=no");
        }

        if let Some(identity_file) = &config.identity_file {
            cmd.arg("-i")
                .arg(identity_file)
                .arg("-o")
                .arg("IdentitiesOnly=yes");
        }
        if config.batch_mode {
            cmd.arg("-o").arg("BatchMode=yes");
        }

        cmd.arg(&config.target);

        if let Some(remote_command) = &config.remote_command {
            cmd.arg(remote_command);
        }

        cmd.stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit());

        let status = cmd
            .status()
            .await
            .map_err(|err| TerminalError::TransportError(format!("failed to launch ssh process: {err}")))?;

        if status.success() {
            Ok(())
        } else {
            Err(TerminalError::TransportError(format!(
                "ssh process exited with status {status}"
            )))
        }
    }
}
