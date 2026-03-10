use std::env;
use std::process;
use std::thread;
use std::time::Duration;

use crossterm::event::{self, Event, KeyCode as CtKeyCode, KeyEvent as CtKeyEvent, KeyEventKind, KeyModifiers as CtKeyModifiers};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode};
use terminal_core::input::{encode_key_event, KeyCode, KeyEvent, KeyModifiers};
use terminal_core::runtime::{TerminalEvent, TerminalRuntime};
use terminal_core::vt_parser::VtEngine;
use terminal_core::{Result, TerminalCore, TerminalError};
use terminal_transport::engine::HeadlessTerminalEngine;
use terminal_transport::{SshConfig, TransportManager};
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc;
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
    if has_flag(&args, "--input-demo") {
        run_input_demo();
        return Ok(());
    }
    if let Some(target) = value_after(&args, "--engine-demo") {
        let port = value_after(&args, "--port")
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(22);
        let ssh_opts = SshCliOptions::from_args(&args);
        run_engine_demo(target, port, &ssh_opts).await?;
        return Ok(());
    }

    if let Some(target) = value_after(&args, "--ssh") {
        let port = value_after(&args, "--port")
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(22);
        let ssh_opts = SshCliOptions::from_args(&args);
        run_ssh_demo(&transport, target, port, &ssh_opts).await?;
        return Ok(());
    }
    if let Some(target) = value_after(&args, "--ssh-live") {
        let port = value_after(&args, "--port")
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(22);
        let ssh_opts = SshCliOptions::from_args(&args);
        run_ssh_live_demo(&transport, target, port, &ssh_opts).await?;
        return Ok(());
    }
    if let Some(target) = value_after(&args, "--ssh-encoded") {
        let port = value_after(&args, "--port")
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(22);
        let ssh_opts = SshCliOptions::from_args(&args);
        run_ssh_encoded_demo(&transport, target, port, &ssh_opts).await?;
        return Ok(());
    }
    if let Some(target) = value_after(&args, "--ssh-interactive") {
        let port = value_after(&args, "--port")
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(22);
        let ssh_opts = SshCliOptions::from_args(&args);
        run_ssh_interactive_demo(&transport, target, port, &ssh_opts).await?;
        return Ok(());
    }

    println!("terminal stack initialized");
    println!("usage:");
    println!("  terminald --demo");
    println!("  terminald --input-demo");
    println!("  terminald --engine-demo user@host [--port 22]");
    println!("  terminald --ssh user@host [--port 22]");
    println!("  terminald --ssh-live user@host [--port 22]");
    println!("  terminald --ssh-encoded user@host [--port 22]");
    println!("  terminald --ssh-interactive user@host [--port 22]");
    println!("  optional auth flags for ssh modes:");
    println!("    --password-auth");
    println!("    --identity-file /path/to/private_key");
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

