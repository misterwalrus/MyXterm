use std::error::Error;
use std::fmt::{Display, Formatter};

pub type Result<T> = std::result::Result<T, TerminalError>;

#[derive(Debug)]
pub enum TerminalError {
    InitializationFailed(String),
    TransportError(String),
    Io(String),
    InvalidInput(String),
}

impl Display for TerminalError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InitializationFailed(msg) => write!(f, "initialization failed: {msg}"),
            Self::TransportError(msg) => write!(f, "transport error: {msg}"),
            Self::Io(msg) => write!(f, "io error: {msg}"),
            Self::InvalidInput(msg) => write!(f, "invalid input: {msg}"),
        }
    }
}

impl Error for TerminalError {}

impl From<std::io::Error> for TerminalError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value.to_string())
    }
}
