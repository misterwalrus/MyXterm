use std::os::raw::c_int;

use terminal_core::{logging, TerminalCore};

#[no_mangle]
pub extern "C" fn terminal_stack_init() -> c_int {
    match TerminalCore::initialize() {
        Ok(_) => {
            logging::info("terminal-ffi init ok");
            0
        }
        Err(_) => 1,
    }
}

#[no_mangle]
pub extern "C" fn terminal_stack_version_major() -> c_int {
    0
}
