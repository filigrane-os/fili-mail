//! The filter passes of the daemon, in their own task so that a long one never delays notifications.
use crate::{backend::Session, filters};
use std::{sync::Arc, time::Duration};
use tokio::{sync::Notify, time::Instant};

/// New mail and messages just read: the newest page is enough
const SHALLOW_EVERY: Duration = Duration::from_secs(600);
const SHALLOW: usize = 100;
/// Delays running out on older messages
const DEEP_EVERY: Duration = Duration::from_secs(3600);
/// How soon an edited filter file is taken into account
const LOOK_EVERY: Duration = Duration::from_secs(30);

fn modified() -> Option<std::time::SystemTime> {
    std::fs::metadata(filters::model::path())
        .and_then(|m| m.modified())
        .ok()
}

/// Returns what to notify when new mail arrived.
pub(super) fn start() -> Arc<Notify> {
    let new_mail = Arc::new(Notify::new());
    let wake = new_mail.clone();
    tokio::spawn(async move {
        let session = Session::default();
        let mut seen = None;
        let (mut shallow, mut deep) = (Instant::now(), Instant::now());
        loop {
            let arrived = tokio::select! {
                () = wake.notified() => true,
                () = tokio::time::sleep(LOOK_EVERY) => false,
            };
            let now = Instant::now();
            let edited = modified() != seen;
            let depth = if edited {
                filters::DEPTH_EDITED
            } else if now >= deep {
                filters::DEPTH
            } else if arrived || now >= shallow {
                SHALLOW
            } else {
                continue;
            };
            seen = modified();
            shallow = now + SHALLOW_EVERY;
            if depth >= filters::DEPTH {
                deep = now + DEEP_EVERY;
            }
            // Error codes only: no address, sender or subject in the log
            match filters::run::pass(&session, None, depth, true).await {
                Ok(report) => {
                    if !report.applied.is_empty() {
                        log::info!("filters: {} messages sorted", report.applied.len());
                    }
                    for error in &report.errors {
                        log::warn!("filters: {}", error["error"].as_str().unwrap_or("failed"));
                    }
                }
                // Someone else is running them: look again shortly
                Err("filter_busy") => deep = now,
                Err(error) => log::warn!("filters: {error}"),
            }
        }
    });
    new_mail
}
