//! The filters against the real mailboxes: list the inbox, plan, act, remember, keep a journal.
use std::collections::BTreeSet;
use super::engine::{self, Message, Tracks};
use super::model::{self, Action, Filter};
use crate::backend::Session;
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::PathBuf};

const PAGE: usize = 100;
/// Bodies read per account and pass for `body` conditions
const BODIES: usize = 50;
// `mail.act` takes 1000 ids once a row stands for its whole conversation
const BATCH: usize = 200;
const JOURNAL_LINES: usize = 500;

pub(crate) fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn state_dir() -> Result<PathBuf, &'static str> {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
        .map(|base| base.join("filigrane/mail"))
        .ok_or("filter_state_unavailable")
}

/// One pass at a time, whoever asks (daemon, window, command line): two would act twice.
fn lock() -> Result<std::fs::File, &'static str> {
    use std::os::fd::AsRawFd;
    let dir = state_dir()?;
    std::fs::create_dir_all(&dir).map_err(|_| "filter_state_unavailable")?;
    let file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(dir.join("filters.lock"))
        .map_err(|_| "filter_state_unavailable")?;
    // SAFETY: flock on a descriptor this function owns.
    let locked = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0;
    locked.then_some(file).ok_or("filter_busy")
}

type State = BTreeMap<String, Tracks>;

fn load_state() -> State {
    state_dir()
        .ok()
        .and_then(|d| std::fs::read(d.join("filters-state.json")).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn save_state(state: &State) -> Result<(), &'static str> {
    let text = serde_json::to_string(state).map_err(|_| "filter_state_unavailable")?;
    super::write_private(&state_dir()?.join("filters-state.json"), &text)
}

fn journal(entries: &[Value]) {
    let Ok(path) = state_dir().map(|d| d.join("filters-log.jsonl")) else {
        return;
    };
    let mut lines: Vec<String> = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect();
    lines.extend(entries.iter().map(Value::to_string));
    let drop = lines.len().saturating_sub(JOURNAL_LINES);
    let _ = super::write_private(&path, &(lines.split_off(drop).join("\n") + "\n"));
}

/// Newest first.
pub fn read_journal(limit: usize) -> Vec<Value> {
    state_dir()
        .ok()
        .and_then(|d| std::fs::read_to_string(d.join("filters-log.jsonl")).ok())
        .map(|text| {
            text.lines()
                .rev()
                .take(limit)
                .filter_map(|l| serde_json::from_str(l).ok())
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Clone)]
pub struct Account {
    pub id: String,
    pub provider: String,
}

pub async fn accounts() -> Result<Vec<Account>, &'static str> {
    let listed = tokio::task::spawn_blocking(crate::account::list)
        .await
        .map_err(|_| "worker_failed")??;
    Ok(listed["accounts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| a["pending"] != true && a["provider"] != "hey")
        .filter_map(|a| {
            let id = a["id"].as_str().filter(|id| !id.is_empty())?;
            let provider = a["provider"].as_str().map_or_else(
                || id.split_once(':').map_or("gmail", |p| p.0).to_owned(),
                str::to_owned,
            );
            Some(Account {
                id: id.to_owned(),
                provider,
            })
        })
        .collect())
}

/// The newest messages of one source: the inbox (`folder` empty) or the folder a filter watches.
async fn list(
    session: &Session,
    account: &Account,
    folder: &str,
    depth: usize,
) -> Result<Vec<Message>, &'static str> {
    let mut messages = Vec::new();
    let mut token = String::new();
    let id = if folder.is_empty() {
        String::new()
    } else {
        find_folder(&folders(session, account).await?, folder, false)
            .and_then(|f| f["id"].as_str())
            .ok_or("filter_folder_unknown")?
            .to_owned()
    };
    while messages.len() < depth {
        let mut params =
            json!({"account":account.id,"mailbox":"inbox","limit":PAGE,"pageToken":token});
        if !id.is_empty() {
            params["folder"] = json!(id);
        }
        let page = session.dispatch("mail.list", &params).await?;
        messages.extend(
            page["messages"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Message::from_row)
                .map(|m| Message {
                    folder: folder.to_owned(),
                    ..m
                }),
        );
        token = page["nextPageToken"].as_str().unwrap_or("").to_owned();
        if token.is_empty() {
            break;
        }
    }
    Ok(messages)
}

/// Read the bodies that decide whether a message is one of a filter's (reading does not mark it read).
async fn read_bodies(
    session: &Session,
    account: &str,
    filters: &[Filter],
    messages: &mut [Message],
    tracks: &Tracks,
) {
    let mut left = BODIES;
    for m in messages.iter_mut() {
        if left == 0 {
            return;
        }
        let wanted = filters.iter().any(|f| {
            f.enabled
                && f.applies_to(account)
                && f.folder == m.folder
                && !tracks
                    .get(&m.key)
                    .is_some_and(|t| t.done.contains(&f.revision()))
                && engine::matches(f, m).is_none()
        });
        if wanted {
            left -= 1;
            if let Ok(read) = session
                .dispatch("mail.read", &json!({"account":account,"id":m.id}))
                .await
            {
                m.body = read["message"]["body"]["text"].as_str().map(str::to_owned);
            }
        }
    }
}

/// The folders and labels of an account: `{id, name, kind: "folder"|"label"}`.
pub async fn folders(session: &Session, account: &Account) -> Result<Vec<Value>, &'static str> {
    match account.provider.as_str() {
        "gmail" => {
            let labels = session
                .dispatch("gmail.labels", &json!({"accountId":account.id}))
                .await?;
            Ok(labels
                .as_array()
                .into_iter()
                .flatten()
                .filter(|l| l["system"] == false)
                .map(|l| json!({"id":l["id"],"name":l["rawName"],"kind":"label"}))
                .collect())
        }
        "imap" | "outlook" => {
            let answer = session
                .dispatch("imap.folders", &json!({"accountId":account.id}))
                .await?;
            Ok(answer["labels"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|l| l["system"] == false)
                .filter_map(|l| {
                    let id = l["rawName"].as_str()?;
                    let shown = l["name"].as_str().unwrap_or(id);
                    (!matches!(id, "Labels" | "Folders" | "All Mail" | "INBOX" | "Starred")).then(|| {
                        json!({"id":id,"name":shown,"kind":if id.starts_with("Labels/") { "label" } else { "folder" }})
                    })
                })
                .collect())
        }
        _ => Err("filter_unsupported"),
    }
}

