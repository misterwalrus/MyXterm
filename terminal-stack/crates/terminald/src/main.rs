use std::process;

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

    println!("terminal stack initialized");
    Ok(())
}
