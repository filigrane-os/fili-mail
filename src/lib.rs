pub mod account;
// Detached assistant workers currently rely on Linux pidfds and private storage.
#[cfg(all(feature = "agent", unix))]
#[allow(unsafe_code)] // pidfds, setsid and private storage over libc; not part of Filigrane's build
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
pub mod draft_pictures;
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
#[allow(unsafe_code)] // prctl(PR_SET_NAME): the whole module is that call
pub mod process_name;
pub mod providers;
pub mod public_http;
pub mod sync;
// libc calls without a safe std API, behind safe functions
#[cfg(unix)]
#[allow(unsafe_code)]
pub mod sys;
pub mod tls;
pub mod window;
pub mod window_parts;
