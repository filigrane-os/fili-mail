pub mod account;
// Detached assistant workers currently rely on Linux pidfds and private storage.
#[cfg(all(feature = "agent", unix))]
pub mod agent;
pub mod attachment;
pub mod auth;
pub mod backend;
pub mod cache;
pub mod calendar;
pub mod cli;
pub mod compose;
pub mod contacts;
pub mod credentials;
pub mod daemon;
// Rules that sort the inbox (the state lock and private files are Unix, like the daemon)
#[cfg(unix)]
pub mod filters;
pub mod folder_unread;
// The log, the Debug panel's source and the incidents (libc: Unix only, like the daemon)
#[cfg(unix)]
pub mod logs;
pub mod mail;
pub mod message;
pub mod message_link;
pub mod outbox;
pub mod platform;
pub mod print_page;
pub mod process;
pub mod process_name;
pub mod providers;
pub mod public_http;
pub mod sync;
pub mod tls;
pub mod window;
pub mod window_parts;
