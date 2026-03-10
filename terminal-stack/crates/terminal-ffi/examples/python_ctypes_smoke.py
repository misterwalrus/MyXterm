#!/usr/bin/env python3
"""ctypes smoke test for terminal-ffi v1 ABI."""

from __future__ import annotations

import argparse
import ctypes
import sys
import time
from pathlib import Path


TERMINAL_STATUS_OK = 0
TERMINAL_STATUS_NO_EVENT = 1
TERMINAL_STATUS_ERROR = -1

TERMINAL_EVENT_NONE = 0
TERMINAL_EVENT_REDRAW = 1
TERMINAL_EVENT_EOF = 2


class TerminalCreateConfigV1(ctypes.Structure):
    _fields_ = [
        ("cols", ctypes.c_uint32),
        ("rows", ctypes.c_uint32),
        ("flags", ctypes.c_uint32),
        ("reserved", ctypes.c_uint32 * 4),
    ]


class TerminalSshConfigV1(ctypes.Structure):
    _fields_ = [
        ("target", ctypes.c_char_p),
        ("port", ctypes.c_uint16),
        ("password_auth", ctypes.c_uint8),
        ("batch_mode", ctypes.c_uint8),
        ("_padding", ctypes.c_uint8 * 2),
        ("identity_file", ctypes.c_char_p),
        ("reserved", ctypes.c_uint32 * 4),
    ]


class TerminalEventV1(ctypes.Structure):
    _fields_ = [
        ("kind", ctypes.c_uint32),
        ("sequence", ctypes.c_uint64),
        ("cursor_row", ctypes.c_uint32),
        ("cursor_col", ctypes.c_uint32),
        ("changed_row_count", ctypes.c_uint32),
        ("reserved", ctypes.c_uint32 * 4),
    ]


def load_lib(path: Path) -> ctypes.CDLL:
    lib = ctypes.CDLL(str(path))

    lib.terminal_abi_version_major.restype = ctypes.c_int32
    lib.terminal_abi_version_minor.restype = ctypes.c_int32

    lib.terminal_create_v1.argtypes = [ctypes.POINTER(TerminalCreateConfigV1)]
    lib.terminal_create_v1.restype = ctypes.c_void_p

    lib.terminal_destroy.argtypes = [ctypes.c_void_p]
    lib.terminal_destroy.restype = None

    lib.terminal_open_ssh_v1.argtypes = [ctypes.c_void_p, ctypes.POINTER(TerminalSshConfigV1)]
    lib.terminal_open_ssh_v1.restype = ctypes.c_int32

    lib.terminal_send_input.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_uint8), ctypes.c_size_t]
    lib.terminal_send_input.restype = ctypes.c_int32

    lib.terminal_poll_event_v1.argtypes = [ctypes.c_void_p, ctypes.c_uint32, ctypes.c_size_t, ctypes.POINTER(TerminalEventV1)]
    lib.terminal_poll_event_v1.restype = ctypes.c_int32

    lib.terminal_get_screen.argtypes = [ctypes.c_void_p]
    lib.terminal_get_screen.restype = ctypes.c_void_p

    lib.terminal_close.argtypes = [ctypes.c_void_p]
    lib.terminal_close.restype = ctypes.c_int32

    lib.terminal_terminate.argtypes = [ctypes.c_void_p]
    lib.terminal_terminate.restype = ctypes.c_int32

    lib.terminal_take_last_error.argtypes = []
    lib.terminal_take_last_error.restype = ctypes.c_void_p

    lib.terminal_string_free.argtypes = [ctypes.c_void_p]
    lib.terminal_string_free.restype = None

    return lib


def take_error(lib: ctypes.CDLL) -> str:
    ptr = lib.terminal_take_last_error()
    if not ptr:
        return "<no error>"
    try:
        value = ctypes.cast(ptr, ctypes.c_char_p).value
        return value.decode("utf-8", "replace") if value else "<empty error>"
    finally:
        lib.terminal_string_free(ptr)


def get_screen(lib: ctypes.CDLL, handle: ctypes.c_void_p) -> str:
    ptr = lib.terminal_get_screen(handle)
    if not ptr:
        return ""
    try:
        value = ctypes.cast(ptr, ctypes.c_char_p).value
        return value.decode("utf-8", "replace") if value else ""
    finally:
        lib.terminal_string_free(ptr)


