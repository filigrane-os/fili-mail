//! `fili-mail daemon`: watch every account, announce new mail, keep the unread counter.
//!
//! One process for all accounts: the backend's per-account check loops (IMAP IDLE where the
//! server offers it, polling otherwise) feed `mail.updated` events; each change is turned into
//! desktop notifications and into `unread.json`, which the fili-bar module reads.
mod detect;
mod filtering;
mod notify;
mod state;
mod usage;
pub use state::{KEPT_MAX_AGE_MS, kept_unread};

use crate::backend::Session;
use detect::{Detector, Message};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, VecDeque},
    time::Duration,
};

const WATCH_INTERVAL_SEC: u64 = 120;
const REGISTRY_POLL: Duration = Duration::from_secs(30);
const LIST_LIMIT: u64 = 25;
/// Messages kept for the bar's tooltip.
const RECENT: usize = 8;

/// One daemon per session: a second one (niri restarted, a manual run) exits quietly.
/// The lock lives as long as the returned file is open.
fn single_instance() -> Option<std::fs::File> {
    use std::os::fd::AsRawFd;
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from)?;
    let file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(runtime.join("fili-mail-daemon.lock"))
        .ok()?;
    // SAFETY: flock on a descriptor this function owns.
    let locked = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0;
    locked.then_some(file)
}

pub fn run() -> i32 {
    let Some(_lock) = single_instance() else {
        eprintln!("fili-mail: the daemon is already running");
        return 0;
    };
    // Its own log file (the window has another); after the lock, so that a second daemon leaves the first one's log alone.
    // No account address ever goes in it: the log is read in the Debug panel and may leave in an incident.
    crate::logs::init(
        "fili-mail-daemon",
        "filigrane-os/fili-mail",
        env!("CARGO_PKG_VERSION"),
        crate::window_parts::incidents_on(),
    );
    let Ok(runtime) = crate::backend::runtime() else {
        log::error!("cannot start the runtime");
        return 1;
    };
    runtime.block_on(serve());
    0
}

fn debug() -> bool {
    std::env::var_os("FILI_MAIL_DEBUG").is_some()
}

fn provider_of(account: &str) -> &str {
    account
        .split_once(':')
        .map_or("gmail", |(provider, _)| provider)
}

async fn accounts() -> Option<Vec<(String, String)>> {
    let listed = tokio::task::spawn_blocking(crate::account::list)
        .await
        .ok()?
        .ok()?;
    Some(
        listed["accounts"]
            .as_array()?
            .iter()
            .filter(|a| a["pending"] != true && a["provider"] != "hey")
            .filter_map(|a| {
                let id = a["id"].as_str().filter(|id| !id.is_empty())?;
                Some((id.to_owned(), a["email"].as_str().unwrap_or(id).to_owned()))
            })
            .collect(),
    )
}

async fn sync_watches(
    session: &Session,
    watched: &mut HashMap<String, String>,
    detector: &mut Detector,
) {
    let Some(wanted) = accounts().await else {
        return;
    };
    for (id, email) in &wanted {
        if watched.contains_key(id) {
            continue;
        }
        let Some(query) = crate::providers::domain::mailbox_query(provider_of(id), "unread") else {
            continue;
        };
        let params = json!({"accountId":id,"query":query,"intervalSec":WATCH_INTERVAL_SEC,"pageSize":LIST_LIMIT});
        match session.dispatch("mail.watch", &params).await {
            Ok(_) => {
                watched.insert(id.clone(), email.clone());
            }
            Err(error) => {
                log::warn!("cannot watch a {} account", provider_of(&id));
                log::debug!("cannot watch {id}: {error}");
            }
        }
    }
    let gone: Vec<String> = watched
        .keys()
        .filter(|id| !wanted.iter().any(|(w, _)| w == *id))
        .cloned()
        .collect();
    for id in gone {
        let _ = session
            .dispatch("mail.unwatch", &json!({"accountId":id}))
            .await;
        watched.remove(&id);
        detector.forget(&id);
    }
}

