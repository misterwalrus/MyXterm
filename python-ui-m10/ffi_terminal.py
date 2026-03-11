from __future__ import annotations

import ctypes
from ctypes import c_char_p, c_int32, c_size_t, c_uint16, c_uint32, c_uint64, c_uint8, c_void_p
from dataclasses import dataclass
from pathlib import Path

TERMINAL_STATUS_OK = 0
TERMINAL_STATUS_NO_EVENT = 1
TERMINAL_STATUS_ERROR = -1

TERMINAL_EVENT_NONE = 0
TERMINAL_EVENT_REDRAW = 1
TERMINAL_EVENT_EOF = 2


class TerminalCreateConfigV1(ctypes.Structure):
    _fields_ = [
        ("cols", c_uint32),
        ("rows", c_uint32),
        ("flags", c_uint32),
        ("reserved", c_uint32 * 4),
    ]


class TerminalSshConfigV1(ctypes.Structure):
    _fields_ = [
        ("target", c_char_p),
        ("port", c_uint16),
        ("password_auth", c_uint8),
        ("batch_mode", c_uint8),
        ("_padding", c_uint8 * 2),
        ("identity_file", c_char_p),
        ("reserved", c_uint32 * 4),
    ]


class TerminalEventV1(ctypes.Structure):
    _fields_ = [
        ("kind", c_uint32),
        ("sequence", c_uint64),
        ("cursor_row", c_uint32),
        ("cursor_col", c_uint32),
        ("changed_row_count", c_uint32),
        ("reserved", c_uint32 * 4),
    ]


@dataclass
class SshProfile:
    name: str
    target: str
    port: int = 22
    password_auth: bool = False
    identity_file: str = ""


class TerminalFfiClient:
    def __init__(self, lib_path: Path, cols: int = 120, rows: int = 30) -> None:
        self.lib = ctypes.CDLL(str(lib_path))
        self._bind_api()
        self.handle = self._create_handle(cols, rows)

    def _bind_api(self) -> None:
        self.lib.terminal_create_v1.argtypes = [ctypes.POINTER(TerminalCreateConfigV1)]
        self.lib.terminal_create_v1.restype = c_void_p

        self.lib.terminal_destroy.argtypes = [c_void_p]
        self.lib.terminal_destroy.restype = None

        self.lib.terminal_open_ssh_v1.argtypes = [c_void_p, ctypes.POINTER(TerminalSshConfigV1)]
        self.lib.terminal_open_ssh_v1.restype = c_int32

        self.lib.terminal_poll_event_v1.argtypes = [c_void_p, c_uint32, c_size_t, ctypes.POINTER(TerminalEventV1)]
        self.lib.terminal_poll_event_v1.restype = c_int32

        self.lib.terminal_get_screen.argtypes = [c_void_p]
        self.lib.terminal_get_screen.restype = c_void_p

        self.lib.terminal_send_input.argtypes = [c_void_p, ctypes.POINTER(c_uint8), c_size_t]
        self.lib.terminal_send_input.restype = c_int32

        self.lib.terminal_close.argtypes = [c_void_p]
        self.lib.terminal_close.restype = c_int32

        self.lib.terminal_take_last_error.argtypes = []
        self.lib.terminal_take_last_error.restype = c_void_p

        self.lib.terminal_string_free.argtypes = [c_void_p]
        self.lib.terminal_string_free.restype = None

        self.lib.terminal_resize_v1.argtypes = [c_void_p, c_uint32, c_uint32]
        self.lib.terminal_resize_v1.restype = c_int32

    def _create_handle(self, cols: int, rows: int) -> c_void_p:
        cfg = TerminalCreateConfigV1(cols=cols, rows=rows, flags=0, reserved=(c_uint32 * 4)(0, 0, 0, 0))
        handle = self.lib.terminal_create_v1(ctypes.byref(cfg))
        if not handle:
            raise RuntimeError(f"terminal_create_v1 failed: {self.take_last_error()}")
        return handle

    def open_ssh(self, profile: SshProfile) -> None:
        identity = profile.identity_file.encode("utf-8") if profile.identity_file else None
        cfg = TerminalSshConfigV1(
            target=profile.target.encode("utf-8"),
            port=profile.port,
            password_auth=1 if profile.password_auth else 0,
            batch_mode=0,
            _padding=(c_uint8 * 2)(0, 0),
            identity_file=identity,
            reserved=(c_uint32 * 4)(0, 0, 0, 0),
        )
        rc = self.lib.terminal_open_ssh_v1(self.handle, ctypes.byref(cfg))
        if rc != TERMINAL_STATUS_OK:
            raise RuntimeError(f"terminal_open_ssh_v1 failed: {self.take_last_error()}")

    def send_input(self, data: bytes) -> None:
        if not data:
            return
        buf = (c_uint8 * len(data)).from_buffer_copy(data)
        rc = self.lib.terminal_send_input(self.handle, buf, len(data))
        if rc != TERMINAL_STATUS_OK:
            raise RuntimeError(f"terminal_send_input failed: {self.take_last_error()}")

    def poll_event(self, timeout_ms: int = 10, max_bytes: int = 8192) -> int:
        event = TerminalEventV1()
        rc = self.lib.terminal_poll_event_v1(self.handle, timeout_ms, max_bytes, ctypes.byref(event))
        if rc == TERMINAL_STATUS_ERROR:
            raise RuntimeError(f"terminal_poll_event_v1 failed: {self.take_last_error()}")
        if rc == TERMINAL_STATUS_NO_EVENT:
            return TERMINAL_EVENT_NONE
        return int(event.kind)

    def get_screen(self) -> str:
        ptr = self.lib.terminal_get_screen(self.handle)
        if not ptr:
            return ""
        try:
            raw = ctypes.cast(ptr, c_char_p).value
            return raw.decode("utf-8", "replace") if raw else ""
        finally:
            self.lib.terminal_string_free(ptr)

    def resize(self, cols: int, rows: int) -> None:
        rc = self.lib.terminal_resize_v1(self.handle, cols, rows)
        if rc != TERMINAL_STATUS_OK:
            raise RuntimeError(f"terminal_resize_v1 failed: {self.take_last_error()}")

    def close(self) -> None:
        if not self.handle:
            return
        rc = self.lib.terminal_close(self.handle)
        if rc not in (TERMINAL_STATUS_OK, TERMINAL_STATUS_ERROR):
            raise RuntimeError(f"terminal_close failed with code {rc}")

    def destroy(self) -> None:
        if self.handle:
            self.lib.terminal_destroy(self.handle)
            self.handle = None

    def take_last_error(self) -> str:
        ptr = self.lib.terminal_take_last_error()
        if not ptr:
            return "<no error>"
        try:
            raw = ctypes.cast(ptr, c_char_p).value
            return raw.decode("utf-8", "replace") if raw else "<empty error>"
        finally:
            self.lib.terminal_string_free(ptr)
