use vte::{Params, Parser, Perform};

pub struct VtEngine {
    parser: Parser,
    state: TerminalState,
}

impl VtEngine {
    pub fn new(cols: usize, rows: usize) -> Self {
        Self {
            parser: Parser::new(),
            state: TerminalState::new(cols, rows),
        }
    }

    pub fn feed_bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.parser.advance(&mut self.state, *byte);
        }
    }

    pub fn cursor_position(&self) -> (usize, usize) {
        (self.state.cursor_row, self.state.cursor_col)
    }

    pub fn debug_render(&self) -> String {
        self.state.debug_render()
    }
}

#[derive(Debug, Clone)]
struct TerminalState {
    cols: usize,
    rows: usize,
    cursor_row: usize,
    cursor_col: usize,
    grid: Vec<Vec<char>>,
}

impl TerminalState {
    fn new(cols: usize, rows: usize) -> Self {
        let safe_cols = cols.max(1);
        let safe_rows = rows.max(1);
        Self {
            cols: safe_cols,
            rows: safe_rows,
            cursor_row: 0,
            cursor_col: 0,
            grid: vec![vec![' '; safe_cols]; safe_rows],
        }
    }

    fn put_char(&mut self, ch: char) {
        if self.cursor_row < self.rows && self.cursor_col < self.cols {
            self.grid[self.cursor_row][self.cursor_col] = ch;
        }

        self.cursor_col += 1;
        if self.cursor_col >= self.cols {
            self.cursor_col = 0;
            self.line_feed();
        }
    }

    fn carriage_return(&mut self) {
        self.cursor_col = 0;
    }

    fn line_feed(&mut self) {
        if self.cursor_row + 1 >= self.rows {
            self.scroll_up();
        } else {
            self.cursor_row += 1;
        }
    }

    fn backspace(&mut self) {
        if self.cursor_col > 0 {
            self.cursor_col -= 1;
        }
    }

    fn horizontal_tab(&mut self) {
        let next_tab_stop = ((self.cursor_col / 8) + 1) * 8;
        self.cursor_col = next_tab_stop.min(self.cols.saturating_sub(1));
    }

    fn scroll_up(&mut self) {
        if !self.grid.is_empty() {
            self.grid.remove(0);
            self.grid.push(vec![' '; self.cols]);
        }
    }

    fn move_up(&mut self, n: usize) {
        self.cursor_row = self.cursor_row.saturating_sub(n.max(1));
    }

    fn move_down(&mut self, n: usize) {
        let max_row = self.rows.saturating_sub(1);
        self.cursor_row = (self.cursor_row + n.max(1)).min(max_row);
    }

    fn move_right(&mut self, n: usize) {
        let max_col = self.cols.saturating_sub(1);
        self.cursor_col = (self.cursor_col + n.max(1)).min(max_col);
    }

    fn move_left(&mut self, n: usize) {
        self.cursor_col = self.cursor_col.saturating_sub(n.max(1));
    }

    fn move_to(&mut self, row_1based: usize, col_1based: usize) {
        let max_row = self.rows.saturating_sub(1);
        let max_col = self.cols.saturating_sub(1);
        self.cursor_row = row_1based.saturating_sub(1).min(max_row);
        self.cursor_col = col_1based.saturating_sub(1).min(max_col);
    }

    fn clear_screen(&mut self) {
        for row in &mut self.grid {
            for cell in row.iter_mut() {
                *cell = ' ';
            }
        }
        self.move_to(1, 1);
    }

    fn clear_line(&mut self, mode: usize) {
        if self.cursor_row >= self.rows {
            return;
        }

        match mode {
            1 => {
                for col in 0..=self.cursor_col.min(self.cols.saturating_sub(1)) {
                    self.grid[self.cursor_row][col] = ' ';
                }
            }
            2 => {
                for col in 0..self.cols {
                    self.grid[self.cursor_row][col] = ' ';
                }
            }
            _ => {
                for col in self.cursor_col..self.cols {
                    self.grid[self.cursor_row][col] = ' ';
                }
            }
        }
    }

    fn debug_render(&self) -> String {
        let mut out = String::new();
        for row in &self.grid {
            let line: String = row.iter().collect();
            out.push_str(line.trim_end());
            out.push('\n');
        }
        out
    }
}

fn param_or_default(params: &Params, index: usize, default: usize) -> usize {
    params
        .iter()
        .nth(index)
        .and_then(|p| p.first().copied())
        .map(usize::from)
        .filter(|v| *v > 0)
        .unwrap_or(default)
}

impl Perform for TerminalState {
    fn print(&mut self, c: char) {
        self.put_char(c);
    }

    fn execute(&mut self, byte: u8) {
        match byte {
            b'\n' => self.line_feed(),
            b'\r' => self.carriage_return(),
            0x08 => self.backspace(),
            b'\t' => self.horizontal_tab(),
            _ => {}
        }
    }

    fn csi_dispatch(
        &mut self,
        params: &Params,
        _intermediates: &[u8],
        _ignore: bool,
        action: char,
    ) {
        match action {
            'A' => self.move_up(param_or_default(params, 0, 1)),
            'B' => self.move_down(param_or_default(params, 0, 1)),
            'C' => self.move_right(param_or_default(params, 0, 1)),
            'D' => self.move_left(param_or_default(params, 0, 1)),
            'H' | 'f' => {
                let row = param_or_default(params, 0, 1);
                let col = param_or_default(params, 1, 1);
                self.move_to(row, col);
            }
            'J' => {
                let mode = param_or_default(params, 0, 0);
                if mode == 2 {
                    self.clear_screen();
                }
            }
            'K' => self.clear_line(param_or_default(params, 0, 0)),
            'm' => {
                // SGR style handling is deferred to later milestones.
            }
            _ => {}
        }
    }

    fn esc_dispatch(&mut self, _intermediates: &[u8], _ignore: bool, _byte: u8) {}

    fn hook(
        &mut self,
        _params: &Params,
        _intermediates: &[u8],
        _ignore: bool,
        _action: char,
    ) {
    }

    fn put(&mut self, _byte: u8) {}

    fn unhook(&mut self) {}

    fn osc_dispatch(&mut self, _params: &[&[u8]], _bell_terminated: bool) {}
}

#[cfg(test)]
mod tests {
    use super::VtEngine;

    #[test]
    fn parses_plain_text_and_newlines() {
        let mut engine = VtEngine::new(20, 4);
        engine.feed_bytes(b"hello\nworld");

        let render = engine.debug_render();
        assert!(render.contains("hello"));
        assert!(render.contains("world"));
    }

    #[test]
    fn handles_cursor_positioning() {
        let mut engine = VtEngine::new(10, 3);
        engine.feed_bytes(b"12345\x1b[2;3HXY");

        let render = engine.debug_render();
        let lines: Vec<&str> = render.lines().collect();
        assert!(lines[1].starts_with("  XY"));
    }

    #[test]
    fn handles_clear_screen() {
        let mut engine = VtEngine::new(10, 3);
        engine.feed_bytes(b"abc\x1b[2Jdone");

        let render = engine.debug_render();
        assert!(render.lines().next().unwrap_or("").starts_with("done"));
    }
}