/// The folder named `wanted`: as it is, or under the "Folders/" and "Labels/" of Proton Bridge.
pub fn find_folder<'a>(folders: &'a [Value], wanted: &str, label: bool) -> Option<&'a Value> {
    let wanted = wanted.trim().to_lowercase();
    let prefix = if label { "labels/" } else { "folders/" };
    [wanted.clone(), format!("{prefix}{wanted}")]
        .iter()
        .find_map(|name| {
            folders.iter().find(|f| {
                f["name"]
                    .as_str()
                    .is_some_and(|n| n.to_lowercase() == *name)
            })
        })
}

/// Create the folder or label an action names, where the account does not have it yet.
pub async fn create_folder(
    session: &Session,
    account: &Account,
    name: &str,
    label: bool,
) -> Result<(), &'static str> {
    let existing = folders(session, account).await?;
    if find_folder(&existing, name, label).is_some() {
        return Ok(());
    }
    if account.provider == "gmail" {
        session
            .dispatch(
                "gmail.createLabel",
                &json!({"accountId":account.id,"name":name}),
            )
            .await?;
    } else {
        // Proton Bridge only takes new names under its two roots
        let bridge = existing.iter().any(|f| {
            f["id"]
                .as_str()
                .is_some_and(|id| id.starts_with("Folders/") || id.starts_with("Labels/"))
        });
        let rooted = name.starts_with("Folders/") || name.starts_with("Labels/");
        let full = if bridge && !rooted {
            format!("{}/{name}", if label { "Labels" } else { "Folders" })
        } else {
            name.to_owned()
        };
        session
            .dispatch(
                "imap.createFolder",
                &json!({"accountId":account.id,"name":full}),
            )
            .await?;
    }
    Ok(())
}

