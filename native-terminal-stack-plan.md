
# Native Terminal Stack Plan (Rust, Reusable in Python/Qt)

## 1. Purpose

This document defines a milestone-based plan to build a reusable terminal core in Rust that:

- supports interactive terminal applications (nano, htop, vim, less)
- supports SSH PTY sessions
- can be embedded into GUI applications (Rust or Python/Qt)
- can run as a standalone portable Windows application

The project focuses on terminal correctness, modular architecture, and reusability.

---

# 2. Architecture Overview

The project is divided into layers:

UI Layer
- Rust GUI / Qt / Python / CLI

Terminal Rendering Layer
- screen buffer + cursor state

VT Parser Layer
- ANSI / xterm escape sequence processing

Transport Layer
- SSH PTY / local PTY

Integration Layer
- C ABI / daemon protocol

Each layer must remain independent to maximize reuse.

---

# 3. Technology Choices

Recommended Rust crates

Terminal parsing
- vte

Terminal state
- vt100 crate or custom screen buffer

SSH
- openssh or russh

Async runtime
- tokio

Local PTY
- portable-pty

Serialization / IPC
- serde
- tokio sockets

FFI
- cbindgen

Packaging
- cargo
- cargo-bundle or cargo-dist

---

# 4. Milestone Roadmap

Rule: every milestone must produce something runnable.

Current execution strategy (updated)
- Milestone 8 is complete and validated.
- Active delivery path is direct integration:
  Python UI -> C ABI (direct FFI) -> terminal-core
- Milestone 9 (`terminald` service) is on hold for now.
- `terminald` work will be resumed after the first final product is delivered on the direct FFI path.
- Deferred `terminald` implementation will be developed in a separate git branch:
  feature/terminald

---

## Milestone 1 - Project Skeleton

Goal
Create the base Rust workspace structure.

Deliverables
- cargo workspace
- crates:
  - terminal-core
  - terminal-transport
  - terminal-ffi
  - terminald
- logging setup
- error handling foundation
- simple CLI runner

Example structure

terminal-stack/
    Cargo.toml
    crates/
        terminal-core/
        terminal-transport/
        terminal-ffi/
        terminald/

Verification

Run:
cargo run

Expected output:
terminal stack initialized

---

## Milestone 2 - VT Parser Prototype

Goal
Parse ANSI escape sequences correctly.

Use crate:
vte

Tasks
- feed terminal output stream into parser
- track cursor position
- maintain minimal screen buffer

Test input examples
- ls
- top
- vim
- htop

Verification
Print parsed screen state using a debug renderer.

---

## Milestone 3 - Screen Buffer Engine

Goal
Implement the terminal memory model.

Features
- grid buffer
- scroll regions
- alternate screen support
- cursor state
- text attributes

Representation

cell[x,y] = { char, color, attributes }

Verification
Render buffer as plain text output in CLI.

---

## Milestone 4 - SSH PTY Transport

Goal
Add SSH transport capability.

Features
- open SSH session
- allocate remote PTY
- read/write SSH streams

Recommended crates
- russh
or
- openssh

Capability example

ssh user@host

Testing applications
- htop
- vim
- nano

---

## Milestone 5 - Terminal Event Loop

Goal
Create the runtime engine for terminal updates.

Responsibilities
- read SSH stream
- feed parser
- update screen buffer
- emit redraw events

Pipeline

SSH stream -> parser -> screen buffer -> render diff

Verification
Terminal output updates live.

---

## Milestone 6 - Input Encoder

Goal
Convert keyboard input to terminal escape sequences.

Examples

