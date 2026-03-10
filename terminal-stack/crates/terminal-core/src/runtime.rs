use crate::vt_parser::VtEngine;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalEvent {
    Redraw {
        sequence: u64,
        cursor_row: usize,
        cursor_col: usize,
    },
}

pub struct TerminalRuntime {
    engine: VtEngine,
    sequence: u64,
}

impl TerminalRuntime {
    pub fn new(cols: usize, rows: usize) -> Self {
        Self {
            engine: VtEngine::new(cols, rows),
            sequence: 0,
        }
    }

    pub fn ingest_output(&mut self, bytes: &[u8]) -> Option<TerminalEvent> {
        if bytes.is_empty() {
            return None;
        }

        self.engine.feed_bytes(bytes);
        self.sequence += 1;
        let (cursor_row, cursor_col) = self.engine.cursor_position();

        Some(TerminalEvent::Redraw {
            sequence: self.sequence,
            cursor_row,
            cursor_col,
        })
    }

    pub fn screen_text(&self) -> String {
        self.engine.debug_render()
    }

    pub fn cursor_position(&self) -> (usize, usize) {
        self.engine.cursor_position()
    }
}

#[cfg(test)]
mod tests {
    use super::{TerminalEvent, TerminalRuntime};

    #[test]
    fn emits_redraw_event_when_data_arrives() {
        let mut runtime = TerminalRuntime::new(20, 4);

        let first = runtime.ingest_output(b"hello");
        let second = runtime.ingest_output(b" world");

        assert_eq!(
            first,
            Some(TerminalEvent::Redraw {
                sequence: 1,
                cursor_row: 0,
                cursor_col: 5
            })
        );

        assert_eq!(
            second,
            Some(TerminalEvent::Redraw {
                sequence: 2,
                cursor_row: 0,
                cursor_col: 11
            })
        );

        assert!(runtime.screen_text().contains("hello world"));
    }

    #[test]
    fn ignores_empty_chunks() {
        let mut runtime = TerminalRuntime::new(20, 4);
        assert_eq!(runtime.ingest_output(&[]), None);
    }
}