async fn act(
    session: &Session,
    account: &Account,
    action: &Action,
    ids: &[String],
    folders: &[Value],
) -> Result<(), &'static str> {
    let kind = action.kind.as_str();
    if !action.needs_folder() {
        let params = json!({"account":account.id,"operation":kind,"ids":ids,"execute":true});
        let answer = session.dispatch("mail.act", &params).await?;
        return match answer["failedIds"].as_array() {
            Some(failed) if failed.is_empty() => Ok(()),
            _ => Err("filter_action_failed"),
        };
    }
    let folder = find_folder(folders, &action.to, kind != "move")
        .and_then(|f| f["id"].as_str())
        .ok_or("filter_folder_unknown")?;
    let (add, remove): (Vec<&str>, Vec<&str>) = match kind {
        "move" => (vec![folder], vec!["INBOX"]),
        "label" => (vec![folder], vec![]),
        _ => (vec![], vec![folder]),
    };
    let params =
        json!({"accountId":account.id,"ids":ids,"addLabelIds":add,"removeLabelIds":remove});
    let answer = match (account.provider.as_str(), kind) {
        ("gmail", _) => session.dispatch("gmail.batchModify", &params).await,
        ("imap" | "outlook", "move") => session.dispatch("imap.modify", &params).await,
        // An IMAP label (Proton Bridge) is a copy of the message in the label's folder
        ("imap" | "outlook", "label") => {
            session
                .dispatch(
                    "imap.copy",
                    &json!({"accountId":account.id,"ids":ids,"folder":folder}),
                )
                .await
        }
        _ => Err("filter_unsupported"),
    }?;
    session.invalidate_action_caches(&account.id).await;
    if answer["error"].is_string() {
        Err("filter_action_failed")
    } else {
        Ok(())
    }
}

fn row(filter: &Filter, account: &str, m: &Message) -> Value {
    let (name, email) = m.from.first().cloned().unwrap_or_default();
    json!({
        "filter":filter.name,"filterId":filter.id,"accountId":account,"id":m.id,
        "from":if name.is_empty() { email } else { name },"subject":m.subject,"date":m.date,
        "actions":filter.actions,
    })
}

#[derive(Default)]
pub struct Report {
    pub applied: Vec<Value>,
    pub errors: Vec<Value>,
}

impl Report {
    pub fn value(&self, executed: bool) -> Value {
        json!({"executed":executed,"count":self.applied.len(),"messages":self.applied,"errors":self.errors})
    }
}

