//! Peer-authenticated local endpoints, independent of the outbox protocol.
#[cfg(unix)]
#[allow(unsafe_code)] // the Unix layer: libc calls, each with its SAFETY comment
mod unix;
#[cfg(unix)]
pub(crate) use unix::*;
#[cfg(windows)]
#[allow(unsafe_code)] // the Windows layer: Win32 calls
mod windows;

#[cfg(windows)]
pub(crate) use windows::*;
