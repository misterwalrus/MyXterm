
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

## Milestone 9 - terminald Service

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

---

## Milestone 10 - Rust Native GUI Prototype

Goal
Build a minimal GUI client.

Framework options

- egui
- iced
- dioxus

Features
- terminal window
- connection dialog
- keyboard input
- screen rendering

Purpose
Validate the engine in a real graphical UI.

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