/// One pass over the `depth` newest messages of the inbox and of each watched folder, account by account. `execute` false only says what would happen.
pub async fn pass(
    session: &Session,
    only: Option<&str>,
    depth: usize,
    execute: bool,
) -> Result<Report, &'static str> {
    let mut report = Report::default();
    let filters = model::load_from(&model::path())?;
    if !filters.iter().any(|f| f.enabled) {
        return Ok(report);
    }
    let _lock = lock()?;
    let mut state = load_state();
    for account in accounts().await? {
        if only.is_some_and(|id| id != account.id)
            || !filters
                .iter()
                .any(|f| f.enabled && f.applies_to(&account.id))
        {
            continue;
        }
        let sources: BTreeSet<&str> = filters
            .iter()
            .filter(|f| f.enabled && f.applies_to(&account.id))
            .map(|f| f.folder.as_str())
            .collect();
        let mut messages = Vec::new();
        for source in sources {
            match list(session, &account, source, depth).await {
                Ok(found) => messages.extend(found),
                Err(error) => report
                    .errors
                    .push(json!({"accountId":account.id,"error":error})),
            }
        }
        let tracks = state.entry(account.id.clone()).or_default();
        let at = now();
        engine::observe(tracks, &messages, at);
        read_bodies(session, &account.id, &filters, &mut messages, tracks).await;
        let steps = engine::plan(&filters, &account.id, &messages, tracks, at);
        if !execute {
            report.applied.extend(
                steps
                    .iter()
                    .map(|s| row(s.filter, &account.id, &messages[s.message])),
            );
            continue;
        }
        // Filter by filter, in their order, so that each one's actions go out in batches
        let mut done = Vec::new();
        let mut known: Option<Vec<Value>> = None;
        for filter in &filters {
            let picked: Vec<&Message> = steps
                .iter()
                .filter(|s| s.filter.id == filter.id)
                .map(|s| &messages[s.message])
                .collect();
            if picked.is_empty() {
                continue;
            }
            if filter.actions.iter().any(Action::needs_folder) && known.is_none() {
                known = Some(folders(session, &account).await.unwrap_or_default());
            }
            let step = engine::Step { filter, message: 0 };
            let ids: Vec<String> = picked.iter().map(|m| m.id.clone()).collect();
            let mut failed = None;
            'actions: for action in step.actions() {
                for chunk in ids.chunks(BATCH) {
                    if let Err(error) = act(
                        session,
                        &account,
                        action,
                        chunk,
                        known.as_deref().unwrap_or_default(),
                    )
                    .await
                    {
                        failed = Some(error);
                        break 'actions;
                    }
                }
            }
            match failed {
                // Not remembered: the next pass tries again
                Some(error) => report
                    .errors
                    .push(json!({"accountId":account.id,"filter":filter.name,"error":error})),
                None => {
                    for m in picked {
                        tracks
                            .entry(m.key.clone())
                            .or_default()
                            .done
                            .insert(filter.revision());
                        let mut entry = row(filter, &account.id, m);
                        entry["at"] = json!(at);
                        done.push(entry);
                    }
                }
            }
        }
        journal(&done);
        report.applied.extend(done);
    }
    // A dry run leaves no trace: the delays after reading start with real passes
    if execute {
        save_state(&state)?;
    }
    Ok(report)
}

/// The messages (of the inbox, or of its folder) a filter (saved or not) is about, whatever their delay.
pub async fn preview(
    session: &Session,
    filter: &Filter,
    only: Option<&str>,
    depth: usize,
) -> Result<Value, &'static str> {
    let mut found = Vec::new();
    let mut errors = Vec::new();
    for account in accounts().await? {
        if only.is_some_and(|id| id != account.id) || !filter.applies_to(&account.id) {
            continue;
        }
        let mut messages = match list(session, &account, &filter.folder, depth).await {
            Ok(messages) => messages,
            Err(error) => {
                errors.push(json!({"accountId":account.id,"error":error}));
                continue;
            }
        };
        let filters = [Filter {
            enabled: true,
            ..filter.clone()
        }];
        read_bodies(
            session,
            &account.id,
            &filters,
            &mut messages,
            &Tracks::new(),
        )
        .await;
        found.extend(
            messages
                .iter()
                .filter(|m| engine::matches(filter, m) == Some(true))
                .map(|m| row(filter, &account.id, m)),
        );
    }
    Ok(json!({"count":found.len(),"messages":found,"errors":errors}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_found_by_its_short_name_under_the_bridge_roots() {
        let folders = [
            json!({"id":"Folders/News","name":"Folders/News"}),
            json!({"id":"Labels/News","name":"Labels/News"}),
        ];
        assert_eq!(
            find_folder(&folders, "news", false).unwrap()["id"],
            "Folders/News"
        );
        assert_eq!(
            find_folder(&folders, "News", true).unwrap()["id"],
            "Labels/News"
        );
        assert_eq!(
            find_folder(&folders, "Labels/News", false).unwrap()["id"],
            "Labels/News"
        );
        assert!(find_folder(&folders, "Work", false).is_none());
    }
}
