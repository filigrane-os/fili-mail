//! Native action planning and submission. Mutations are never retried.
use super::read::{Mailboxes, mailboxes, message_id, resolve};
#[allow(clippy::wildcard_imports)]
// split from the parent module: shares its imports and helpers
use super::*;
use base64::engine::general_purpose::{STANDARD_NO_PAD, URL_SAFE_NO_PAD};
use std::collections::BTreeMap;
/// Messages `imap.emptyTrash` deletes per call
pub(crate) const EMPTY_TRASH_BATCH: u32 = 500;
fn ids(p: &Value) -> Result<BTreeMap<String, Vec<u32>>> {
    let entries = p["ids"].as_array().ok_or("invalid_params")?;
    if entries.len() > 500 {
        return Err("invalid_params");
    }
    let mut groups: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    for id in entries {
        let (uid, folder) = message_id(id.as_str().ok_or("invalid_params")?)?;
        groups.entry(folder).or_default().push(uid);
    }
    Ok(groups)
}
fn strings(p: &Value, key: &str) -> Result<Vec<String>> {
    p[key]
        .as_array()
        .ok_or("invalid_params")?
        .iter()
        .map(|v| {
            let value = v.as_str().ok_or("invalid_params")?;
            quote(value)?;
            Ok(value.to_owned())
        })
        .collect()
}
fn plan(
    method: &str,
    p: &Value,
    boxes: &Mailboxes,
) -> Result<(Vec<String>, Vec<String>, Option<String>)> {
    if method == "imap.trash" {
        return Ok((vec![], vec![], Some(resolve(boxes, "\\Trash")?)));
    }
    if method == "imap.untrash" {
        return Ok((vec![], vec!["\\Deleted".into()], Some("INBOX".into())));
    }
    let added = strings(p, "addLabelIds")?;
    let removed = strings(p, "removeLabelIds")?;
    let has = |items: &[String], name: &str| items.iter().any(|v| v.eq_ignore_ascii_case(name));
    let target = if has(&removed, "INBOX") {
        added.first().cloned()
    } else {
        None
    };
    let mut add = Vec::new();
    let mut remove = Vec::new();
    let mut destination = None;
    if target.is_none() && has(&added, "UNREAD") {
        remove.push("\\Seen".into());
    }
    if has(&removed, "UNREAD") {
        add.push("\\Seen".into());
    }
    if target.is_none() && has(&added, "STARRED") {
        add.push("\\Flagged".into());
    }
    if has(&removed, "STARRED") {
        remove.push("\\Flagged".into());
    }
    if has(&removed, "INBOX") {
        destination = Some(if let Some(target) = target.clone() {
            quote(&target)?;
            target
        } else {
            resolve(boxes, "\\Archive")?
        });
    }
    if target.is_none() {
        for (label, folder) in [("INBOX", "INBOX"), ("TRASH", "\\Trash"), ("SPAM", "\\Junk")] {
            if has(&added, label) {
                destination = Some(resolve(boxes, folder)?);
            }
        }
    }
    Ok((add, remove, destination))
}
fn encoded_mailbox(name: &str) -> Result<String> {
    fn flush(out: &mut String, run: &mut Vec<u8>) {
        if !run.is_empty() {
            out.push('&');
            out.push_str(&STANDARD_NO_PAD.encode(&*run).replace('/', ","));
            out.push('-');
            run.clear();
        }
    }
    if name.trim().is_empty() || name.len() > 4096 || !safe(name) {
        return Err("invalid_params");
    }
    let mut out = String::new();
    let mut run = Vec::new();
    for ch in name.chars() {
        if ch.is_ascii() {
            flush(&mut out, &mut run);
            if ch == '&' {
                out.push_str("&-");
            } else {
                out.push(ch);
            }
        } else {
            let mut buf = [0; 2];
            for unit in ch.encode_utf16(&mut buf) {
                run.extend_from_slice(&unit.to_be_bytes());
            }
        }
    }
    flush(&mut out, &mut run);
    Ok(out)
}
async fn append(w: &mut Wire, folder: &str, body: &[u8], flag: &str) -> Result<()> {
    write(
        w,
        format!(
            "O1 APPEND {} ({flag}) {{{}}}\r\n",
            quote(folder)?,
            body.len()
        )
        .as_bytes(),
    )
    .await?;
    let answer = line(w).await?;
    if !answer.starts_with(b"+") {
        return Err("imap_command_failed");
    }
    write(w, body).await?;
    write(w, b"\r\n").await?;
    // Not `response`: a bridge uploads the whole message before it answers, which outlasts `COMMAND_BUDGET` for a
    // large attachment. `CALL_BUDGET` still bounds the wait.
    records(w, "O1", false, |_| Ok(()), |_| "imap_command_failed").await?;
    Ok(())
}
async fn delete_uid(w: &mut Wire, uid: u32) -> Result<()> {
    command(w, &format!("UID STORE {uid} +FLAGS.SILENT (\\Deleted)")).await?;
    command(w, &format!("UID EXPUNGE {uid}")).await?;
    Ok(())
}
/// The Message-ID of a draft of the composer (`Prepared::draft_raw`), none for any other message.
fn draft_message_id(body: &[u8]) -> Option<String> {
    use mailparse::MailHeaderMap;
    let (headers, _) = mailparse::parse_headers(body).ok()?;
    let id = headers.get_first_value("Message-ID")?;
    (id.starts_with("<draft-") && id.ends_with("@fili-mail.invalid>")).then_some(id)
}
/// UIDs of an untagged `* SEARCH` answer, oldest first.
fn search_uids(answer: &[u8]) -> Vec<u32> {
    let mut uids: Vec<u32> = String::from_utf8_lossy(answer)
        .lines()
        .filter_map(|line| line.strip_prefix("* SEARCH"))
        .flat_map(str::split_whitespace)
        .filter_map(|uid| uid.parse().ok())
        .collect();
    uids.sort_unstable();
    uids
}
fn raw(p: &Value) -> Result<Vec<u8>> {
    let text = string(p, "raw")?;
    if text.len() > LIMIT * 4 / 3 + 4 {
        return Err("invalid_params");
    }
    let body = URL_SAFE_NO_PAD.decode(text).map_err(|_| "invalid_params")?;
    if body.is_empty() || body.len() > crate::message::MAX_IMAP_MESSAGE {
        return Err("invalid_params");
    }
    Ok(body)
}
fn envelope(body: &[u8], fallback: &str) -> Result<(String, Vec<String>)> {
    let (headers, _) = mailparse::parse_headers(body).map_err(|_| "invalid_message")?;
    let from = crate::message::envelope::sender(&headers)?.unwrap_or_else(|| fallback.into());
    let mut recipients = Vec::new();
    for key in ["To", "Cc", "Bcc"] {
        for address in crate::message::envelope::addresses(&headers, key)? {
            if !recipients.contains(&address) {
                recipients.push(address);
            }
        }
    }
    if recipients.is_empty() {
        return Err("smtp_no_recipients");
    }
    Ok((from, recipients))
}
fn without_bcc(body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len());
    let mut headers = true;
    let mut omit = false;
    for line in body.split_inclusive(|b| *b == b'\n') {
        if headers {
            let content = line
                .strip_suffix(b"\n")
                .unwrap_or(line)
                .strip_suffix(b"\r")
                .unwrap_or(line.strip_suffix(b"\n").unwrap_or(line));
            if content.is_empty() {
                headers = false;
                omit = false;
            } else if !matches!(line.first(), Some(b' ' | b'\t')) {
                omit = content
                    .iter()
                    .position(|b| *b == b':')
                    .is_some_and(|at| content[..at].trim_ascii().eq_ignore_ascii_case(b"Bcc"));
            }
        }
        if !omit {
            out.extend_from_slice(line);
        }
    }
    out
}
pub(super) fn validate(method: &str, p: &Value) -> Result<()> {
    match method {
        "imap.createFolder" => {
            encoded_mailbox(string(p, "name")?)?;
        }
        "imap.renameFolder" => {
            let id = string(p, "id")?;
            if id.is_empty() {
                return Err("invalid_params");
            }
            quote(id)?;
            encoded_mailbox(string(p, "name")?)?;
        }
        "imap.deleteFolder" => {
            let id = string(p, "id")?;
            if id.is_empty() {
                return Err("invalid_params");
            }
            quote(id)?;
        }
        "imap.copy" => {
            ids(p)?;
            if string(p, "folder")?.is_empty() {
                return Err("invalid_params");
            }
            quote(string(p, "folder")?)?;
        }
        "imap.modify" => {
            ids(p)?;
            strings(p, "addLabelIds")?;
            strings(p, "removeLabelIds")?;
        }
        "imap.trash" | "imap.untrash" => {
            ids(p)?;
        }
        "imap.deleteDraft" => {
            message_id(string(p, "id")?)?;
        }
        "imap.saveDraft" | "imap.send" => {
            let body = raw(p)?;
            if method == "imap.saveDraft"
                && let Some(value) = p.get("draftId")
            {
                let id = value.as_str().ok_or("invalid_params")?;
                if !id.is_empty() {
                    message_id(id)?;
                }
            }
            if method == "imap.send" {
                smtp_data(&body)?;
                envelope(&body, "unused@example.org")?;
            }
        }
        _ => {}
    }
    Ok(())
}
pub(super) async fn call(
    method: &str,
    p: &Value,
    sent: &std::sync::atomic::AtomicBool,
) -> Result<Value> {
    call_planned(method, p, sent, None, None).await
}
// the similar names are distinct words; one linear sequence of steps; splitting it would scatter the flow
#[allow(clippy::similar_names, clippy::too_many_lines)]
pub(super) async fn call_planned(
    method: &str,
    p: &Value,
    sent: &std::sync::atomic::AtomicBool,
    planned: Option<&Mailboxes>,
    mut completed_folders: Option<&mut Vec<String>>,
) -> Result<Value> {
    if method == "imap.send" {
        let body = raw(p)?;
        if p["oauth"] == true && p["settings"]["send"] == "graph" {
            let result = crate::auth::Session::default()
                .call(
                    "outlook.graphSend",
                    &json!({"accountId":p["accountId"],"raw":p["raw"]}),
                )
                .await?;
            sent.store(true, std::sync::atomic::Ordering::SeqCst);
            return Ok(result);
        }
        let (from, recipients) = envelope(&body, string(&p["settings"], "username")?)?;
        let mut submit = p.clone();
        submit["from"] = json!(from);
        submit["recipients"] = json!(recipients);
        submit["body"] = json!(STANDARD.encode(without_bcc(&body)));
        super::send(&submit).await?;
        sent.store(true, std::sync::atomic::Ordering::SeqCst);
        let copy = async {
            let (mut w, key) = acquire(p).await?;
            let boxes = mailboxes(&mut w, p).await?;
            let folder = resolve(&boxes, "\\Sent")?;
            append(&mut w, &folder, &body, "\\Seen").await?;
            release(w, key).await;
            Ok::<_, &'static str>(())
        }
        .await;
        return Ok(
            json!({"sent":true,"warning":if copy.is_ok(){""}else{"Sent, but the copy for the Sent folder could not be saved"}}),
        );
    }
    // Validate every mutation's identifiers and bytes before connecting.
    let folder_command = match method {
        "imap.createFolder" => Some(format!(
            "CREATE {}",
            quote(&encoded_mailbox(string(p, "name")?)?)?
        )),
        "imap.renameFolder" => Some(format!(
            "RENAME {} {}",
            quote(string(p, "id")?)?,
            quote(&encoded_mailbox(string(p, "name")?)?)?
        )),
        "imap.deleteFolder" => {
            let id = string(p, "id")?;
            if id.is_empty() {
                return Err("invalid_params");
            }
            Some(format!("DELETE {}", quote(id)?))
        }
        _ => None,
    };
    let groups = if matches!(method, "imap.modify" | "imap.trash" | "imap.untrash") {
        let groups = ids(p)?;
        if method == "imap.modify" {
            strings(p, "addLabelIds")?;
            strings(p, "removeLabelIds")?;
        }
        Some(groups)
    } else {
        None
    };
    let copying = if method == "imap.copy" {
        Some((ids(p)?, string(p, "folder")?.to_owned()))
    } else {
        None
    };
    let draft = if method == "imap.saveDraft" {
        Some(raw(p)?)
    } else {
        None
    };
    let deleting = if method == "imap.deleteDraft" {
        Some(message_id(string(p, "id")?)?)
    } else {
        None
    };
    let (mut w, key) = acquire(p).await?;
    let result = if let Some(command_text) = folder_command {
        command(&mut w, &command_text).await?;
        read::invalidate().await;
        json!({})
    } else {
        let boxes = match planned {
            Some(boxes) => boxes.clone(),
            None => mailboxes(&mut w, p).await?,
        };
        if let Some(groups) = groups {
            let (add, remove, destination) = plan(method, p, &boxes)?;
            for (folder, uids) in groups {
                command(&mut w, &format!("SELECT {}", quote(&folder)?)).await?;
                let set = uids
                    .iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join(",");
                for (mode, flags) in [("+", &add), ("-", &remove)] {
                    if !flags.is_empty() {
                        command(
                            &mut w,
                            &format!("UID STORE {set} {mode}FLAGS.SILENT ({})", flags.join(" ")),
                        )
                        .await?;
                    }
                }
                if let Some(target) = &destination
                    && target != &folder
                {
                    // "All Mail" (special use \All) holds every message: some servers (Proton Bridge) refuse to MOVE out of it
                    // ("operation not allowed"). Only then, a copy into the destination is what moving from it means.
                    // Everywhere else, and on every server that accepts the MOVE, nothing changes.
                    let from_all = boxes.special.get("\\all").is_some_and(|all| all == &folder);
                    let can_move = boxes
                        .capabilities
                        .iter()
                        .any(|v| v.eq_ignore_ascii_case("MOVE"));
                    if from_all && can_move {
                        let moved =
                            command(&mut w, &format!("UID MOVE {set} {}", quote(target)?)).await;
                        if moved == Err("imap_command_failed") {
                            command(&mut w, &format!("UID COPY {set} {}", quote(target)?)).await?;
                        } else {
                            moved?;
                        }
                    } else if boxes
                        .capabilities
                        .iter()
                        .any(|v| v.eq_ignore_ascii_case("MOVE"))
                    {
                        command(&mut w, &format!("UID MOVE {set} {}", quote(target)?))
                            .await
                            .inspect_err(|_| {
                                log::warn!(
                                    "IMAP move refused: from {folder:?} to {target:?}, {} messages",
                                    uids.len()
                                );
                            })?;
                    } else {
                        command(&mut w, &format!("UID COPY {set} {}", quote(target)?)).await?;
                        command(
                            &mut w,
                            &format!("UID STORE {set} +FLAGS.SILENT (\\Deleted)"),
                        )
                        .await?;
                        command(&mut w, &format!("UID EXPUNGE {set}")).await?;
                    }
                }
                // Record only a fully acknowledged group. Keep the ledger
                // outside this future so later errors and deadline cancellation
                // cannot discard earlier successes or invite their retry.
                if let Some(completed) = completed_folders.as_mut() {
                    completed.push(folder);
                }
            }
            json!({})
        } else if let Some((groups, target)) = copying {
            for (folder, uids) in groups {
                command(&mut w, &format!("SELECT {}", quote(&folder)?)).await?;
                let set = uids
                    .iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join(",");
                command(&mut w, &format!("UID COPY {set} {}", quote(&target)?)).await?;
            }
            read::invalidate().await;
            json!({})
        } else if let Some(body) = draft {
            let folder = resolve(&boxes, "\\Drafts")?;
            append(&mut w, &folder, &body, "\\Draft").await?;
            let warning = if let Some(id) = p["draftId"].as_str().filter(|id| !id.is_empty()) {
                if let Ok((uid, previous_folder)) = message_id(id)
                    && previous_folder == folder
                {
                    let cleanup = async {
                        command(&mut w, &format!("SELECT {}", quote(&folder)?)).await?;
                        delete_uid(&mut w, uid).await
                    }
                    .await;
                    if cleanup.is_ok() {
                        ""
                    } else {
                        "The updated draft was saved, but the old copy could not be removed"
                    }
                } else {
                    "The updated draft was saved, but the old copy could not be identified"
                }
            } else {
                ""
            };
            let mut saved = json!({"saved":true,"warning":warning});
            if let Some(own) = draft_message_id(&body) {
                command(&mut w, &format!("SELECT {}", quote(&folder)?)).await?;
                let found = command(
                    &mut w,
                    &format!("UID SEARCH HEADER Message-ID {}", quote(&own)?),
                )
                .await?;
                let mut uids = search_uids(&found);
                if let Some(newest) = uids.pop() {
                    for uid in uids {
                        delete_uid(&mut w, uid).await?;
                    }
                    saved["id"] = json!(format!("{newest}:{folder}"));
                }
            }
            saved
        } else if method == "imap.emptyTrash" {
            // Only ever the server's Trash folder (resolved by its special-use role), never a folder named by the caller
            let folder = resolve(&boxes, "\\Trash")?;
            let selected = command(&mut w, &format!("SELECT {}", quote(&folder)?)).await?;
            let exists = String::from_utf8_lossy(&selected)
                .lines()
                .find_map(|l| {
                    l.strip_prefix("* ")?
                        .trim_end()
                        .strip_suffix(" EXISTS")?
                        .trim()
                        .parse::<u32>()
                        .ok()
                })
                .unwrap_or(0);
            // One batch per call (the oldest 500 by position): a big Trash would not fit in the call's time budget.
            // The caller repeats while `remaining` is not 0.
            let batch = exists.min(EMPTY_TRASH_BATCH);
            if batch > 0 {
                command(
                    &mut w,
                    &format!("STORE 1:{batch} +FLAGS.SILENT (\\Deleted)"),
                )
                .await?;
                command(&mut w, "EXPUNGE").await?;
            }
            read::invalidate().await;
            json!({"deleted":batch,"remaining":exists - batch})
        } else if let Some((uid, folder)) = deleting {
            command(&mut w, &format!("SELECT {}", quote(&folder)?)).await?;
            delete_uid(&mut w, uid).await?;
            json!({})
        } else {
            return Err("method_not_found");
        }
    };
    release(w, key).await;
    Ok(result)
}
#[cfg(test)]
mod tests;

#[cfg(test)]
mod draft_tests {
    use super::*;

    #[test]
    fn only_composer_drafts_are_replaced_and_search_answers_are_sorted() {
        let own = b"Message-ID: <draft-ab@fili-mail.invalid>\r\n\r\nx";
        assert_eq!(
            draft_message_id(own).as_deref(),
            Some("<draft-ab@fili-mail.invalid>")
        );
        assert_eq!(
            draft_message_id(b"Message-ID: <ab@example.org>\r\n\r\nx"),
            None
        );
        assert_eq!(search_uids(b"* SEARCH 12 3\r\nO1 OK\r\n"), vec![3, 12]);
        assert!(search_uids(b"* SEARCH\r\n").is_empty());
    }
}
