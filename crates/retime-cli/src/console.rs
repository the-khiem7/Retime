//! Console services: Ctrl+C as a cancel flag and ANSI colour. The only module with `unsafe`.
#![allow(unsafe_code)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use windows_sys::Win32::System::Console::{
    GetConsoleMode, GetStdHandle, SetConsoleCtrlHandler, SetConsoleMode, CTRL_BREAK_EVENT, CTRL_C_EVENT,
    ENABLE_VIRTUAL_TERMINAL_PROCESSING, STD_OUTPUT_HANDLE,
};

static CANCEL: OnceLock<Arc<AtomicBool>> = OnceLock::new();

/// Called by Windows on its own thread for Ctrl+C and Ctrl+Break: sets the cancel flag and
/// swallows the event, so the run ends cleanly after the file in hand (JOB-2).
unsafe extern "system" fn on_ctrl(kind: u32) -> i32 {
    if kind == CTRL_C_EVENT || kind == CTRL_BREAK_EVENT {
        if let Some(flag) = CANCEL.get() {
            flag.store(true, Ordering::Relaxed);
            return 1;
        }
    }
    0
}

/// Routes Ctrl+C and Ctrl+Break to `flag`.
pub fn install_ctrl_c(flag: Arc<AtomicBool>) {
    if CANCEL.set(flag).is_ok() {
        // SAFETY: `on_ctrl` has the signature Windows expects and lives for the whole process.
        unsafe {
            SetConsoleCtrlHandler(Some(on_ctrl), 1);
        }
    }
}

/// Turns on ANSI escape processing for stdout; false when the console does not support it.
pub fn enable_ansi() -> bool {
    // SAFETY: plain Win32 calls on the process's own stdout handle with a valid out pointer.
    unsafe {
        let h = GetStdHandle(STD_OUTPUT_HANDLE);
        let mut mode = 0u32;
        if GetConsoleMode(h, &mut mode) == 0 {
            return false;
        }
        mode & ENABLE_VIRTUAL_TERMINAL_PROCESSING != 0
            || SetConsoleMode(h, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctrl_c_and_ctrl_break_set_the_cancel_flag() {
        let flag = Arc::new(AtomicBool::new(false));
        install_ctrl_c(flag.clone());
        // SAFETY: the handler only reads a static and stores into an atomic.
        unsafe {
            assert_eq!(on_ctrl(99), 0);
            assert!(!flag.load(Ordering::Relaxed));
            assert_eq!(on_ctrl(CTRL_C_EVENT), 1);
        }
        assert!(flag.load(Ordering::Relaxed));
        flag.store(false, Ordering::Relaxed);
        // SAFETY: as above.
        unsafe {
            assert_eq!(on_ctrl(CTRL_BREAK_EVENT), 1);
        }
        assert!(flag.load(Ordering::Relaxed));
    }
}
