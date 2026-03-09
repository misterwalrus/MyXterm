use std::env;
use std::process;

use terminal_core::vt_parser::VtEngine;
use terminal_core::TerminalCore;
use terminal_transport::TransportManager;

fn main() {
    if let Err(err) = run() {
        eprintln!("[ERROR] {err}");
        process::exit(1);
    }
}

fn run() -> terminal_core::Result<()> {
    let core = TerminalCore::initialize()?;
    let transport = TransportManager::new(core);
    transport.health_check()?;

    if env::args().any(|arg| arg == "--demo") {
        run_vt_demo();
        return Ok(());
    }

    println!("terminal stack initialized");
    Ok(())
}

fn run_vt_demo() {
    let mut engine = VtEngine::new(50, 12);

    let sample = [
        "\x1b[2J",
        "Milestone 3: Screen Buffer Engine\r\n",
        "normal line\r\n",
        "\x1b[32mgreen text\x1b[0m (style tracked in cells)\r\n",
        "\x1b[?1049hALT-SCREEN\r\n\x1b[?1049l",
        "\x1b[6;5Hcursor moved here",
    ]
    .join("");

    engine.feed_bytes(sample.as_bytes());
    let (row, col) = engine.cursor_position();

    println!("--- parsed screen ---");
    print!("{}", engine.debug_render());
    println!("cursor: row={}, col={}", row + 1, col + 1);
}
