//! Minimal logging helpers used until we adopt a full logging backend.

pub fn info(message: &str) {
    eprintln!("[INFO] {message}");
}

pub fn warn(message: &str) {
    eprintln!("[WARN] {message}");
}

pub fn error(message: &str) {
    eprintln!("[ERROR] {message}");
}
