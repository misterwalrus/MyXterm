use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int};
use std::ptr;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use terminal_core::logging;
use terminal_core::runtime::TerminalEvent;
use terminal_transport::engine::HeadlessTerminalEngine;
use terminal_transport::SshConfig;
use tokio::runtime::Runtime;
use tokio::time::timeout;

pub const TERMINAL_STATUS_OK: c_int = 0;
pub const TERMINAL_STATUS_NO_EVENT: c_int = 1;
pub const TERMINAL_STATUS_ERROR: c_int = -1;

pub const TERMINAL_EVENT_NONE: u32 = 0;
pub const TERMINAL_EVENT_REDRAW: u32 = 1;
pub const TERMINAL_EVENT_EOF: u32 = 2;

#[repr(C)]
pub struct TerminalCreateConfigV1 {
    pub cols: u32,
    pub rows: u32,
    pub flags: u32,
    pub reserved: [u32; 4],
}

#[repr(C)]
pub struct TerminalSshConfigV1 {
    pub target: *const c_char,
    pub port: u16,
    pub password_auth: u8,
    pub batch_mode: u8,
    pub _padding: [u8; 2],
    pub identity_file: *const c_char,
    pub reserved: [u32; 4],
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct TerminalEventV1 {
    pub kind: u32,
    pub sequence: u64,
    pub cursor_row: u32,
    pub cursor_col: u32,
    pub changed_row_count: u32,
    pub reserved: [u32; 4],
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct TerminalCursorV1 {
    pub row: u32,
    pub col: u32,
    pub reserved: [u32; 2],
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct TerminalDimensionsV1 {
    pub cols: u32,
    pub rows: u32,
    pub reserved: [u32; 2],
}

pub struct TerminalHandle {
    rt: Runtime,
    engine: HeadlessTerminalEngine,
}

static LAST_ERROR: OnceLock<Mutex<Option<String>>> = OnceLock::new();

fn last_error_store() -> &'static Mutex<Option<String>> {
    LAST_ERROR.get_or_init(|| Mutex::new(None))
}

fn set_last_error(message: impl Into<String>) {
    if let Ok(mut slot) = last_error_store().lock() {
        *slot = Some(message.into());
    }
}

fn clear_last_error() {
    if let Ok(mut slot) = last_error_store().lock() {
        *slot = None;
    }
}

fn take_last_error() -> Option<String> {
    last_error_store().lock().ok().and_then(|mut slot| slot.take())
}

fn cstr_to_string(ptr: *const c_char, field_name: &str) -> Result<String, String> {
    if ptr.is_null() {
        return Err(format!("{field_name} is null"));
    }

    let s = unsafe {
        // SAFETY: caller provides a valid, null-terminated C string pointer.
        CStr::from_ptr(ptr)
    }
    .to_str()
    .map_err(|_| format!("{field_name} is not valid UTF-8"))?
    .to_string();

    Ok(s)
}

fn maybe_cstr_to_string(ptr: *const c_char) -> Result<Option<String>, String> {
    if ptr.is_null() {
        return Ok(None);
    }

    let s = unsafe {
        // SAFETY: caller provides either null or valid C string pointer.
        CStr::from_ptr(ptr)
    }
    .to_str()
    .map_err(|_| "identity_file is not valid UTF-8".to_string())?
    .trim()
    .to_string();

    if s.is_empty() {
        Ok(None)
    } else {
        Ok(Some(s))
    }
}

fn handle_mut<'a>(handle: *mut TerminalHandle) -> Result<&'a mut TerminalHandle, String> {
    if handle.is_null() {
        return Err("terminal handle is null".to_string());
    }

    let h = unsafe {
        // SAFETY: pointer checked for null and must point to TerminalHandle allocated by terminal_create.
        &mut *handle
    };
    Ok(h)
}

fn bool_from_u8(value: u8) -> bool {
    value != 0
}

fn build_ssh_config_from_v1(cfg: &TerminalSshConfigV1) -> Result<SshConfig, String> {
    let target = cstr_to_string(cfg.target, "target")?;
    let identity_file = maybe_cstr_to_string(cfg.identity_file)?;

    let mut config = SshConfig::new(target, cfg.port).map_err(|err| err.to_string())?;
    config.disable_pubkey_auth = bool_from_u8(cfg.password_auth);
    config.batch_mode = bool_from_u8(cfg.batch_mode);
    config.identity_file = identity_file;
    Ok(config)
}

#[no_mangle]
pub extern "C" fn terminal_stack_init() -> c_int {
    clear_last_error();
    logging::info("terminal-ffi init ok");
    TERMINAL_STATUS_OK
}

#[no_mangle]
pub extern "C" fn terminal_stack_version_major() -> c_int {
    0
}

#[no_mangle]
pub extern "C" fn terminal_abi_version_major() -> c_int {
    1
}

#[no_mangle]
pub extern "C" fn terminal_abi_version_minor() -> c_int {
    0
}

#[no_mangle]
pub extern "C" fn terminal_create_v1(config: *const TerminalCreateConfigV1) -> *mut TerminalHandle {
    clear_last_error();

    if config.is_null() {
        set_last_error("create config is null");
        return ptr::null_mut();
    }

    let config = unsafe {
        // SAFETY: pointer checked for null and expected to point to a valid struct.
        &*config
    };

    let rt = match Runtime::new() {
        Ok(rt) => rt,
        Err(err) => {
            set_last_error(format!("failed to create tokio runtime: {err}"));
            return ptr::null_mut();
        }
    };

    let engine = match HeadlessTerminalEngine::new(config.cols as usize, config.rows as usize) {
        Ok(engine) => engine,
        Err(err) => {
            set_last_error(format!("failed to initialize engine: {err}"));
            return ptr::null_mut();
        }
    };

    let handle = Box::new(TerminalHandle { rt, engine });
    Box::into_raw(handle)
}

#[no_mangle]
pub extern "C" fn terminal_create(cols: usize, rows: usize) -> *mut TerminalHandle {
    let cfg = TerminalCreateConfigV1 {
        cols: cols as u32,
        rows: rows as u32,
        flags: 0,
        reserved: [0; 4],
    };
    terminal_create_v1(&cfg)
}

#[no_mangle]
pub extern "C" fn terminal_destroy(handle: *mut TerminalHandle) {
    if handle.is_null() {
        return;
    }

    unsafe {
        // SAFETY: handle must originate from Box::into_raw in terminal_create[_v1] and be destroyed once.
        drop(Box::from_raw(handle));
    }
}

#[no_mangle]
pub extern "C" fn terminal_open_ssh_v1(
    handle: *mut TerminalHandle,
    config: *const TerminalSshConfigV1,
) -> c_int {
    clear_last_error();

    let handle = match handle_mut(handle) {
        Ok(handle) => handle,
        Err(err) => {
            set_last_error(err);
            return TERMINAL_STATUS_ERROR;
        }
    };

    if config.is_null() {
        set_last_error("ssh config is null");
        return TERMINAL_STATUS_ERROR;
    }

    let config = unsafe {
        // SAFETY: pointer checked for null and expected to point to a valid struct.
        &*config
    };

    let config = match build_ssh_config_from_v1(config) {
        Ok(config) => config,
        Err(err) => {
            set_last_error(err);
            return TERMINAL_STATUS_ERROR;
        }
    };

    match handle.rt.block_on(handle.engine.open_ssh(&config)) {
        Ok(()) => TERMINAL_STATUS_OK,
        Err(err) => {
            set_last_error(err.to_string());
            TERMINAL_STATUS_ERROR
        }
    }
}

#[no_mangle]
pub extern "C" fn terminal_open_ssh(
    handle: *mut TerminalHandle,
    target: *const c_char,
    port: u16,
    password_auth: bool,
    identity_file: *const c_char,
) -> c_int {
    let cfg = TerminalSshConfigV1 {
        target,
        port,
        password_auth: if password_auth { 1 } else { 0 },
        batch_mode: 0,
        _padding: [0; 2],
        identity_file,
        reserved: [0; 4],
    };
    terminal_open_ssh_v1(handle, &cfg)
}

#[no_mangle]
pub extern "C" fn terminal_send_input(
    handle: *mut TerminalHandle,
    input_ptr: *const u8,
    input_len: usize,
) -> c_int {
    clear_last_error();

    let handle = match handle_mut(handle) {
        Ok(handle) => handle,
        Err(err) => {
            set_last_error(err);
            return TERMINAL_STATUS_ERROR;
        }
    };

    if input_ptr.is_null() && input_len > 0 {
        set_last_error("input_ptr is null while input_len > 0");
        return TERMINAL_STATUS_ERROR;
    }

    let bytes = if input_len == 0 {
        &[]
    } else {
        unsafe {
            // SAFETY: pointer and length validated by caller; null rejected for non-zero length.
            std::slice::from_raw_parts(input_ptr, input_len)
        }
    };

    match handle.rt.block_on(handle.engine.send_input(bytes)) {
        Ok(()) => TERMINAL_STATUS_OK,
        Err(err) => {
            set_last_error(err.to_string());
            TERMINAL_STATUS_ERROR
        }
    }
}

#[no_mangle]
pub extern "C" fn terminal_poll_event_v1(
    handle: *mut TerminalHandle,
    timeout_ms: u32,
    max_bytes: usize,
    out_event: *mut TerminalEventV1,
) -> c_int {
    clear_last_error();

    let handle = match handle_mut(handle) {
        Ok(handle) => handle,
        Err(err) => {
            set_last_error(err);
            return TERMINAL_STATUS_ERROR;
        }
    };

    if out_event.is_null() {
        set_last_error("out_event is null");
        return TERMINAL_STATUS_ERROR;
    }

    let out_event_ref = unsafe {
        // SAFETY: pointer checked for null and expected to point to writable struct memory.
        &mut *out_event
    };
    *out_event_ref = TerminalEventV1::default();

    let timeout_ms = if timeout_ms == 0 {
        0
    } else {
        u64::from(timeout_ms)
    };

    let result = handle.rt.block_on(async {
        timeout(
            Duration::from_millis(timeout_ms),
            handle.engine.poll_output(max_bytes.max(1)),
        )
        .await
    });

    match result {
        Ok(Ok(Some(event))) => {
            match event {
                TerminalEvent::Redraw {
                    sequence,
                    cursor_row,
                    cursor_col,
                    changed_rows,
                } => {
                    out_event_ref.kind = TERMINAL_EVENT_REDRAW;
                    out_event_ref.sequence = sequence;
                    out_event_ref.cursor_row = cursor_row as u32;
                    out_event_ref.cursor_col = cursor_col as u32;
                    out_event_ref.changed_row_count = changed_rows.len() as u32;
                }
            }
            TERMINAL_STATUS_OK
        }
        Ok(Ok(None)) => {
            out_event_ref.kind = TERMINAL_EVENT_EOF;
            TERMINAL_STATUS_OK
        }
        Ok(Err(err)) => {
            set_last_error(err.to_string());
            TERMINAL_STATUS_ERROR
        }
        Err(_) => {
            out_event_ref.kind = TERMINAL_EVENT_NONE;
            TERMINAL_STATUS_NO_EVENT
        }
    }
}

#[no_mangle]
pub extern "C" fn terminal_poll_output(handle: *mut TerminalHandle, max_bytes: usize) -> c_int {
    let mut event = TerminalEventV1::default();
    match terminal_poll_event_v1(handle, u32::MAX, max_bytes, &mut event) {
        TERMINAL_STATUS_OK => {
            if event.kind == TERMINAL_EVENT_EOF {
                0
            } else {
                1
            }
        }
        TERMINAL_STATUS_NO_EVENT => 0,
        _ => -1,
    }
}

#[no_mangle]
pub extern "C" fn terminal_resize_v1(handle: *mut TerminalHandle, cols: u32, rows: u32) -> c_int {
    clear_last_error();

    let handle = match handle_mut(handle) {
        Ok(handle) => handle,
        Err(err) => {
            set_last_error(err);
            return TERMINAL_STATUS_ERROR;
        }
    };

    handle.engine.resize(cols as usize, rows as usize);
    TERMINAL_STATUS_OK
}

#[no_mangle]
pub extern "C" fn terminal_get_cursor_v1(
    handle: *mut TerminalHandle,
    out_cursor: *mut TerminalCursorV1,
) -> c_int {
    clear_last_error();

    let handle = match handle_mut(handle) {
        Ok(handle) => handle,
        Err(err) => {
            set_last_error(err);
            return TERMINAL_STATUS_ERROR;
        }
    };

    if out_cursor.is_null() {
        set_last_error("out_cursor is null");
        return TERMINAL_STATUS_ERROR;
    }

    let (row, col) = handle.engine.cursor_position();
    let out = unsafe {
        // SAFETY: pointer checked for null and expected to point to writable struct memory.
        &mut *out_cursor
    };
    out.row = row as u32;
    out.col = col as u32;
    TERMINAL_STATUS_OK
}

#[no_mangle]
pub extern "C" fn terminal_get_dimensions_v1(
    handle: *mut TerminalHandle,
    out_dims: *mut TerminalDimensionsV1,
) -> c_int {
    clear_last_error();

    let handle = match handle_mut(handle) {
        Ok(handle) => handle,
        Err(err) => {
            set_last_error(err);
            return TERMINAL_STATUS_ERROR;
        }
    };

    if out_dims.is_null() {
        set_last_error("out_dims is null");
        return TERMINAL_STATUS_ERROR;
    }

    let (cols, rows) = handle.engine.dimensions();
    let out = unsafe {
        // SAFETY: pointer checked for null and expected to point to writable struct memory.
        &mut *out_dims
    };
    out.cols = cols as u32;
    out.rows = rows as u32;
    TERMINAL_STATUS_OK
}

#[no_mangle]
pub extern "C" fn terminal_get_screen(handle: *mut TerminalHandle) -> *mut c_char {
    clear_last_error();

    let handle = match handle_mut(handle) {
        Ok(handle) => handle,
        Err(err) => {
            set_last_error(err);
            return ptr::null_mut();
        }
    };

    let screen = handle.engine.get_screen();
    match CString::new(screen) {
        Ok(cstr) => cstr.into_raw(),
        Err(err) => {
            set_last_error(format!("failed to convert screen to C string: {err}"));
            ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "C" fn terminal_get_cursor_row(handle: *mut TerminalHandle) -> c_int {
    let mut cursor = TerminalCursorV1::default();
    if terminal_get_cursor_v1(handle, &mut cursor) == TERMINAL_STATUS_OK {
        cursor.row as c_int
    } else {
        -1
    }
}

#[no_mangle]
pub extern "C" fn terminal_get_cursor_col(handle: *mut TerminalHandle) -> c_int {
    let mut cursor = TerminalCursorV1::default();
    if terminal_get_cursor_v1(handle, &mut cursor) == TERMINAL_STATUS_OK {
        cursor.col as c_int
    } else {
        -1
    }
}

#[no_mangle]
pub extern "C" fn terminal_close(handle: *mut TerminalHandle) -> c_int {
    clear_last_error();

    let handle = match handle_mut(handle) {
        Ok(handle) => handle,
        Err(err) => {
            set_last_error(err);
            return TERMINAL_STATUS_ERROR;
        }
    };

    match handle.rt.block_on(handle.engine.close()) {
        Ok(()) => TERMINAL_STATUS_OK,
        Err(err) => {
            set_last_error(err.to_string());
            TERMINAL_STATUS_ERROR
        }
    }
}

#[no_mangle]
pub extern "C" fn terminal_terminate(handle: *mut TerminalHandle) -> c_int {
    clear_last_error();

    let handle = match handle_mut(handle) {
        Ok(handle) => handle,
        Err(err) => {
            set_last_error(err);
            return TERMINAL_STATUS_ERROR;
        }
    };

    match handle.rt.block_on(handle.engine.terminate()) {
        Ok(()) => TERMINAL_STATUS_OK,
        Err(err) => {
            set_last_error(err.to_string());
            TERMINAL_STATUS_ERROR
        }
    }
}

#[no_mangle]
pub extern "C" fn terminal_take_last_error() -> *mut c_char {
    match take_last_error() {
        Some(message) => match CString::new(message) {
            Ok(cstr) => cstr.into_raw(),
            Err(_) => ptr::null_mut(),
        },
        None => ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "C" fn terminal_string_free(value: *mut c_char) {
    if value.is_null() {
        return;
    }

    unsafe {
        // SAFETY: pointer must have been returned by CString::into_raw in this library.
        drop(CString::from_raw(value));
    }
}
