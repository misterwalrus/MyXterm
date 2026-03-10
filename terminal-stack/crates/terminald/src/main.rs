use std::env;
use std::process;
use std::time::Duration;

use terminal_core::vt_parser::VtEngine;
use terminal_core::{Result, TerminalCore, TerminalError};
use terminal_transport::{SshConfig, TransportManager};
use tokio::time::timeout;

#[tokio::main]
async fn main() {
    if let Err(err) = run().await {
        eprintln!("[ERROR] {err}");
        process::exit(1);
    }
}

async fn run() -> Result<()> {
    let core = TerminalCore::initialize()?;
    let transport = TransportManager::new(core);
    transport.health_check()?;

    let args: Vec<String> = env::args().collect();

    if has_flag(&args, "--demo") {
        run_vt_demo();
        return Ok(());
    }

    if let Some(target) = value_after(&args, "--ssh") {
        let port = value_after(&args, "--port")
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(22);
        run_ssh_demo(&transport, target, port).await?;
        return Ok(());
    }

    println!("terminal stack initialized");
    println!("usage:");
    println!("  terminald --demo");
    println!("  terminald --ssh user@host [--port 22]");
    Ok(())
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|arg| arg == flag)
}

fn value_after<'a>(args: &'a [String], key: &str) -> Option<&'a str> {
    args.windows(2)
        .find(|window| window[0] == key)
        .map(|window| window[1].as_str())
}

async fn run_ssh_demo(transport: &TransportManager, target: &str, port: u16) -> Result<()> {
    let mut config = SshConfig::new(target.to_string(), port)?;
    config.remote_command = Some("printf 'Milestone 4 SSH PTY connected\\r\\n'; uname -a; exit".to_string());
    let mut session = transport.connect_ssh_pty(&config).await?;

    let mut engine = VtEngine::new(120, 30);

    loop {
        let chunk = timeout(Duration::from_secs(8), session.read_stdout_chunk(8192)).await;
        match chunk {
            Ok(Ok(bytes)) => {
                if bytes.is_empty() {
                    break;
                }
                engine.feed_bytes(&bytes);
            }
            Ok(Err(err)) => return Err(err),
            Err(_) => {
                return Err(TerminalError::TransportError(
                    "timed out waiting for SSH PTY output".to_string(),
                ));
            }
        }
    }

    let close_result = session.close().await;
    if let Err(err) = close_result {
        eprintln!("[WARN] session close reported: {err}");
    }

    let (row, col) = engine.cursor_position();
    println!("--- ssh parsed screen ---");
    print!("{}", engine.debug_render());
    println!("cursor: row={}, col={}", row + 1, col + 1);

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
