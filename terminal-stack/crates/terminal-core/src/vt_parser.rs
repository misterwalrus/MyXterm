use crate::screen_buffer::{ScreenBuffer, TextAttributes};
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
        self.state.buffer.cursor_position()
    }

    pub fn is_using_alternate_screen(&self) -> bool {
        self.state.buffer.is_using_alternate()
    }

    pub fn current_attributes(&self) -> TextAttributes {
        self.state.buffer.current_attributes()
    }

    pub fn debug_render(&self) -> String {
        self.state.buffer.render_plain_text()
    }
}

#[derive(Debug, Clone)]
struct TerminalState {
    buffer: ScreenBuffer,
}

impl TerminalState {
    fn new(cols: usize, rows: usize) -> Self {
        Self {
            buffer: ScreenBuffer::new(cols, rows),
        }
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

fn collect_params(params: &Params) -> Vec<usize> {
    params
        .iter()
        .map(|p| p.first().copied().map(usize::from).unwrap_or(0))
        .collect()
}

impl Perform for TerminalState {
    fn print(&mut self, c: char) {
        self.buffer.put_char(c);
    }

    fn execute(&mut self, byte: u8) {
        match byte {
            b'\n' => self.buffer.line_feed(),
            b'\r' => self.buffer.carriage_return(),
            0x08 => self.buffer.backspace(),
            b'\t' => self.buffer.horizontal_tab(),
            _ => {}
        }
    }

    fn csi_dispatch(
        &mut self,
        params: &Params,
        intermediates: &[u8],
        _ignore: bool,
        action: char,
    ) {
        match action {
            'A' => self.buffer.move_up(param_or_default(params, 0, 1)),
            'B' => self.buffer.move_down(param_or_default(params, 0, 1)),
            'C' => self.buffer.move_right(param_or_default(params, 0, 1)),
            'D' => self.buffer.move_left(param_or_default(params, 0, 1)),
            'H' | 'f' => {
                let row = param_or_default(params, 0, 1);
                let col = param_or_default(params, 1, 1);
                self.buffer.move_to(row, col);
            }
            'J' => {
                let mode = param_or_default(params, 0, 0);
                if mode == 2 {
                    self.buffer.clear_screen();
                }
            }
            'K' => self.buffer.clear_line(param_or_default(params, 0, 0)),
            'm' => self.buffer.apply_sgr(&collect_params(params)),
            'r' => {
                let top = param_or_default(params, 0, 1);
                let bottom = param_or_default(params, 1, usize::MAX);
                if bottom == usize::MAX {
                    self.buffer.reset_scroll_region();
                } else {
                    self.buffer.set_scroll_region(top, bottom);
                }
            }
            'h' | 'l' if intermediates == [b'?'] => {
                let mode = param_or_default(params, 0, 0);
                if mode == 1049 {
                    if action == 'h' {
                        self.buffer.enter_alternate_screen();
                    } else {
                        self.buffer.exit_alternate_screen();
                    }
                }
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
    use crate::screen_buffer::{Color, TextAttributes};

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

    #[test]
    fn switches_alternate_screen() {
        let mut engine = VtEngine::new(10, 3);
        engine.feed_bytes(b"main\x1b[?1049hALT\x1b[?1049l");

        let render = engine.debug_render();
        assert!(render.contains("main"));
        assert!(!render.contains("ALT"));
        assert!(!engine.is_using_alternate_screen());
    }

    #[test]
    fn applies_text_attributes() {
        let mut engine = VtEngine::new(10, 2);
        engine.feed_bytes(b"\x1b[1;31mX");

        let attrs = engine.current_attributes();
        assert_eq!(
            attrs,
            TextAttributes {
                bold: true,
                underline: false,
                inverse: false,
                fg: Color::Indexed(1),
                bg: Color::Default,
            }
        );
    }

    #[test]
    fn honors_scroll_region() {
        let mut engine = VtEngine::new(6, 4);
        engine.feed_bytes(b"top\r\nmid\r\nlow\r\n");
        engine.feed_bytes(b"\x1b[2;3r\x1b[3;1H");
        engine.feed_bytes(b"AAAAAA\r\nBBBBBB\r\n");

        let render = engine.debug_render();
        let lines: Vec<&str> = render.lines().collect();
        assert_eq!(lines[0], "top");
    }
}