/// The exact unread total of the inbox. A watch snapshot only carries the list "estimate", which
/// Gmail documents as approximate (it is often far off); the label counters are exact.
async fn exact_unread(session: &Session, account: &str) -> Option<u64> {
    if provider_of(account) != "gmail" {
        return None;
    }
    let label = session
        .dispatch(
            "gmail.labelCounts",
            &json!({"accountId":account,"id":"INBOX"}),
        )
        .await
        .ok()?;
    label["unread"].as_u64()
}

async fn unread_messages(session: &Session, account: &str) -> Result<Vec<Message>, &'static str> {
    let params = json!({"account":account,"mailbox":"inbox","limit":LIST_LIMIT});
    let page = session.dispatch("mail.list", &params).await?;
    Ok(page["messages"]
        .as_array()
        .map(|messages| messages.iter().filter_map(Message::unread).collect())
        .unwrap_or_default())
}

async fn serve() {
    let session = Session::default();
    // Subscribe before the first watch: its immediate check can finish before it returns.
    let mut events = session.mail_events();
    let new_mail = filtering::start();
    usage::start();
    let mut watched: HashMap<String, String> = HashMap::new();
    let mut counts: HashMap<String, Value> = HashMap::new();
    let mut detector = Detector::default();
    let mut recent: VecDeque<(String, String)> = VecDeque::new();
    let mut tick = tokio::time::interval(REGISTRY_POLL);
    let mut stop = match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
        Ok(signal) => signal,
        Err(_) => return,
    };
    loop {
        tokio::select! {
            _ = tick.tick() => {
                sync_watches(&session, &mut watched, &mut detector).await;
                counts.retain(|id, _| watched.contains_key(id));
                state::write(&watched, &counts, recent.make_contiguous());
            }
            _ = stop.recv() => break,
            _ = tokio::signal::ctrl_c() => break,
            event = events.recv() => {
                let Ok(event) = event else { continue };
                if !session.mail_is_current(&event) {
                    continue;
                }
                let snapshot = &event.value["params"];
                let Some(account) = snapshot["accountId"].as_str().map(str::to_owned) else { continue };
                let unread = match exact_unread(&session, &account).await {
                    Some(n) => n,
                    None => snapshot["estimate"].as_u64().unwrap_or(0),
                };
                counts.insert(account.clone(), json!({
                    "unread": unread,
                    "error": snapshot["error"].as_str().unwrap_or(""),
                    // When it was counted: the window shows a recent count instead of asking the server again
                    "checkedAt": snapshot["checkedAt"],
                }));
                state::write(&watched, &counts, recent.make_contiguous());
                let changed = detector.changed(&account, snapshot);
                if debug() {
                    log::info!("update {} unread={} changed={changed}", provider_of(&account), snapshot["estimate"]);
                }
                if !changed {
                    continue;
                }
                new_mail.notify_one();
                match unread_messages(&session, &account).await {
                    Ok(unread) => {
                        let email = watched.get(&account).cloned().unwrap_or_default();
                        let listed = unread.len();
                        let fresh = detector.observe(&account, unread);
                        if debug() {
                            log::info!("listed {listed} unread, {} new", fresh.len());
                        }
                        notify::announce(&email, &fresh).await;
                        for message in &fresh {
                            recent.push_back((message.from.clone(), message.subject.clone()));
                            if recent.len() > RECENT {
                                recent.pop_front();
                            }
                        }
                        state::write(&watched, &counts, recent.make_contiguous());
                    }
                    Err(error) => {
                        log::warn!("cannot list the unread of a {} account", provider_of(&account));
                        log::debug!("cannot list {account}: {error}");
                        detector.retry(&account);
                    }
                }
            }
        }
    }
    session.shutdown_mail().await;
}
