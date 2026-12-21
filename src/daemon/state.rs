//! `unread.json`: the counter the fili-bar module reads, replaced atomically on every change.
use serde_json::{Value, json};
use std::fmt::Write as _;
use std::{collections::HashMap, fs, path::PathBuf};

fn path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))?;
    Some(base.join("filigrane/mail/unread.json"))
}

pub fn render(
    watched: &HashMap<String, String>,
    counts: &HashMap<String, Value>,
    now: u64,
) -> Value {
    let mut accounts: Vec<Value> = watched
        .iter()
        .map(|(id, email)| {
            let count = counts
                .get(id)
                .cloned()
                .unwrap_or_else(|| json!({"unread":0,"error":""}));
            json!({"id":id,"email":email,"unread":count["unread"],"error":count["error"],"checkedAt":count["checkedAt"]})
        })
        .collect();
    accounts.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    let total: u64 = accounts.iter().filter_map(|a| a["unread"].as_u64()).sum();
    json!({"total":total,"updatedAt":now,"accounts":accounts})
}

/// How old a count of the daemon may be for the window to show it instead of asking the server: the daemon checks every
/// two minutes (IMAP also when the server pushes a change), so an older one means it stopped.
pub const KEPT_MAX_AGE_MS: u64 = 180_000;

/// The inbox unread count the daemon last checked for `account`, when the window may use it instead of asking the server
/// itself: checked without error less than `max_age_ms` ago, and after `newer_than_ms` (the window's own last count, made
/// after a change of its own: the daemon's figure is older until its next check). Gmail (its exact INBOX counter) and
/// IMAP (STATUS INBOX UNSEEN) only: the daemon counts there exactly as the window does.
pub fn kept_unread(account: &str, newer_than_ms: u64, max_age_ms: u64) -> Option<u64> {
    let body = fs::read(path()?).ok()?;
    let state: Value = serde_json::from_slice(&body).ok()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
    kept_unread_in(&state, account, now, newer_than_ms, max_age_ms)
}

fn kept_unread_in(
    state: &Value,
    account: &str,
    now_ms: u64,
    newer_than_ms: u64,
    max_age_ms: u64,
) -> Option<u64> {
    let same_count =
        !account.contains(':') || account.starts_with("imap:") || account.starts_with("outlook:");
    if !same_count {
        return None;
    }
    let entry = state["accounts"]
        .as_array()?
        .iter()
        .find(|a| a["id"] == account)?;
    if !entry["error"].as_str().is_some_and(str::is_empty) {
        return None;
    }
    let checked = entry["checkedAt"].as_u64()?;
    (checked > newer_than_ms
        && checked <= now_ms.saturating_add(5_000)
        && now_ms.saturating_sub(checked) < max_age_ms)
        .then(|| entry["unread"].as_u64())
        .flatten()
}

/// `~/.local/state/alerts/mail` (one `sender<TAB>subject` line per recent message) and
/// `mail.count` (the real unread total, which wins): the files the bar's alert module reads.
fn alerts(total: u64, recent: &[(String, String)]) {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return;
    };
    alerts_in(&home.join(".local/state/alerts"), total, recent);
}

fn alerts_in(dir: &std::path::Path, total: u64, recent: &[(String, String)]) {
    if fs::create_dir_all(dir).is_err() {
        return;
    }
    let clean = |text: &str| text.replace(['\t', '\n', '\r'], " ");
    let lines = recent
        .iter()
        .fold(String::new(), |mut out, (from, subject)| {
            let _ = writeln!(out, "{}\t{}", clean(from), clean(subject));
            out
        });
    for (name, body) in [("mail", lines), ("mail.count", format!("{total}\n"))] {
        let target = dir.join(name);
        let temporary = dir.join(format!(".{name}.tmp"));
        if fs::write(&temporary, body).is_ok() {
            let _ = fs::rename(&temporary, &target);
        }
    }
}

pub fn write(
    watched: &HashMap<String, String>,
    counts: &HashMap<String, Value>,
    recent: &[(String, String)],
) {
    let Some(path) = path() else { return };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let state = render(watched, counts, now);
    alerts(state["total"].as_u64().unwrap_or(0), recent);
    let body = state.to_string();
    let Some(dir) = path.parent() else { return };
    let temporary = path.with_extension("json.tmp");
    if fs::create_dir_all(dir).is_ok() && fs::write(&temporary, body).is_ok() {
        let _ = fs::rename(&temporary, &path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alert_files_hold_recent_lines_and_the_total() {
        let dir = std::env::temp_dir().join(format!("fili-mail-alerts-{}", std::process::id()));
        alerts_in(&dir, 3, &[("Alice\tM.".into(), "Hi\nthere".into())]);
        assert_eq!(
            fs::read_to_string(dir.join("mail")).unwrap(),
            "Alice M.\tHi there\n"
        );
        assert_eq!(fs::read_to_string(dir.join("mail.count")).unwrap(), "3\n");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn totals_every_account_and_keeps_errors() {
        let watched = HashMap::from([
            ("imap:a@x.org".into(), "a@x.org".into()),
            ("b@y.org".into(), "b@y.org".into()),
        ]);
        let counts = HashMap::from([
            ("imap:a@x.org".into(), json!({"unread":2,"error":""})),
            (
                "b@y.org".into(),
                json!({"unread":3,"error":"gmail_http_failed"}),
            ),
        ]);
        let out = render(&watched, &counts, 9);
        assert_eq!(out["total"], 5);
        assert_eq!(out["accounts"][0]["error"], "gmail_http_failed");
    }

    #[test]
    fn the_window_uses_a_recent_count_of_the_daemon_and_asks_the_server_otherwise() {
        let watched = HashMap::from([
            ("imap:a@x.org".into(), "a@x.org".into()),
            ("b@y.org".into(), "b@y.org".into()),
            ("jmap:c@z.org".into(), "c@z.org".into()),
            ("imap:d@x.org".into(), "d@x.org".into()),
        ]);
        let counts = HashMap::from([
            (
                "imap:a@x.org".into(),
                json!({"unread":2,"error":"","checkedAt":100_000}),
            ),
            (
                "b@y.org".into(),
                json!({"unread":3,"error":"gmail_http_failed","checkedAt":100_000}),
            ),
            (
                "jmap:c@z.org".into(),
                json!({"unread":4,"error":"","checkedAt":100_000}),
            ),
        ]);
        let state = render(&watched, &counts, 100);
        let kept =
            |account, now, newer| kept_unread_in(&state, account, now, newer, KEPT_MAX_AGE_MS);
        // Checked a minute ago: no request
        assert_eq!(kept("imap:a@x.org", 160_000, 0), Some(2));
        // The daemon stopped: ask the server
        assert_eq!(kept("imap:a@x.org", 100_000 + KEPT_MAX_AGE_MS, 0), None);
        // The window counted after a change of its own, the daemon has not checked since
        assert_eq!(kept("imap:a@x.org", 160_000, 120_000), None);
        // A failed check, a provider the daemon counts differently, an account not checked yet, an unknown one
        assert_eq!(kept("b@y.org", 160_000, 0), None);
        assert_eq!(kept("jmap:c@z.org", 160_000, 0), None);
        assert_eq!(kept("imap:d@x.org", 160_000, 0), None);
        assert_eq!(kept("imap:e@x.org", 160_000, 0), None);
    }
}
