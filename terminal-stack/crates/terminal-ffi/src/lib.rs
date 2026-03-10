use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int};
use std::ptr;
use std::sync::{Mutex, OnceLock};

use terminal_core::logging;
use terminal_transport::engine::HeadlessTerminalEngine;
use terminal_transport::SshConfig;
use tokio::runtime::Runtime;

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

#[no_mangle]
pub extern "C" fn terminal_stack_init() -> c_int {
    clear_last_error();
    logging::info("terminal-ffi init ok");
    0
}

#[no_mangle]
pub extern "C" fn terminal_stack_version_major() -> c_int {
    0
}

#[no_mangle]
pub extern "C" fn terminal_create(cols: usize, rows: usize) -> *mut TerminalHandle {
    clear_last_error();

    let rt = match Runtime::new() {
        Ok(rt) => rt,
        Err(err) => {
            set_last_error(format!("failed to create tokio runtime: {err}"));
            return ptr::null_mut();
        }
    };

    let engine = match HeadlessTerminalEngine::new(cols, rows) {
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
pub extern "C" fn terminal_destroy(handle: *mut TerminalHandle) {
    if handle.is_null() {
        return;
    }

    unsafe {
        // SAFETY: handle must originate from Box::into_raw in terminal_create and be destroyed once.
        drop(Box::from_raw(handle));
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
    clear_last_error();

    let handle = match handle_mut(handle) {
        Ok(handle) => handle,
        Err(err) => {
            set_last_error(err);
            return -1;
        }
    };

    let target = match cstr_to_string(target, "target") {
        Ok(target) => target,
        Err(err) => {
            set_last_error(err);
            return -1;
        }
    };

    let identity_file = match maybe_cstr_to_string(identity_file) {
        Ok(identity_file) => identity_file,
        Err(err) => {
            set_last_error(err);
            return -1;
        }
    };

    let mut config = match SshConfig::new(target, port) {
        Ok(config) => config,
        Err(err) => {
            set_last_error(err.to_string());
            return -1;
        }
    };

    config.disable_pubkey_auth = password_auth;
    config.identity_file = identity_file;

    match handle.rt.block_on(handle.engine.open_ssh(&config)) {
        Ok(()) => 0,
        Err(err) => {
            set_last_error(err.to_string());
            -1
        }
    }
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
            return -1;
        }
    };

    if input_ptr.is_null() && input_len > 0 {
        set_last_error("input_ptr is null while input_len > 0".to_string());
        return -1;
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
        Ok(()) => 0,
        Err(err) => {
            set_last_error(err.to_string());
            -1
        }
    }
}

#[no_mangle]
pub extern "C" fn terminal_poll_output(handle: *mut TerminalHandle, max_bytes: usize) -> c_int {
    clear_last_error();

    let handle = match handle_mut(handle) {
        Ok(handle) => handle,
        Err(err) => {
            set_last_error(err);
            return -1;
        }
    };

    match handle.rt.block_on(handle.engine.poll_output(max_bytes.max(1))) {
        Ok(Some(_event)) => 1,
        Ok(None) => 0,
        Err(err) => {
            set_last_error(err.to_string());
            -1
        }
    }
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
    let handle = match handle_mut(handle) {
        Ok(handle) => handle,
        Err(err) => {
            set_last_error(err);
            return -1;
        }
    };

    let (row, _) = handle.engine.cursor_position();
    row as c_int
}

#[no_mangle]
pub extern "C" fn terminal_get_cursor_col(handle: *mut TerminalHandle) -> c_int {
    let handle = match handle_mut(handle) {
        Ok(handle) => handle,
        Err(err) => {
            set_last_error(err);
            return -1;
        }
    };

    let (_, col) = handle.engine.cursor_position();
    col as c_int
}

#[no_mangle]
pub extern "C" fn terminal_close(handle: *mut TerminalHandle) -> c_int {
    clear_last_error();

    let handle = match handle_mut(handle) {
        Ok(handle) => handle,
        Err(err) => {
            set_last_error(err);
            return -1;
        }
    };

    match handle.rt.block_on(handle.engine.close()) {
        Ok(()) => 0,
        Err(err) => {
            set_last_error(err.to_string());
            -1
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
            return -1;
        }
    };

    match handle.rt.block_on(handle.engine.terminate()) {
        Ok(()) => 0,
        Err(err) => {
            set_last_error(err.to_string());
            -1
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