async fn run_ssh_demo(
    transport: &TransportManager,
    target: &str,
    port: u16,
    ssh_opts: &SshCliOptions,
) -> Result<()> {
    let mut config = SshConfig::new(target.to_string(), port)?;
    apply_ssh_cli_options(&mut config, ssh_opts);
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

async fn run_ssh_live_demo(
    transport: &TransportManager,
    target: &str,
    port: u16,
    ssh_opts: &SshCliOptions,
) -> Result<()> {
    let mut config = SshConfig::new(target.to_string(), port)?;
    apply_ssh_cli_options(&mut config, ssh_opts);
    config.remote_command =
        Some("for i in 1 2 3 4 5; do printf 'tick %s\\r\\n' \"$i\"; sleep 1; done; uname -a; exit"
            .to_string());

    let mut session = transport.connect_ssh_pty(&config).await?;
    let (cols, rows) = detect_terminal_size();
    let mut runtime = TerminalRuntime::new(cols, rows);

    loop {
        let chunk = timeout(Duration::from_secs(15), session.read_stdout_chunk(8192)).await;
        match chunk {
            Ok(Ok(bytes)) => {
                if bytes.is_empty() {
                    break;
                }

                if let Some(event) = runtime.ingest_output(&bytes) {
                    render_live_event(&runtime, event, true);
                }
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

    Ok(())
}

async fn run_ssh_encoded_demo(
    transport: &TransportManager,
    target: &str,
    port: u16,
    ssh_opts: &SshCliOptions,
) -> Result<()> {
    if ssh_opts.password_auth {
        return Err(TerminalError::InvalidInput(
            "--ssh-encoded requires non-interactive auth (agent or --identity-file), not --password-auth"
                .to_string(),
        ));
    }

    let mut config = SshConfig::new(target.to_string(), port)?;
    apply_ssh_cli_options(&mut config, ssh_opts);
    config.batch_mode = true;

    let mut session = transport.connect_ssh_pty(&config).await?;
    let (cols, rows) = detect_terminal_size();
    let mut runtime = TerminalRuntime::new(cols, rows);
    let raw_mode_guard = RawModeGuard::enable()?;
    let mut local_stdout = tokio::io::stdout();

    let (key_tx, mut key_rx) = mpsc::unbounded_channel::<LocalInputMessage>();
    spawn_keyboard_thread(key_tx);

    eprintln!("[INFO] encoded input ssh session started (press F10 to quit locally)");
    let mut local_quit = false;

    loop {
        tokio::select! {
            ssh_out = session.read_stdout_chunk(8192) => {
                let bytes = ssh_out?;
                if bytes.is_empty() {
                    break;
                }
                let _ = runtime.ingest_output(&bytes);
                local_stdout.write_all(&bytes).await?;
                local_stdout.flush().await?;
            }
            local_msg = key_rx.recv() => {
                match local_msg {
                    Some(LocalInputMessage::Bytes(bytes)) => session.write_input(&bytes).await?,
                    Some(LocalInputMessage::Quit) => {
                        local_quit = true;
                        break;
                    }
                    None => break,
                }
            }
        }
    }

    drop(raw_mode_guard);
    let close_result = if local_quit {
        session.terminate().await
    } else {
        session.close().await
    };

    if let Err(err) = close_result {
        eprintln!("[WARN] session close reported: {err}");
    }

    Ok(())
}

async fn run_ssh_interactive_demo(
    transport: &TransportManager,
    target: &str,
    port: u16,
    ssh_opts: &SshCliOptions,
) -> Result<()> {
    let mut config = SshConfig::new(target.to_string(), port)?;
    apply_ssh_cli_options(&mut config, ssh_opts);
    transport.run_ssh_tty_passthrough(&config).await
}

fn render_live_event(runtime: &TerminalRuntime, event: TerminalEvent, show_debug_rows: bool) {
    let TerminalEvent::Redraw {
        sequence,
        cursor_row,
        cursor_col,
        changed_rows,
    } = event;

    print!("\x1b[2J\x1b[H");
    println!("--- live redraw #{sequence} ---");
    if show_debug_rows {
        println!("changed rows: {:?}", changed_rows);
    }
    print!("{}", runtime.screen_text());
    println!("cursor: row={}, col={}", cursor_row + 1, cursor_col + 1);
}

fn detect_terminal_size() -> (usize, usize) {
    match crossterm::terminal::size() {
        Ok((cols, rows)) => (usize::from(cols.max(1)), usize::from(rows.max(1))),
        Err(_) => (120, 30),
    }
}

#[derive(Debug, Clone, Default)]
struct SshCliOptions {
    password_auth: bool,
    identity_file: Option<String>,
}

impl SshCliOptions {
    fn from_args(args: &[String]) -> Self {
        Self {
            password_auth: has_flag(args, "--password-auth"),
            identity_file: value_after(args, "--identity-file").map(ToOwned::to_owned),
        }
    }
}

fn apply_ssh_cli_options(config: &mut SshConfig, opts: &SshCliOptions) {
    config.disable_pubkey_auth = opts.password_auth;
    config.identity_file = opts.identity_file.clone();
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

fn run_input_demo() {
    let samples = [
        ("UP", KeyEvent::new(KeyCode::Up, KeyModifiers::NONE)),
        (
            "CTRL+C",
            KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CTRL),
        ),
        (
            "ALT+X",
            KeyEvent::new(KeyCode::Char('x'), KeyModifiers::ALT),
        ),
        (
            "PAGE DOWN",
            KeyEvent::new(KeyCode::PageDown, KeyModifiers::NONE),
        ),
        (
            "CTRL+RIGHT",
            KeyEvent::new(
                KeyCode::Right,
                KeyModifiers {
                    shift: false,
                    alt: false,
                    ctrl: true,
                },
            ),
        ),
    ];

    println!("--- milestone 6 input encoder demo ---");
    for (label, event) in samples {
        let bytes = encode_key_event(event);
        println!("{label:12} -> {}", format_bytes(&bytes));
    }
}

async fn run_engine_demo(target: &str, port: u16, ssh_opts: &SshCliOptions) -> Result<()> {
    let mut config = SshConfig::new(target.to_string(), port)?;
    apply_ssh_cli_options(&mut config, ssh_opts);
    config.remote_command = Some(
        "printf 'Milestone 7 headless engine\\r\\n'; uname -a; exit".to_string(),
    );

    let (cols, rows) = detect_terminal_size();
    let mut engine = HeadlessTerminalEngine::new(cols, rows)?;
    engine.open_ssh(&config).await?;

    loop {
        let next = timeout(Duration::from_secs(8), engine.poll_output(8192)).await;
        match next {
            Ok(Ok(Some(_event))) => {}
            Ok(Ok(None)) => break,
            Ok(Err(err)) => return Err(err),
            Err(_) => {
                return Err(TerminalError::TransportError(
                    "timed out waiting for engine output".to_string(),
                ));
            }
        }
    }

    let (row, col) = engine.cursor_position();
    println!("--- engine screen ---");
    print!("{}", engine.get_screen());
    println!("cursor: row={}, col={}", row + 1, col + 1);

    engine.close().await?;
    Ok(())
}

fn format_bytes(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "<empty>".to_string();
    }
    bytes
        .iter()
        .map(|b| format!("0x{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

enum LocalInputMessage {
    Bytes(Vec<u8>),
    Quit,
}

fn spawn_keyboard_thread(tx: mpsc::UnboundedSender<LocalInputMessage>) {
    thread::spawn(move || {
        loop {
            let event = match event::read() {
                Ok(event) => event,
                Err(_) => break,
            };

            if let Event::Key(key_event) = event {
                if key_event.kind != KeyEventKind::Press {
                    continue;
                }

                if is_local_quit_key(key_event) {
                    let _ = tx.send(LocalInputMessage::Quit);
                    break;
                }

                if let Some(encoded) = encode_crossterm_key(key_event) {
                    if tx.send(LocalInputMessage::Bytes(encoded)).is_err() {
                        break;
                    }
                }
            }
        }
    });
}

fn is_local_quit_key(event: CtKeyEvent) -> bool {
    matches!(event.code, CtKeyCode::F(10))
        || (matches!(event.code, CtKeyCode::Char('q') | CtKeyCode::Char('Q'))
            && event.modifiers.contains(CtKeyModifiers::CONTROL))
}

fn encode_crossterm_key(event: CtKeyEvent) -> Option<Vec<u8>> {
    let code = map_key_code(event.code)?;
    let modifiers = map_key_modifiers(event.modifiers);
    let encoded = encode_key_event(KeyEvent::new(code, modifiers));
    if encoded.is_empty() {
        None
    } else {
        Some(encoded)
    }
}

fn map_key_modifiers(mods: CtKeyModifiers) -> KeyModifiers {
    KeyModifiers {
        shift: mods.contains(CtKeyModifiers::SHIFT),
        alt: mods.contains(CtKeyModifiers::ALT),
        ctrl: mods.contains(CtKeyModifiers::CONTROL),
    }
}

fn map_key_code(code: CtKeyCode) -> Option<KeyCode> {
    match code {
        CtKeyCode::Char(ch) => Some(KeyCode::Char(ch)),
        CtKeyCode::Enter => Some(KeyCode::Enter),
        CtKeyCode::Backspace => Some(KeyCode::Backspace),
        CtKeyCode::Tab => Some(KeyCode::Tab),
        CtKeyCode::Esc => Some(KeyCode::Esc),
        CtKeyCode::Up => Some(KeyCode::Up),
        CtKeyCode::Down => Some(KeyCode::Down),
        CtKeyCode::Left => Some(KeyCode::Left),
        CtKeyCode::Right => Some(KeyCode::Right),
        CtKeyCode::Home => Some(KeyCode::Home),
        CtKeyCode::End => Some(KeyCode::End),
        CtKeyCode::PageUp => Some(KeyCode::PageUp),
        CtKeyCode::PageDown => Some(KeyCode::PageDown),
        CtKeyCode::Insert => Some(KeyCode::Insert),
        CtKeyCode::Delete => Some(KeyCode::Delete),
        CtKeyCode::F(n) => Some(KeyCode::F(n)),
        _ => None,
    }
}

struct RawModeGuard;

impl RawModeGuard {
    fn enable() -> Result<Self> {
        enable_raw_mode()
            .map_err(|err| TerminalError::Io(format!("failed to enable raw mode: {err}")))?;
        Ok(Self)
    }
}

impl Drop for RawModeGuard {
    fn drop(&mut self) {
        if let Err(err) = disable_raw_mode() {
            eprintln!("[WARN] failed to disable raw mode: {err}");
        }
    }
}
