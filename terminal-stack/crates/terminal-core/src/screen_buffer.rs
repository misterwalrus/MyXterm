#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    Default,
    Indexed(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextAttributes {
    pub bold: bool,
    pub underline: bool,
    pub inverse: bool,
    pub fg: Color,
    pub bg: Color,
}

impl Default for TextAttributes {
    fn default() -> Self {
        Self {
            bold: false,
            underline: false,
            inverse: false,
            fg: Color::Default,
            bg: Color::Default,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub attrs: TextAttributes,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            ch: ' ',
            attrs: TextAttributes::default(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Cursor {
    row: usize,
    col: usize,
}

#[derive(Debug, Clone)]
struct Screen {
    grid: Vec<Vec<Cell>>,
}

impl Screen {
    fn new(cols: usize, rows: usize) -> Self {
        Self {
            grid: vec![vec![Cell::default(); cols]; rows],
        }
    }

    fn clear_all(&mut self) {
        for row in &mut self.grid {
            for cell in row.iter_mut() {
                *cell = Cell::default();
            }
        }
    }

    fn clear_row_range(&mut self, row: usize, col_start: usize, col_end_exclusive: usize) {
        if row >= self.grid.len() {
            return;
        }

        let row_len = self.grid[row].len();
        let start = col_start.min(row_len);
        let end = col_end_exclusive.min(row_len);
        for col in start..end {
            self.grid[row][col] = Cell::default();
        }
    }

    fn put_cell(&mut self, row: usize, col: usize, cell: Cell) {
        if row < self.grid.len() && col < self.grid[row].len() {
            self.grid[row][col] = cell;
        }
    }

    fn scroll_up_region(&mut self, top: usize, bottom: usize) {
        if top >= bottom || bottom >= self.grid.len() {
            return;
        }

        for row in top..bottom {
            self.grid[row] = self.grid[row + 1].clone();
        }
        self.grid[bottom] = vec![Cell::default(); self.grid[bottom].len()];
    }

    fn render_plain_text(&self) -> String {
        let mut out = String::new();
        for row in &self.grid {
            let line: String = row.iter().map(|c| c.ch).collect();
            out.push_str(line.trim_end());
            out.push('\n');
        }
        out
    }
}

#[derive(Debug, Clone)]
pub struct ScreenBuffer {
    cols: usize,
    rows: usize,
    cursor: Cursor,
    saved_cursor: Cursor,
    current_attrs: TextAttributes,
    scroll_top: usize,
    scroll_bottom: usize,
    using_alternate: bool,
    primary: Screen,
    alternate: Screen,
}

impl ScreenBuffer {
    pub fn new(cols: usize, rows: usize) -> Self {
        let safe_cols = cols.max(1);
        let safe_rows = rows.max(1);
        Self {
            cols: safe_cols,
            rows: safe_rows,
            cursor: Cursor { row: 0, col: 0 },
            saved_cursor: Cursor { row: 0, col: 0 },
            current_attrs: TextAttributes::default(),
            scroll_top: 0,
            scroll_bottom: safe_rows - 1,
            using_alternate: false,
            primary: Screen::new(safe_cols, safe_rows),
            alternate: Screen::new(safe_cols, safe_rows),
        }
    }

    pub fn cursor_position(&self) -> (usize, usize) {
        (self.cursor.row, self.cursor.col)
    }

    pub fn is_using_alternate(&self) -> bool {
        self.using_alternate
    }

    pub fn current_attributes(&self) -> TextAttributes {
        self.current_attrs
    }

    pub fn render_plain_text(&self) -> String {
        self.active_screen().render_plain_text()
    }

    pub fn put_char(&mut self, ch: char) {
        let row = self.cursor.row;
        let col = self.cursor.col;
        let cell = Cell {
            ch,
            attrs: self.current_attrs,
        };
        self.active_screen_mut().put_cell(row, col, cell);

        self.cursor.col += 1;
        if self.cursor.col >= self.cols {
            self.cursor.col = 0;
            self.line_feed();
        }
    }

    pub fn carriage_return(&mut self) {
        self.cursor.col = 0;
    }

    pub fn line_feed(&mut self) {
        if self.cursor.row >= self.scroll_bottom {
            let top = self.scroll_top;
            let bottom = self.scroll_bottom;
            self.active_screen_mut().scroll_up_region(top, bottom);
        } else {
            self.cursor.row += 1;
        }
    }

    pub fn backspace(&mut self) {
        if self.cursor.col > 0 {
            self.cursor.col -= 1;
        }
    }

    pub fn horizontal_tab(&mut self) {
        let next_tab_stop = ((self.cursor.col / 8) + 1) * 8;
        self.cursor.col = next_tab_stop.min(self.cols.saturating_sub(1));
    }

    pub fn move_up(&mut self, n: usize) {
        self.cursor.row = self.cursor.row.saturating_sub(n.max(1));
    }

    pub fn move_down(&mut self, n: usize) {
        let max_row = self.rows.saturating_sub(1);
        self.cursor.row = (self.cursor.row + n.max(1)).min(max_row);
    }

    pub fn move_right(&mut self, n: usize) {
        let max_col = self.cols.saturating_sub(1);
        self.cursor.col = (self.cursor.col + n.max(1)).min(max_col);
    }

    pub fn move_left(&mut self, n: usize) {
        self.cursor.col = self.cursor.col.saturating_sub(n.max(1));
    }

    pub fn move_to(&mut self, row_1based: usize, col_1based: usize) {
        let max_row = self.rows.saturating_sub(1);
        let max_col = self.cols.saturating_sub(1);
        self.cursor.row = row_1based.saturating_sub(1).min(max_row);
        self.cursor.col = col_1based.saturating_sub(1).min(max_col);
    }

    pub fn clear_screen(&mut self) {
        self.active_screen_mut().clear_all();
        self.move_to(1, 1);
    }

    pub fn clear_line(&mut self, mode: usize) {
        let row = self.cursor.row;
        let col = self.cursor.col;
        let cols = self.cols;
        match mode {
            1 => {
                self.active_screen_mut().clear_row_range(
                    row,
                    0,
                    col.saturating_add(1),
                );
            }
            2 => {
                self.active_screen_mut().clear_row_range(row, 0, cols);
            }
            _ => {
                self.active_screen_mut()
                    .clear_row_range(row, col, cols);
            }
        }
    }

    pub fn set_scroll_region(&mut self, top_1based: usize, bottom_1based: usize) {
        let top = top_1based.saturating_sub(1).min(self.rows.saturating_sub(1));
        let bottom = bottom_1based.saturating_sub(1).min(self.rows.saturating_sub(1));
        if top < bottom {
            self.scroll_top = top;
            self.scroll_bottom = bottom;
            self.move_to(1, 1);
        }
    }

    pub fn reset_scroll_region(&mut self) {
        self.scroll_top = 0;
        self.scroll_bottom = self.rows.saturating_sub(1);
    }

    pub fn enter_alternate_screen(&mut self) {
        self.saved_cursor = self.cursor;
        self.using_alternate = true;
        self.alternate.clear_all();
        self.move_to(1, 1);
        self.reset_scroll_region();
    }

    pub fn exit_alternate_screen(&mut self) {
        self.using_alternate = false;
        self.cursor = self.saved_cursor;
        self.reset_scroll_region();
    }

    pub fn apply_sgr(&mut self, params: &[usize]) {
        if params.is_empty() {
            self.current_attrs = TextAttributes::default();
            return;
        }

        for code in params {
            match *code {
                0 => self.current_attrs = TextAttributes::default(),
                1 => self.current_attrs.bold = true,
                4 => self.current_attrs.underline = true,
                7 => self.current_attrs.inverse = true,
                22 => self.current_attrs.bold = false,
                24 => self.current_attrs.underline = false,
                27 => self.current_attrs.inverse = false,
                30..=37 => self.current_attrs.fg = Color::Indexed((*code - 30) as u8),
                39 => self.current_attrs.fg = Color::Default,
                40..=47 => self.current_attrs.bg = Color::Indexed((*code - 40) as u8),
                49 => self.current_attrs.bg = Color::Default,
                90..=97 => self.current_attrs.fg = Color::Indexed((*code - 90 + 8) as u8),
                100..=107 => self.current_attrs.bg = Color::Indexed((*code - 100 + 8) as u8),
                _ => {}
            }
        }
    }

    fn active_screen(&self) -> &Screen {
        if self.using_alternate {
            &self.alternate
        } else {
            &self.primary
        }
    }

    fn active_screen_mut(&mut self) -> &mut Screen {
        if self.using_alternate {
            &mut self.alternate
        } else {
            &mut self.primary
        }
    }
}
