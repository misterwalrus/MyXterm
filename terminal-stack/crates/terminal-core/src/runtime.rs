use crate::vt_parser::VtEngine;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalEvent {
    Redraw {
        sequence: u64,
        cursor_row: usize,
        cursor_col: usize,
        changed_rows: Vec<usize>,
    },
}

pub struct TerminalRuntime {
    engine: VtEngine,
    cols: usize,
    rows: usize,
    sequence: u64,
    last_lines: Vec<String>,
}

impl TerminalRuntime {
    pub fn new(cols: usize, rows: usize) -> Self {
        let safe_cols = cols.max(1);
        let safe_rows = rows.max(1);
        Self {
            engine: VtEngine::new(safe_cols, safe_rows),
            cols: safe_cols,
            rows: safe_rows,
            sequence: 0,
            last_lines: Vec::new(),
        }
    }

    pub fn ingest_output(&mut self, bytes: &[u8]) -> Option<TerminalEvent> {
        if bytes.is_empty() {
            return None;
        }

        self.engine.feed_bytes(bytes);
        self.sequence += 1;
        let (cursor_row, cursor_col) = self.engine.cursor_position();
        let lines = self.screen_lines();
        let changed_rows = diff_rows(&self.last_lines, &lines);
        self.last_lines = lines;

        Some(TerminalEvent::Redraw {
            sequence: self.sequence,
            cursor_row,
            cursor_col,
            changed_rows,
        })
    }

    pub fn screen_text(&self) -> String {
        self.engine.debug_render()
    }

    pub fn screen_lines(&self) -> Vec<String> {
        self.engine
            .debug_render()
            .lines()
            .map(ToOwned::to_owned)
            .collect()
    }

    pub fn cursor_position(&self) -> (usize, usize) {
        self.engine.cursor_position()
    }

    pub fn resize(&mut self, cols: usize, rows: usize) {
        let safe_cols = cols.max(1);
        let safe_rows = rows.max(1);
        self.cols = safe_cols;
        self.rows = safe_rows;
        self.engine = VtEngine::new(safe_cols, safe_rows);
        self.last_lines.clear();
    }

    pub fn dimensions(&self) -> (usize, usize) {
        (self.cols, self.rows)
    }
}

fn diff_rows(previous: &[String], current: &[String]) -> Vec<usize> {
    let max_rows = previous.len().max(current.len());
    let mut changed = Vec::new();
    for i in 0..max_rows {
        let before = previous.get(i);
        let after = current.get(i);
        if before != after {
            changed.push(i);
        }
    }
    changed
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
                cursor_col: 5,
                changed_rows: vec![0, 1, 2, 3],
            })
        );

        assert_eq!(
            second,
            Some(TerminalEvent::Redraw {
                sequence: 2,
                cursor_row: 0,
                cursor_col: 11,
                changed_rows: vec![0],
            })
        );

        assert!(runtime.screen_text().contains("hello world"));
    }

    #[test]
    fn ignores_empty_chunks() {
        let mut runtime = TerminalRuntime::new(20, 4);
        assert_eq!(runtime.ingest_output(&[]), None);
    }

    #[test]
    fn tracks_changed_rows_for_newline_output() {
        let mut runtime = TerminalRuntime::new(20, 4);
        let _ = runtime.ingest_output(b"line1\n");
        let event = runtime.ingest_output(b"line2\n");
        match event {
            Some(TerminalEvent::Redraw { changed_rows, .. }) => {
                assert!(changed_rows.contains(&1));
            }
            None => panic!("expected redraw event"),
        }
    }
}