UP arrow -> ESC[A
CTRL+C -> 0x03
ALT modifier -> ESC prefix

Needed for applications like

vim
tmux
htop

Verification
Interactive navigation works.

---

## Milestone 7 - Headless Terminal Engine

Goal
Combine parser, buffer, and transport into a reusable core.

API example

terminal.open_ssh()
terminal.send_input()
terminal.get_screen()

This becomes the reusable terminal engine.

---

## Milestone 8 - C ABI for Python / Qt

Goal
Expose terminal-core as a shared library.

Output artifact

terminal.dll

Tools

cdylib
cbindgen

Example API

terminal_create()
terminal_connect_ssh()
terminal_send_input()
terminal_read_screen()

Verification
Python calls library via ctypes.

---

## Milestone 9 - terminald Service (Deferred)

Goal
Provide process-based integration.

Architecture

Python GUI -> IPC -> terminald -> terminal-core

Benefits
- crash isolation
- language independence
- easier debugging

Transport options
- Unix socket
- TCP localhost
- Windows named pipes

Execution status
- On hold during direct FFI product delivery.
- Resume after first final product milestone.
- Implement in separate branch: feature/terminald

---

## Milestone 10 - Python/Qt UI Integration Prototype

Goal
Build the first full UI scaffold using direct FFI integration.

Integration path
- Python UI -> C ABI (direct FFI) -> terminal-core

Features
- Left region: Remote browser
- Remote browser refreshes only when user presses a refresh icon/button at the top of that region (no automatic refresh loop)
- Right top region: Interactive terminal display
- Before connection, terminal region shows a welcome page with a quick "How to"
- Menu includes profile management for creating and storing server connection profiles
- Right bottom region: File transfer area split into two side-by-side panes

Deliverables
- Python/Qt main window implementing the 3-region layout
- Profile management UI (create, edit, delete, select profile)
- Direct FFI session wiring for terminal connect/disconnect and interactive input/output
- Manual-refresh remote browser region with explicit refresh control
- Two-pane file transfer region scaffold ready for backend wiring

Acceptance criteria
- Layout is stable and usable on target desktop resolution:
  - left: remote browser
  - right-top: terminal
  - right-bottom: split transfer panes
- On app start (no active connection), terminal area shows welcome + quick how-to content
- Terminal area switches from welcome page to live interactive terminal after successful connection
- Remote browser does not auto-refresh; content refresh only occurs when user presses refresh control
- User can create and save at least two server profiles and connect using selected profile
- Disconnect returns terminal region to non-connected state without crashing UI
- Basic interactive terminal validation succeeds through FFI (`ls`, `pwd`, `nano` or `htop` depending on host availability)

Verification
- Run the Python/Qt app and validate each acceptance criterion manually
- Capture a short test checklist in repo notes for:
  - profile CRUD
  - connect/disconnect
  - manual remote browser refresh behavior
  - terminal interaction and resize behavior

Purpose
Validate real application layout and workflows on top of the existing direct FFI backend.

---

## Milestone 11 - Windows Portable Packaging

Goal
Produce a portable distribution directory.

Example

terminal-client/
    terminal.exe
    terminal.dll
    config/

No installer required.

Build command

cargo build --release

Optional tooling

cargo-dist

---

## Milestone 12 - Advanced Terminal Features

Add support for

- scrollback buffer
- window resizing
- color modes
- mouse reporting
- clipboard integration

Required for full compatibility with terminal applications.

---

## Milestone 13 - SSH Features

Add

- SSH key authentication
- ssh-agent integration
- host key verification
- connection profiles

---

## Milestone 14 - SFTP Browser

Goal
Add file transfer capabilities.

Features

- directory browser
- upload and download
- drag and drop

Possible crates

- openssh
- russh-sftp

---

## Milestone 15 - Stability and Hardening

Tasks

- error recovery
- reconnection handling
- logging improvements
- crash resilience
- large scrollback stress testing
- performance optimization

---

# 5. Long-Term Opportunities

Possible extensions

- multiplexed sessions
- tmux integration
- remote command automation
- embedded scripting
- plugin system

---

# Final Note

Building a professional SSH client involves two major components:

1. Reliable SSH transport
2. A correct terminal emulator

The terminal emulator is the most complex part. By isolating it as a reusable engine, the project becomes maintainable and extensible across multiple UI environments.
