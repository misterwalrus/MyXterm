#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KeyModifiers {
    pub shift: bool,
    pub alt: bool,
    pub ctrl: bool,
}

impl KeyModifiers {
    pub const NONE: Self = Self {
        shift: false,
        alt: false,
        ctrl: false,
    };

    pub const SHIFT: Self = Self {
        shift: true,
        alt: false,
        ctrl: false,
    };

    pub const ALT: Self = Self {
        shift: false,
        alt: true,
        ctrl: false,
    };

    pub const CTRL: Self = Self {
        shift: false,
        alt: false,
        ctrl: true,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyCode {
    Char(char),
    Enter,
    Backspace,
    Tab,
    Esc,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    Delete,
    F(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyEvent {
    pub code: KeyCode,
    pub modifiers: KeyModifiers,
}

impl KeyEvent {
    pub fn new(code: KeyCode, modifiers: KeyModifiers) -> Self {
        Self { code, modifiers }
    }
}

pub fn encode_key_event(event: KeyEvent) -> Vec<u8> {
    let mut out = Vec::new();

    if event.modifiers.alt {
        out.push(0x1b);
    }

    let mut base_mods = event.modifiers;
    base_mods.alt = false;

    let mut encoded = encode_without_alt(event.code, base_mods);
    out.append(&mut encoded);
    out
}

fn encode_without_alt(code: KeyCode, modifiers: KeyModifiers) -> Vec<u8> {
    match code {
        KeyCode::Char(ch) => encode_char(ch, modifiers),
        KeyCode::Enter => vec![b'\r'],
        KeyCode::Backspace => vec![0x7f],
        KeyCode::Tab => {
            if modifiers.shift {
                b"\x1b[Z".to_vec()
            } else {
                vec![b'\t']
            }
        }
        KeyCode::Esc => vec![0x1b],
        KeyCode::Up => encode_csi_final('A', modifiers),
        KeyCode::Down => encode_csi_final('B', modifiers),
        KeyCode::Right => encode_csi_final('C', modifiers),
        KeyCode::Left => encode_csi_final('D', modifiers),
        KeyCode::Home => encode_home_end('H', modifiers),
        KeyCode::End => encode_home_end('F', modifiers),
        KeyCode::PageUp => encode_tilde_sequence(5, modifiers),
        KeyCode::PageDown => encode_tilde_sequence(6, modifiers),
        KeyCode::Insert => encode_tilde_sequence(2, modifiers),
        KeyCode::Delete => encode_tilde_sequence(3, modifiers),
        KeyCode::F(n) => encode_function_key(n, modifiers),
    }
}

fn encode_char(ch: char, modifiers: KeyModifiers) -> Vec<u8> {
    if modifiers.ctrl {
        if let Some(ctrl) = ctrl_char(ch) {
            return vec![ctrl];
        }
    }

    let mut s = [0_u8; 4];
    let encoded = ch.encode_utf8(&mut s);
    encoded.as_bytes().to_vec()
}

fn ctrl_char(ch: char) -> Option<u8> {
    match ch {
        '@' | ' ' => Some(0x00),
        'a'..='z' => Some((ch as u8) - b'a' + 1),
        'A'..='Z' => Some((ch as u8) - b'A' + 1),
        '[' => Some(0x1b),
        '\\' => Some(0x1c),
        ']' => Some(0x1d),
        '^' => Some(0x1e),
        '_' => Some(0x1f),
        '?' => Some(0x7f),
        _ => None,
    }
}

fn csi_modifier_value(modifiers: KeyModifiers) -> Option<u8> {
    let mut flags = 0_u8;
    if modifiers.shift {
        flags += 1;
    }
    if modifiers.alt {
        flags += 2;
    }
    if modifiers.ctrl {
        flags += 4;
    }

    if flags == 0 { None } else { Some(flags + 1) }
}

fn encode_csi_final(final_char: char, modifiers: KeyModifiers) -> Vec<u8> {
    if let Some(m) = csi_modifier_value(modifiers) {
        format!("\x1b[1;{m}{final_char}").into_bytes()
    } else {
        format!("\x1b[{final_char}").into_bytes()
    }
}

fn encode_home_end(final_char: char, modifiers: KeyModifiers) -> Vec<u8> {
    if let Some(m) = csi_modifier_value(modifiers) {
        format!("\x1b[1;{m}{final_char}").into_bytes()
    } else {
        format!("\x1b[{final_char}").into_bytes()
    }
}

fn encode_tilde_sequence(code: u8, modifiers: KeyModifiers) -> Vec<u8> {
    if let Some(m) = csi_modifier_value(modifiers) {
        format!("\x1b[{code};{m}~").into_bytes()
    } else {
        format!("\x1b[{code}~").into_bytes()
    }
}

fn encode_function_key(n: u8, modifiers: KeyModifiers) -> Vec<u8> {
    match n {
        1 => encode_ss3_or_modified('P', modifiers),
        2 => encode_ss3_or_modified('Q', modifiers),
        3 => encode_ss3_or_modified('R', modifiers),
        4 => encode_ss3_or_modified('S', modifiers),
        5 => encode_tilde_sequence(15, modifiers),
        6 => encode_tilde_sequence(17, modifiers),
        7 => encode_tilde_sequence(18, modifiers),
        8 => encode_tilde_sequence(19, modifiers),
        9 => encode_tilde_sequence(20, modifiers),
        10 => encode_tilde_sequence(21, modifiers),
        11 => encode_tilde_sequence(23, modifiers),
        12 => encode_tilde_sequence(24, modifiers),
        _ => Vec::new(),
    }
}

fn encode_ss3_or_modified(final_char: char, modifiers: KeyModifiers) -> Vec<u8> {
    if let Some(m) = csi_modifier_value(modifiers) {
        format!("\x1b[1;{m}{final_char}").into_bytes()
    } else {
        format!("\x1bO{final_char}").into_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::{encode_key_event, KeyCode, KeyEvent, KeyModifiers};

    #[test]
    fn encodes_arrow_up() {
        let bytes = encode_key_event(KeyEvent::new(KeyCode::Up, KeyModifiers::NONE));
        assert_eq!(bytes, b"\x1b[A");
    }

    #[test]
    fn encodes_ctrl_c() {
        let bytes = encode_key_event(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CTRL));
        assert_eq!(bytes, vec![0x03]);
    }

    #[test]
    fn encodes_alt_char() {
        let bytes = encode_key_event(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::ALT));
        assert_eq!(bytes, b"\x1bx");
    }

    #[test]
    fn encodes_shift_tab() {
        let bytes = encode_key_event(KeyEvent::new(KeyCode::Tab, KeyModifiers::SHIFT));
        assert_eq!(bytes, b"\x1b[Z");
    }

    #[test]
    fn encodes_ctrl_arrow_with_csi_modifiers() {
        let bytes = encode_key_event(KeyEvent::new(
            KeyCode::Right,
            KeyModifiers {
                shift: false,
                alt: false,
                ctrl: true,
            },
        ));
        assert_eq!(bytes, b"\x1b[1;5C");
    }

    #[test]
    fn encodes_function_keys() {
        let f1 = encode_key_event(KeyEvent::new(KeyCode::F(1), KeyModifiers::NONE));
        let f5 = encode_key_event(KeyEvent::new(KeyCode::F(5), KeyModifiers::NONE));
        assert_eq!(f1, b"\x1bOP");
        assert_eq!(f5, b"\x1b[15~");
    }

    #[test]
    fn unknown_function_key_is_empty() {
        let bytes = encode_key_event(KeyEvent::new(KeyCode::F(30), KeyModifiers::NONE));
        assert!(bytes.is_empty());
    }
}
