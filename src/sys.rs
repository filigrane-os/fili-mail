//! The libc calls of the engine and the window that have no safe std API, each behind a safe function. With the
//! platform layers (`platform::`*`::unix`, `process::unix`, `backend::stdio`) and the cxx-qt bridge, this is the only code
//! allowed `unsafe`; every block says why it holds.
use std::ffi::{CString, OsStr};
use std::fs::File;
use std::os::fd::{FromRawFd, OwnedFd};
use std::path::Path;

/// The effective user id of this process.
pub fn euid() -> u32 {
    // SAFETY: plain syscall, no pointer, cannot fail
    unsafe { libc::geteuid() }
}

/// Hour, minute and second of `secs` (Unix time) in the local time zone.
pub fn local_hms(secs: u64) -> (i32, i32, i32) {
    let secs = libc::time_t::try_from(secs).unwrap_or(libc::time_t::MAX);
    // SAFETY: an all-zero `tm` is a valid value (integers and a null zone pointer)
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: both pointers are valid for the call; localtime_r is the reentrant form and writes only `tm`
    unsafe { libc::localtime_r(&raw const secs, &raw mut tm) };
    (tm.tm_hour, tm.tm_min, tm.tm_sec)
}

/// Turns the echo of the terminal on stdin off; returns the attributes to give back to `restore_terminal`, or None
/// when stdin is not a terminal.
pub fn echo_off() -> Option<libc::termios> {
    // SAFETY: an all-zero termios is a valid value, fully written by tcgetattr before it is read
    let mut state: libc::termios = unsafe { std::mem::zeroed() };
    // SAFETY: fd 0 and a valid pointer to a termios
    if unsafe { libc::tcgetattr(0, &raw mut state) } != 0 {
        return None;
    }
    let saved = state;
    state.c_lflag &= !libc::ECHO;
    // SAFETY: fd 0 and a valid pointer to the attributes read above, echo cleared
    unsafe { libc::tcsetattr(0, libc::TCSANOW, &raw const state) };
    Some(saved)
}

/// Gives the terminal on stdin back the attributes `echo_off` returned.
pub fn restore_terminal(saved: &libc::termios) {
    // SAFETY: fd 0 and a valid pointer to attributes read by tcgetattr
    unsafe { libc::tcsetattr(0, libc::TCSANOW, saved) };
}

/// An inotify descriptor watching `dir` for `mask`, as a blocking file to read events from; None when the kernel
/// refuses. The descriptor is owned: it closes on every path out.
pub fn inotify(dir: &Path, mask: u32) -> Option<File> {
    let path = CString::new(dir.as_os_str().as_encoded_bytes()).ok()?;
    // SAFETY: plain syscall, no pointer
    let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
    if fd < 0 {
        return None;
    }
    // SAFETY: inotify_init1 just returned this descriptor, which nothing else owns
    let fd = unsafe { OwnedFd::from_raw_fd(fd) };
    let file = File::from(fd);
    // SAFETY: a valid descriptor (borrowed for the call) and a NUL-terminated path that outlives it
    if unsafe {
        libc::inotify_add_watch(std::os::fd::AsRawFd::as_raw_fd(&file), path.as_ptr(), mask)
    } < 0
    {
        return None;
    }
    Some(file)
}

/// Sets (`Some`) or removes (`None`) an environment variable of this process.
///
/// Changing the environment races with any other thread reading it (getenv in libc): callers do it at start, before
/// any other thread exists, or for a variable only their own thread reads, or in tests that hold the environment lock
/// of their module.
pub fn set_env(key: &str, value: Option<&OsStr>) {
    match value {
        // SAFETY: see above, the caller guarantees no concurrent reader
        Some(v) => unsafe { std::env::set_var(key, v) },
        // SAFETY: see above, the caller guarantees no concurrent reader
        None => unsafe { std::env::remove_var(key) },
    }
}

#[cfg(feature = "gui")]
mod qt {
    use cxx_qt_lib::{QMessageLogContext, QString, QtMsgType};

    // Qt has no Rust API to install a message handler (cxx-qt-lib only formats messages), so the function is declared
    // here by its symbol in libQt6Core: qInstallMessageHandler(QtMessageHandler), whose handler takes (QtMsgType,
    // const QMessageLogContext &, const QString &): C++ references are plain pointers in the C calling convention, and
    // QtMsgType is an int. The symbol is checked at link time: if a Qt version renames it, the build fails instead of
    // silently losing the messages.
    pub type QtHandler = extern "C" fn(QtMsgType, &QMessageLogContext<'_>, &QString);

    unsafe extern "C" {
        #[link_name = "_Z22qInstallMessageHandlerPFv9QtMsgTypeRK18QMessageLogContextRK7QStringE"]
        fn q_install_message_handler(handler: Option<QtHandler>) -> Option<QtHandler>;
    }

    /// Makes `handler` receive every message of Qt.
    pub fn install_message_handler(handler: QtHandler) {
        // SAFETY: the declared signature is Qt's (see above) and `handler` is a plain function that lives forever
        unsafe { q_install_message_handler(Some(handler)) };
    }
}
#[cfg(feature = "gui")]
pub use qt::{QtHandler, install_message_handler};