def send_input(lib: ctypes.CDLL, handle: ctypes.c_void_p, data: bytes) -> int:
    if not data:
        return lib.terminal_send_input(handle, None, 0)
    buf = (ctypes.c_uint8 * len(data)).from_buffer_copy(data)
    return lib.terminal_send_input(handle, buf, len(data))


def main() -> int:
    parser = argparse.ArgumentParser(description="terminal-ffi v1 ctypes smoke test")
    parser.add_argument("--lib", required=True, help="Path to libterminal_ffi.so / terminal_ffi.dll")
    parser.add_argument("--target", required=True, help="SSH target, e.g. user@host")
    parser.add_argument("--port", type=int, default=22)
    parser.add_argument("--cols", type=int, default=120)
    parser.add_argument("--rows", type=int, default=30)
    parser.add_argument("--password-auth", action="store_true")
    parser.add_argument("--identity-file", default="")
    parser.add_argument("--timeout-ms", type=int, default=250)
    parser.add_argument("--max-polls", type=int, default=40)
    args = parser.parse_args()

    lib_path = Path(args.lib)
    if not lib_path.exists():
        print(f"error: library not found: {lib_path}", file=sys.stderr)
        return 2

    lib = load_lib(lib_path)

    abi_major = lib.terminal_abi_version_major()
    abi_minor = lib.terminal_abi_version_minor()
    print(f"ABI version: {abi_major}.{abi_minor}")

    create_cfg = TerminalCreateConfigV1(
        cols=args.cols,
        rows=args.rows,
        flags=0,
        reserved=(ctypes.c_uint32 * 4)(0, 0, 0, 0),
    )

    handle = lib.terminal_create_v1(ctypes.byref(create_cfg))
    if not handle:
        print(f"terminal_create_v1 failed: {take_error(lib)}", file=sys.stderr)
        return 3

    try:
        identity = args.identity_file.encode("utf-8") if args.identity_file else None
        ssh_cfg = TerminalSshConfigV1(
            target=args.target.encode("utf-8"),
            port=args.port,
            password_auth=1 if args.password_auth else 0,
            batch_mode=0,
            _padding=(ctypes.c_uint8 * 2)(0, 0),
            identity_file=identity,
            reserved=(ctypes.c_uint32 * 4)(0, 0, 0, 0),
        )

        rc = lib.terminal_open_ssh_v1(handle, ctypes.byref(ssh_cfg))
        print("open rc:", rc)
        if rc != TERMINAL_STATUS_OK:
            print(f"terminal_open_ssh_v1 failed: {take_error(lib)}", file=sys.stderr)
            return 4

        rc = send_input(lib, handle, b"echo ffi-v1-ok\r")
        print("send rc:", rc)
        if rc != TERMINAL_STATUS_OK:
            print(f"terminal_send_input failed: {take_error(lib)}", file=sys.stderr)
            return 5

        seen_redraw = False
        for _ in range(args.max_polls):
            event = TerminalEventV1()
            rc = lib.terminal_poll_event_v1(handle, args.timeout_ms, 8192, ctypes.byref(event))
            if rc == TERMINAL_STATUS_ERROR:
                print(f"terminal_poll_event_v1 failed: {take_error(lib)}", file=sys.stderr)
                return 6
            if rc == TERMINAL_STATUS_NO_EVENT:
                continue

            if event.kind == TERMINAL_EVENT_REDRAW:
                seen_redraw = True
                print(
                    f"event: redraw seq={event.sequence} cursor=({event.cursor_row},{event.cursor_col}) changed_rows={event.changed_row_count}"
                )
            elif event.kind == TERMINAL_EVENT_EOF:
                print("event: eof")
                break

            time.sleep(0.03)

        screen = get_screen(lib, handle)
        print("--- screen preview ---")
        print(screen[:1200])

        if not seen_redraw:
            print("warning: no redraw events observed (connection may be idle)")

        close_rc = lib.terminal_close(handle)
        print("close rc:", close_rc)
        if close_rc != TERMINAL_STATUS_OK:
            print(f"terminal_close warning: {take_error(lib)}")

    finally:
        lib.terminal_destroy(handle)

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
