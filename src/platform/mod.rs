//! Operating-system boundaries shared by backend features.
pub mod dirs;
pub(crate) mod ipc;
pub(crate) mod private_fs;
#[cfg(test)]
#[allow(unsafe_code)] // tests drive the OS directly (fork, flock, fifos, descriptors, environment)
mod tests;

#[cfg(windows)]
#[allow(unsafe_code)] // the Windows layer: Win32 calls
mod windows_security;
#[cfg(all(test, windows))]
#[allow(unsafe_code)] // tests drive the OS directly (fork, flock, fifos, descriptors, environment)
mod windows_tests;
