# terminal-ffi

`terminal-ffi` exposes a C ABI for embedding the headless terminal engine in Python/Qt or other host runtimes.

## Build

From repo root:

```bash
cargo build -p terminal-ffi --release
```

Artifacts:

- Linux: `target/release/libterminal_ffi.so`
- Windows (when built on/for Windows): `target/release/terminal_ffi.dll`

Header:

- `crates/terminal-ffi/include/terminal_ffi.h`
- generated from Rust exports via `cbindgen` (do not edit manually)

## Header Generation (cbindgen)

Install once:

```bash
cargo install cbindgen
```

Generate header:

```bash
./crates/terminal-ffi/scripts/generate_header.sh
```

Inputs:

- `crates/terminal-ffi/cbindgen.toml`
- public `extern "C"` API in `crates/terminal-ffi/src/lib.rs`

## ABI Versioning

Use these to gate host behavior:

- `terminal_abi_version_major()`
- `terminal_abi_version_minor()`

Current ABI contract is `v1` with versioned structs and entrypoints:

- `terminal_create_v1`
- `terminal_open_ssh_v1`
- `terminal_poll_event_v1`
- `terminal_resize_v1`
- `terminal_get_cursor_v1`
- `terminal_get_dimensions_v1`

Compatibility wrappers are still exported (`terminal_create`, `terminal_open_ssh`, `terminal_poll_output`, etc.).

## Memory Ownership

- `terminal_get_screen()` and `terminal_take_last_error()` return heap-allocated strings.
- Caller must free them with `terminal_string_free()`.

`TerminalHandle*` ownership:

- Created by `terminal_create[_v1]()`
- Destroyed by `terminal_destroy()`
- Destroy exactly once

## Threading Contract (v1)

- `TerminalHandle*` is not designed for concurrent use from multiple threads.
- Call into one handle from one thread at a time.
- Multiple independent handles may be used concurrently if each handle is externally synchronized.

## Poll Model

`terminal_poll_event_v1(...)` returns:

- `TERMINAL_STATUS_OK` with:
  - `out_event.kind = TERMINAL_EVENT_REDRAW` (new frame data available)
  - `out_event.kind = TERMINAL_EVENT_EOF` (remote stream ended)
- `TERMINAL_STATUS_NO_EVENT` when timeout elapsed and no data arrived
- `TERMINAL_STATUS_ERROR` for failures; retrieve details with `terminal_take_last_error()`

Use `timeout_ms` to drive event loops without blocking forever.

## Python Smoke Test

See:

- `crates/terminal-ffi/examples/python_ctypes_smoke.py`

Example run:

```bash
python3 crates/terminal-ffi/examples/python_ctypes_smoke.py \
  --lib target/release/libterminal_ffi.so \
  --target andres@localhost \
  --identity-file /home/andres/.ssh/id_ed25519
```
