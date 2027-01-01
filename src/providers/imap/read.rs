//! Mailbox discovery, UID search and MIME reads. No protocol is interpreted by QML.
#[allow(clippy::wildcard_imports)]
// split from the parent module: shares its imports and helpers
use super::*;
use base64::engine::general_purpose::{STANDARD_NO_PAD, URL_SAFE_NO_PAD};
use std::collections::{BTreeMap, BTreeSet};
mod headers;
mod search;
#[derive(Clone, Debug, PartialEq)]
enum Node {
    Text(Vec<u8>),
    List(Vec<Node>),
    End,
}
impl Node {
    fn text(&self) -> &[u8] {
        if let Self::Text(t) = self { t } else { b"" }
    }
    fn is(&self, value: &str) -> bool {
        self.text().eq_ignore_ascii_case(value.as_bytes())
    }
    fn number(&self) -> Option<u32> {
        std::str::from_utf8(self.text())
            .ok()?
            .parse::<u32>()
            .ok()
            .filter(|n| *n > 0)
    }
    fn list(&self) -> &[Node] {
        if let Self::List(v) = self { v } else { &[] }
    }
    fn string(&self) -> Result<String> {
        String::from_utf8(self.text().to_vec()).map_err(|_| "imap_invalid_response")
    }
}
// one linear sequence of steps; splitting it would scatter the flow
#[allow(clippy::too_many_lines)]
fn nodes(data: &[u8]) -> Result<Vec<Vec<Node>>> {
    // one linear sequence of steps; splitting it would scatter the flow
    #[allow(clippy::too_many_lines)]
    fn parse(
        data: &[u8],
        at: &mut usize,
        nested: bool,
        budget: &mut usize,
        depth: usize,
    ) -> Result<Vec<Node>> {
        if depth > 64 {
            return Err("imap_response_too_complex");
        }
        let mut out = Vec::new();
        while *at < data.len() {
            if *budget == 0 {
                return Err("imap_response_too_complex");
            }
            *budget -= 1;
            match data[*at] {
                b' ' | b'\t' | b'\r' => {
                    *at += 1;
                }
                b'\n' => {
                    *at += 1;
                    if !nested {
                        out.push(Node::End);
                    }
                }
                b'(' => {
                    *at += 1;
                    if nested && out.len() > 100_000 {
                        return Err("imap_response_too_complex");
                    }
                    out.push(Node::List(parse(data, at, true, budget, depth + 1)?));
                }
                b')' => {
                    if !nested {
                        return Err("imap_invalid_response");
                    }
                    *at += 1;
                    return Ok(out);
                }
                b'"' => {
                    *at += 1;
                    let mut v = Vec::new();
                    let mut ended = false;
                    while *at < data.len() {
                        let c = data[*at];
                        *at += 1;
                        if c == b'"' {
                            ended = true;
                            break;
                        }
                        if c == b'\\' {
                            let c = *data.get(*at).ok_or("imap_invalid_response")?;
                            *at += 1;
                            v.push(c);
                        } else {
                            v.push(c);
                        }
                    }
                    if !ended {
                        return Err("imap_invalid_response");
                    }
                    out.push(Node::Text(v));
                }
                b'{' => {
                    let start = *at + 1;
                    let close = data[start..]
                        .iter()
                        .position(|b| *b == b'}')
                        .ok_or("imap_invalid_response")?
                        + start;
                    let n = std::str::from_utf8(&data[start..close])
                        .map_err(|_| "imap_invalid_response")?
                        .trim_end_matches('+')
                        .parse::<usize>()
                        .map_err(|_| "imap_invalid_response")?;
                    *at = close + 1;
                    if data.get(*at..*at + 2) != Some(b"\r\n") {
                        return Err("imap_invalid_response");
                    }
                    *at += 2;
                    if n > data.len() - *at {
                        return Err("imap_invalid_response");
                    }
                    out.push(Node::Text(data[*at..*at + n].to_vec()));
                    *at += n;
                }
                _ => {
                    let start = *at;
                    let mut brackets = 0usize;
                    while *at < data.len() {
                        let c = data[*at];
                        if brackets == 0 && (c.is_ascii_whitespace() || c == b'(' || c == b')') {
                            break;
                        }
                        if c == b'[' {
                            brackets += 1;
                        } else if c == b']' {
                            brackets = brackets.saturating_sub(1);
                        }
                        *at += 1;
                    }
                    if *at == start {
                        return Err("imap_invalid_response");
                    }
                    out.push(Node::Text(data[start..*at].to_vec()));
                }
            }
        }
        if nested {
            return Err("imap_invalid_response");
        }
        Ok(out)
    }
    let flat = parse(data, &mut 0, false, &mut (LIMIT * 2), 0)?;
    Ok(flat
        .split(|n| *n == Node::End)
        .filter(|row| !row.is_empty())
        .map(<[Node]>::to_vec)
        .collect())
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Folder {
    name: String,
    delimiter: String,
    flags: Vec<String>,
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Mailboxes {
    folders: Vec<Folder>,
    pub(super) special: BTreeMap<String, String>,
    pub(super) capabilities: Vec<String>,
}
struct Cached {
    key: String,
    boxes: Mailboxes,
    since: Instant,
}
static EPOCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub(super) async fn invalidate() {
    EPOCH.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    BOXES.get_or_init(Default::default).lock().await.clear();
}
static BOXES: OnceLock<tokio::sync::Mutex<Vec<Cached>>> = OnceLock::new();
fn cache_key(p: &Value) -> String {
    json!([p["settings"], p["credential"], p["oauth"]]).to_string()
}
fn parse_folders(data: &[u8]) -> Result<Mailboxes> {
    let mut folders = Vec::new();
    let mut capabilities = Vec::new();
    for line in nodes(data)? {
        if line.len() >= 3 && line[0].is("*") && line[1].is("CAPABILITY") {
            capabilities = line[2..]
                .iter()
                .map(Node::string)
                .collect::<Result<Vec<_>>>()?;
        }
        if line.len() < 5 || !line[0].is("*") || !line[1].is("LIST") {
            continue;
        }
        let flags = line[2]
            .list()
            .iter()
            .map(Node::string)
            .collect::<Result<Vec<_>>>()?;
        let name = line[4].string()?;
        quote(&name)?;
        let delimiter = if line[3].is("NIL") {
            String::new()
        } else {
            line[3].string()?
        };
        folders.push(Folder {
            name,
            delimiter,
            flags,
        });
    }
    let mut special = BTreeMap::new();
    for folder in &folders {
        if folder
            .flags
            .iter()
            .any(|f| f.eq_ignore_ascii_case("\\Noselect"))
        {
            continue;
        }
        for flag in &folder.flags {
            let flag = flag.to_ascii_lowercase();
            if [
                "\\sent",
                "\\trash",
                "\\drafts",
                "\\archive",
                "\\junk",
                "\\all",
                "\\inbox",
            ]
            .contains(&flag.as_str())
            {
                special.entry(flag).or_insert_with(|| folder.name.clone());
            }
        }
        if folder.name.eq_ignore_ascii_case("INBOX") {
            special.insert("\\inbox".into(), folder.name.clone());
        }
    }
    // Fallbacks select only an existing LIST name, never invent a destination.
    for (flag, names) in [
        ("\\sent", &["sent", "sent items", "sent messages"][..]),
        ("\\trash", &["trash", "deleted items", "deleted messages"]),
        ("\\drafts", &["drafts"]),
        ("\\archive", &["archive", "archives"]),
        ("\\junk", &["junk", "junk email", "spam"]),
    ] {
        if special.contains_key(flag) {
            continue;
        }
        if let Some(folder) = folders.iter().find(|f| {
            !f.flags
                .iter()
                .any(|flag| flag.eq_ignore_ascii_case("\\Noselect"))
                && names.contains(&f.name.to_ascii_lowercase().as_str())
        }) {
            special.insert(flag.into(), folder.name.clone());
        }
    }
    Ok(Mailboxes {
        folders,
        special,
        capabilities,
    })
}
pub(super) async fn discover_mailboxes(w: &mut Wire) -> Result<Mailboxes> {
    let mut data = command(w, "CAPABILITY").await?;
    data.extend(command(w, "LIST \"\" \"*\"").await?);
    parse_folders(&data)
}
pub(super) async fn mailboxes(w: &mut Wire, p: &Value) -> Result<Mailboxes> {
    let key = cache_key(p);
    {
        let mut cache = BOXES.get_or_init(Default::default).lock().await;
        cache.retain(|c| c.since.elapsed() < Duration::from_secs(60));
        if let Some(c) = cache.iter().find(|c| c.key == key && p["refresh"] != true) {
            return Ok(c.boxes.clone());
        }
    }
    let epoch = EPOCH.load(std::sync::atomic::Ordering::SeqCst);
    let boxes = discover_mailboxes(w).await?;
    let mut cache = BOXES.get_or_init(Default::default).lock().await;
    if cache.len() >= 32 {
        cache.remove(0);
    }
    if epoch != EPOCH.load(std::sync::atomic::Ordering::SeqCst) {
        return Ok(boxes);
    }
    cache.push(Cached {
        key,
        boxes: boxes.clone(),
        since: Instant::now(),
    });
    Ok(boxes)
}
pub(super) fn resolve(boxes: &Mailboxes, name: &str) -> Result<String> {
    if name.starts_with('\\') {
        boxes
            .special
            .get(&name.to_ascii_lowercase())
            .cloned()
            .ok_or("imap_folder_unavailable")
    } else {
        quote(name)?;
        Ok(name.into())
    }
}
pub(super) fn mailbox_name(name: &str) -> String {
    let mut out = String::new();
    let mut rest = name;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        rest = &rest[start + 1..];
        let Some(end) = rest.find('-') else {
            out.push('&');
            out.push_str(rest);
            return out;
        };
        let chunk = &rest[..end];
        if chunk.is_empty() {
            out.push('&');
        } else {
            let decoded = STANDARD_NO_PAD
                .decode(chunk.replace(',', "/"))
                .ok()
                .filter(|b| b.len() % 2 == 0 && !b.is_empty())
                .and_then(|b| {
                    String::from_utf16(
                        &b.as_chunks::<2>()
                            .0
                            .iter()
                            .map(|s| u16::from_be_bytes([s[0], s[1]]))
                            .collect::<Vec<_>>(),
                    )
                    .ok()
                });
            if let Some(decoded) = decoded {
                out.push_str(&decoded);
            } else {
                out.push('&');
                out.push_str(chunk);
                out.push('-');
            }
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}
fn folders_value(boxes: &Mailboxes) -> Value {
    let labels:Vec<_>=boxes.folders.iter().filter(|f|!f.flags.iter().any(|flag|flag.eq_ignore_ascii_case("\\Noselect"))).map(|f|json!({"id":f.name,"name":mailbox_name(&f.name),"rawName":f.name,"delimiter":f.delimiter,"system":boxes.special.values().any(|name|name==&f.name),"unread":0,"total":0,"threadsUnread":0})).collect();
    let folders:Vec<_>=boxes.folders.iter().map(|f|json!({"name":f.name,"delimiter":f.delimiter,"flags":f.flags,"selectable":!f.flags.iter().any(|flag|flag.eq_ignore_ascii_case("\\Noselect"))})).collect();
    json!({"labels":labels,"folders":folders,"special":boxes.special,"capabilities":boxes.capabilities})
}
fn query(query: &str) -> Result<(String, String)> {
    if !safe(query) {
        return Err("invalid_params");
    }
    let text = query.trim();
    let (folder, criteria) = if let Some(rest) = text.strip_prefix("folder:") {
        if rest.starts_with('"') {
            let mut at = 1;
            let bytes = rest.as_bytes();
            let mut folder = Vec::new();
            let mut ended = false;
            while at < bytes.len() {
                let b = bytes[at];
                at += 1;
                if b == b'"' {
                    ended = true;
                    break;
                }
                if b == b'\\' {
                    folder.push(*bytes.get(at).ok_or("invalid_params")?);
                    at += 1;
                } else {
                    folder.push(b);
                }
            }
            if !ended {
                return Err("invalid_params");
            }
            (
                String::from_utf8(folder).map_err(|_| "invalid_params")?,
                rest[at..].trim().to_owned(),
            )
        } else {
            let (folder, criteria) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            (folder.into(), criteria.trim().into())
        }
    } else {
        ("INBOX".into(), text.into())
    };
    let folder = if folder.is_empty() {
        "INBOX".into()
    } else {
        folder
    };
    quote(&folder)?;
    let criteria = criteria
        .replace("\\n", " ")
        .replace("\\r", " ")
        .replace("\\t", " ");
    if !safe(&criteria) || criteria.len() > 32768 {
        return Err("invalid_params");
    }
    Ok((folder, criteria))
}
fn search_uids(data: &[u8]) -> Result<Vec<u32>> {
    let mut out = BTreeSet::new();
    for row in nodes(data)? {
        if row.len() >= 2 && row[0].is("*") && row[1].is("SEARCH") {
            for n in &row[2..] {
                if let Some(uid) = n.number() {
                    out.insert(uid);
                }
            }
        }
    }
    Ok(out.into_iter().collect())
}
// the similar names are distinct words
#[allow(clippy::similar_names)]
fn fetched_dates(data: &[u8]) -> Result<BTreeMap<u32, i64>> {
    let mut dates = BTreeMap::new();
    for row in nodes(data)? {
        if row.len() < 4 || !row[0].is("*") || !row[2].is("FETCH") {
            continue;
        }
        let mut uid = None;
        let mut date = None;
        for pair in row[3].list().as_chunks::<2>().0 {
            if pair[0].is("UID") {
                uid = pair[1].number();
            } else if pair[0].is("INTERNALDATE") {
                date = Some(
                    chrono::DateTime::parse_from_str(
                        pair[1].string()?.trim(),
                        "%d-%b-%Y %H:%M:%S %z",
                    )
                    .map_or(0, |date| date.timestamp_millis()),
                );
            }
        }
        if let Some(uid) = uid {
            if let Some(date) = date {
                dates.insert(uid, date);
            } else {
                // Unsolicited UID/FLAGS updates must not erase an arrival date.
                dates.entry(uid).or_insert(0);
            }
        }
    }
    Ok(dates)
}
fn page(
    found: &[u32],
    dates: &BTreeMap<u32, i64>,
    folder: &str,
    offset: usize,
    limit: usize,
    more: bool,
) -> Value {
    let mut ordered: Vec<_> = found
        .iter()
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    ordered.sort_by_key(|uid| std::cmp::Reverse((dates.get(uid).copied().unwrap_or(0), *uid)));
    let ids: Vec<_> = ordered
        .iter()
        .skip(offset)
        .take(limit)
        .map(|uid| format!("{uid}:{folder}"))
        .collect();
    let next = offset + ids.len();
    let can_continue = next < ordered.len() || more;
    json!({"ids":ids,"threadIds":[],"nextPageToken":if can_continue{next.to_string()}else{String::new()},"estimate":if more{ordered.len().max(offset+limit+1)}else{ordered.len()}})
}
/// What a folder looked like when its dates were last read: (UIDVALIDITY, UIDNEXT, EXISTS) of the SELECT answer, and the
/// arrival date of each UID. A date never changes, and the same triple means the same set of UIDs (mail only arrives
/// with a higher UIDNEXT and leaves by lowering EXISTS), so a list can skip reading 17 000 dates again.
struct FolderDates {
    state: FolderState,
    dates: BTreeMap<u32, i64>,
}
/// What SELECT says of a folder: (UIDVALIDITY, UIDNEXT, EXISTS).
type FolderState = (u64, u64, u64);
static FOLDER_DATES: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, FolderDates>>,
> = std::sync::LazyLock::new(Default::default);

/// (UIDVALIDITY, UIDNEXT, EXISTS) from a SELECT answer; None when the server leaves one out (then nothing is reused).
fn select_state(data: &[u8]) -> Option<FolderState> {
    let text = String::from_utf8_lossy(data);
    let after = |marker: &str| -> Option<u64> {
        let rest = &text[text.find(marker)? + marker.len()..];
        rest.split(|c: char| !c.is_ascii_digit())
            .next()?
            .parse()
            .ok()
    };
    let exists = text.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        match (words.next(), words.next(), words.next()) {
            (Some("*"), Some(n), Some(word)) if word.eq_ignore_ascii_case("EXISTS") => {
                n.parse().ok()
            }
            _ => None,
        }
    })?;
    Some((after("[UIDVALIDITY ")?, after("[UIDNEXT ")?, exists))
}

/// Whether a message kept on disk is still the one this id names: its folder has the UIDVALIDITY it was read with, as of
/// the last list of the folder. Blocking (reads the local index).
pub(crate) fn still_names(account: &str, id: &str, resource: &Value) -> bool {
    let Ok((_, folder)) = message_id(id) else {
        return false;
    };
    same_folder(resource, headers::known_validity(account, &folder))
}
fn same_folder(resource: &Value, known: Option<u64>) -> bool {
    resource["uidValidity"]
        .as_u64()
        .is_some_and(|kept| known == Some(kept))
}

/// Takes the dates kept on disk when this process has none for the folder yet.
async fn recall_dates(p: &Value, folder: &str, cache_key: &str, validity: u64) {
    if FOLDER_DATES
        .lock()
        .map_or(true, |cache| cache.contains_key(cache_key))
    {
        return;
    }
    let Some(account) = p["accountId"].as_str().map(str::to_owned) else {
        return;
    };
    let folder = folder.to_owned();
    if let Ok(Some((state, dates))) =
        tokio::task::spawn_blocking(move || headers::load_dates(&account, &folder, validity)).await
        && let Ok(mut cache) = FOLDER_DATES.lock()
    {
        cache
            .entry(cache_key.to_owned())
            .or_insert(FolderDates { state, dates });
    }
}
/// What a scan of one folder found.
#[derive(Default)]
struct Scan {
    found: Vec<u32>,
    /// Arrival date of every message of the folder
    dates: BTreeMap<u32, i64>,
    /// What tells two messages apart (subject, sender, recipients), for the matches the local index gave
    keys: std::collections::HashMap<u32, u64>,
}
/// The messages of the selected folder matching `criteria` (all of them when empty), with the folder's arrival dates.
/// UID order is not arrival order (notably during Proton Bridge imports).
/// No UID window is a settled newest prefix: collect dates before paging.
/// `inline`: how many missing headers this request may still read before answering.
// one linear sequence of steps; splitting it would scatter the flow
#[allow(clippy::too_many_lines)]
async fn scan(
    w: &mut Wire,
    p: &Value,
    folder: &str,
    selected: &[u8],
    criteria: &str,
    ceiling: Option<u32>,
    inline: &mut usize,
) -> Result<Scan> {
    let state = select_state(selected);
    let cache_key = format!("{}\u{0}{}", p["accountId"], folder);
    if let Some(state) = state {
        recall_dates(p, folder, &cache_key, state.0).await;
    }
    // Keep the compact, response-limited UID snapshot. Batches of snapshot
    // UIDs bound the larger date responses without walking gaps in sparse
    // UIDs or relying on sequence numbers that move when mail is expunged.
    // Same folder state as when the dates were read: nothing to ask. Same UIDVALIDITY: the dates already known stay.
    let (same, known) = match (state, FOLDER_DATES.lock().ok()) {
        (Some(state), Some(cache)) => {
            match cache.get(&cache_key).filter(|c| c.state.0 == state.0) {
                Some(c) => (c.state == state, c.dates.clone()),
                None => (false, BTreeMap::new()),
            }
        }
        _ => (false, BTreeMap::new()),
    };
    let mut snapshot: Vec<u32> = if same {
        known.keys().copied().collect()
    } else {
        fetched_dates(&command(w, "UID FETCH 1:* (UID)").await?)?
            .into_keys()
            .collect()
    };
    let unknown: Vec<u32> = snapshot
        .iter()
        .copied()
        .filter(|uid| !known.contains_key(uid))
        .collect();
    let mut dates: BTreeMap<u32, i64> = known
        .into_iter()
        .filter(|(uid, _)| snapshot.binary_search(uid).is_ok())
        .collect();
    for window in unknown.chunks(4096) {
        // Name the batch by its first and last UID, never as a list: 1795
        // four-digit UIDs make a 9 KB argument, which Stalwart refuses with
        // `BAD [PARSE] Argument exceeds maximum length of 4096 bytes` and
        // other servers answer by closing the connection. The range adds
        // no message: the batch is a contiguous slice of the sorted
        // snapshot and new mail only ever gets a higher UID, so any other
        // UID it spans was expunged or never assigned.
        let (first, last) = (window[0], window[window.len() - 1]);
        let set = if first == last {
            first.to_string()
        } else {
            format!("{first}:{last}")
        };
        let fetched =
            fetched_dates(&command(w, &format!("UID FETCH {set} (UID INTERNALDATE)")).await?)?;
        // Ignore unsolicited updates outside this batch (including arrivals
        // after the snapshot), and drop messages expunged before this fetch.
        dates.extend(
            fetched
                .into_iter()
                .filter(|(uid, _)| window.binary_search(uid).is_ok()),
        );
    }
    snapshot.retain(|uid| dates.contains_key(uid));
    if let (Some(state), Ok(mut cache)) = (state, FOLDER_DATES.lock()) {
        cache.insert(
            cache_key.clone(),
            FolderDates {
                state,
                dates: dates.clone(),
            },
        );
    }
    if let (Some(state), false, Some(account)) = (state, same, p["accountId"].as_str()) {
        // For the next process: reading 16 000 dates again takes seconds
        let (account, folder, dates) = (account.to_owned(), folder.to_owned(), dates.clone());
        let _ = tokio::task::spawn_blocking(move || {
            headers::store_dates(&account, &folder, state, &dates)
        })
        .await;
    }
    if let Some(ceiling) = ceiling {
        snapshot.retain(|uid| *uid <= ceiling);
    }
    if criteria.is_empty() {
        return Ok(Scan {
            found: snapshot,
            dates,
            ..Scan::default()
        });
    }
    // A quick header search is answered by the local index when it can (Proton Bridge scans every message).
    if let Some((validity, _, _)) = state
        && let Some(found) = headers::search(p, folder, validity, &snapshot, criteria, inline).await
    {
        return Ok(Scan {
            found: found.iter().map(|(uid, _)| *uid).collect(),
            dates,
            keys: found.into_iter().collect(),
        });
    }
    let mut matches = Vec::new();
    for window in snapshot.chunks(4096).rev() {
        let first = window[0];
        let last = *window.last().unwrap();
        matches.extend(search_uids(
            &command(w, &format!("UID SEARCH UID {first}:{last} {criteria}")).await?,
        )?);
    }
    Ok(Scan {
        found: matches,
        dates,
        ..Scan::default()
    })
}
async fn list(w: &mut Wire, p: &Value, boxes: &Mailboxes) -> Result<Value> {
    let (limit, offset) = page_bounds(p);
    if let Some(criteria) = p["query"]
        .as_str()
        .and_then(|query| query.strip_prefix("headers:"))
    {
        return list_everywhere(w, p, boxes, criteria).await;
    }
    let (folder, criteria) = query(p["query"].as_str().unwrap_or(""))?;
    let folder = resolve(boxes, &folder)?;
    let selected = command(w, &format!("SELECT {}", quote(&folder)?)).await?;
    let mut found = Vec::new();
    let mut ceiling = None;
    if let Some(token) = p["continuation"].as_str() {
        if token.len() > 128 * 1024 {
            return Err("invalid_params");
        }
        let bytes = URL_SAFE_NO_PAD
            .decode(token)
            .map_err(|_| "invalid_params")?;
        let state: Value = serde_json::from_slice(&bytes).map_err(|_| "invalid_params")?;
        if state["folder"] != folder
            || state["criteria"] != criteria
            || state["accountId"] != p["accountId"]
            || state["requestToken"] != p["requestToken"]
        {
            return Err("invalid_params");
        }
        found = state["found"]
            .as_array()
            .ok_or("invalid_params")?
            .iter()
            .map(|n| {
                n.as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .filter(|n| *n > 0)
                    .ok_or("invalid_params")
            })
            .collect::<Result<Vec<_>>>()?;
        ceiling = Some(
            state["ceiling"]
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .ok_or("invalid_params")?,
        );
    }
    let mut inline = headers::INLINE_MAX;
    let Scan {
        found: mut matches,
        dates,
        ..
    } = scan(w, p, &folder, &selected, &criteria, ceiling, &mut inline).await?;
    found.append(&mut matches);
    // Ignore continuation UIDs that were expunged since their snapshot.
    found.retain(|uid| dates.contains_key(uid));
    Ok(json!({"page":page(&found,&dates,&folder,offset,limit,false)}))
}
/// The folders a search of the whole account reads, best first: a message found in several is shown from the first one
/// (its inbox or its own folder rather than a label). Spam, the trash and the starred view are left out.
fn searched_folders(boxes: &Mailboxes) -> Vec<String> {
    let role = |folder: &Folder, role: &str| search::has_role(folder, boxes, role);
    // Where archived mail has a folder of its own, "All Mail" only repeats the others
    let archive = boxes.folders.iter().any(|f| role(f, "\\archive"));
    let mut out: Vec<(u8, String)> = boxes
        .folders
        .iter()
        .filter(|f| {
            !(role(f, "\\noselect")
                || role(f, "\\flagged")
                || search::is_excluded(f, boxes)
                || archive && role(f, "\\all"))
        })
        .map(|f| {
            let rank = if f.name.eq_ignore_ascii_case("INBOX") {
                0
            } else if role(f, "\\all") {
                4
            } else if f.name.starts_with("Labels/") {
                // Proton Bridge: labels on messages that also sit in a real folder, which can be acted on
                3
            } else if boxes.special.values().any(|n| n == &f.name) {
                1
            } else {
                2
            };
            (rank, f.name.clone())
        })
        .collect();
    out.sort();
    out.into_iter().map(|(_, name)| name).collect()
}
/// The matches of several folders (rank, what was found), as (date, rank, UID), the newest first. Alike in one folder:
/// two messages. Alike in two folders: the same one filed twice, kept from the best ranked.
fn newest_first(scans: &[(usize, Scan)]) -> Vec<(i64, usize, u32)> {
    let mut hits = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (rank, scan) in scans {
        let mut here = Vec::new();
        for uid in &scan.found {
            let Some(date) = scan.dates.get(uid).copied() else {
                continue;
            };
            if let Some(key) = scan.keys.get(uid) {
                if seen.contains(&(*key, date)) {
                    continue;
                }
                here.push((*key, date));
            }
            hits.push((date, *rank, *uid));
        }
        seen.extend(here);
    }
    hits.sort_unstable_by_key(|(date, rank, uid)| {
        (std::cmp::Reverse(*date), *rank, std::cmp::Reverse(*uid))
    });
    hits
}
/// `headers:CRITERIA`: the quick search of the whole account, folder by folder, from the local header index.
async fn list_everywhere(
    w: &mut Wire,
    p: &Value,
    boxes: &Mailboxes,
    criteria: &str,
) -> Result<Value> {
    let (limit, offset) = page_bounds(p);
    let mut inline = headers::INLINE_TOTAL;
    let folders = searched_folders(boxes);
    let mut scans = Vec::new();
    for (rank, folder) in folders.iter().enumerate() {
        // A folder the server refuses does not hide what the others hold
        let selected = match command(w, &format!("SELECT {}", quote(folder)?)).await {
            Err("imap_command_failed") => continue,
            other => other?,
        };
        if select_state(&selected).is_some_and(|state| state.2 == 0) {
            scans.push((rank, Scan::default()));
            continue;
        }
        match scan(w, p, folder, &selected, criteria, None, &mut inline).await {
            Err("imap_command_failed") => {}
            other => scans.push((rank, other?)),
        }
    }
    if scans.is_empty() && !folders.is_empty() {
        return Err("imap_command_failed");
    }
    let hits = newest_first(&scans);
    let ids: Vec<_> = hits
        .iter()
        .skip(offset)
        .take(limit)
        .map(|(_, rank, uid)| format!("{uid}:{}", folders[*rank]))
        .collect();
    let next = offset + ids.len();
    let token = if next < hits.len() {
        next.to_string()
    } else {
        String::new()
    };
    Ok(json!({"page":{"ids":ids,"threadIds":[],"nextPageToken":token,"estimate":hits.len()}}))
}
/// (messages per page, how many to skip) of a list request
fn page_bounds(p: &Value) -> (usize, usize) {
    let limit = p["limit"].as_u64().unwrap_or(25).clamp(1, 100) as usize;
    let offset = p["pageToken"]
        .as_str()
        .unwrap_or("")
        .parse::<usize>()
        .unwrap_or(0)
        .min(10_000_000);
    (limit, offset)
}
pub(crate) fn message_id(id: &str) -> Result<(u32, String)> {
    let (uid, folder) = id.split_once(':').ok_or("invalid_params")?;
    if !uid.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("invalid_params");
    }
    let uid = uid
        .parse::<u32>()
        .ok()
        .filter(|n| *n > 0)
        .ok_or("invalid_params")?;
    quote(folder)?;
    if folder.is_empty() {
        return Err("invalid_params");
    }
    Ok((uid, folder.into()))
}
fn flags_labels(flags: &[String], folder: &str, boxes: &Mailboxes) -> Vec<String> {
    let has = |flag: &str| flags.iter().any(|f| f.eq_ignore_ascii_case(flag));
    let mut labels = Vec::new();
    if !has("\\Seen") {
        labels.push("UNREAD".into());
    }
    for (flag, label) in [
        ("\\Flagged", "STARRED"),
        ("\\Draft", "DRAFT"),
        ("\\Deleted", "TRASH"),
    ] {
        if has(flag) {
            labels.push(label.into());
        }
    }
    if folder.eq_ignore_ascii_case("INBOX") {
        labels.push("INBOX".into());
    }
    for (flag, label) in [
        ("\\sent", "SENT"),
        ("\\trash", "TRASH"),
        ("\\drafts", "DRAFT"),
        ("\\junk", "SPAM"),
    ] {
        if boxes
            .special
            .get(flag)
            .is_some_and(|name| name.eq_ignore_ascii_case(folder))
            && !labels.iter().any(|id| id == label)
        {
            labels.push(label.into());
        }
    }
    labels
}
fn snippet(payload: &Value) -> String {
    if payload["mimeType"] == "text/plain" {
        return payload["body"]["data"]
            .as_str()
            .and_then(|s| URL_SAFE_NO_PAD.decode(s).ok())
            .map(|s| {
                String::from_utf8_lossy(&s)
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .chars()
                    .take(200)
                    .collect()
            })
            .unwrap_or_default();
    }
    payload["parts"]
        .as_array()
        .and_then(|parts| parts.iter().map(snippet).find(|text| !text.is_empty()))
        .unwrap_or_default()
}
// the similar names are distinct words
#[allow(clippy::similar_names)]
fn parse_messages(data: &[u8], folder: &str, full: bool, boxes: &Mailboxes) -> Result<Vec<Value>> {
    let mut result = Vec::new();
    for row in nodes(data)? {
        if row.len() < 4 || !row[0].is("*") || !row[2].is("FETCH") {
            continue;
        }
        let fields = row[3].list();
        let mut uid = None;
        let mut flags = Vec::new();
        let mut date = 0i64;
        let mut size = 0u64;
        let mut raw = None;
        let mut i = 0;
        while i + 1 < fields.len() {
            let key = &fields[i];
            let value = &fields[i + 1];
            if key.is("UID") {
                uid = value.number();
            } else if key.is("FLAGS") {
                flags = value
                    .list()
                    .iter()
                    .map(Node::string)
                    .collect::<Result<Vec<_>>>()?;
            } else if key.is("INTERNALDATE") {
                date = chrono::DateTime::parse_from_str(&value.string()?, "%d-%b-%Y %H:%M:%S %z")
                    .map_or(0, |d| d.timestamp_millis());
            } else if key.is("RFC822.SIZE") {
                size = std::str::from_utf8(value.text())
                    .ok()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
            } else if key.text().to_ascii_uppercase().starts_with(b"BODY[") {
                raw = Some(value.text());
            }
            i += 2;
        }
        let Some(uid) = uid else { continue };
        let Some(raw) = raw else { continue };
        let payload = crate::message::parse_up_to(raw, crate::message::MAX_IMAP_MESSAGE)?;
        result.push(json!({"id":format!("{uid}:{folder}"),"threadId":format!("{uid}:{folder}"),"labelIds":flags_labels(&flags,folder,boxes),"internalDate":date,"sizeEstimate":size,"snippet":if full{snippet(&payload)}else{String::new()},"payload":payload}));
    }
    Ok(result)
}
/// Where the page asked for starts: 0, or what the continuation of the same request says.
fn page_offset(p: &Value, len: usize) -> Result<usize> {
    if let Some(token) = p["continuation"].as_str() {
        if token.len() > 65536 {
            return Err("invalid_params");
        }
        let cursor: Value = serde_json::from_slice(
            &URL_SAFE_NO_PAD
                .decode(token)
                .map_err(|_| "invalid_params")?,
        )
        .map_err(|_| "invalid_params")?;
        if cursor["accountId"] != p["accountId"]
            || cursor["requestToken"] != p["requestToken"]
            || cursor["ids"] != p["ids"]
        {
            return Err("invalid_params");
        }
        cursor["offset"]
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .filter(|n| *n <= len)
            .ok_or("invalid_params")
    } else {
        Ok(0)
    }
}
async fn messages(p: &Value) -> Result<Value> {
    use futures_util::StreamExt;
    let ids = p["ids"].as_array().ok_or("invalid_params")?;
    if ids.len() > 500 {
        return Err("invalid_params");
    }
    let ids = ids
        .iter()
        .map(|id| id.as_str().ok_or("invalid_params"))
        .collect::<Result<Vec<_>>>()?;
    let original_ids = ids.clone();
    let offset = page_offset(p, ids.len())?;
    let end = if p["progressive"] == true {
        (offset + 10).min(ids.len())
    } else {
        ids.len()
    };
    let ids = ids[offset..end].to_vec();
    let mut groups: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    for id in &ids {
        let (uid, folder) = message_id(id)?;
        groups.entry(folder).or_default().push(uid);
    }
    let full = p["full"] == true;
    let futures = groups.into_iter().map(|(folder, uids)| async move {
        let (mut w, key) = acquire(p).await?;
        let boxes = mailboxes(&mut w, p).await?;
        let selected = command(&mut w, &format!("SELECT {}", quote(&folder)?)).await?;
        let validity = select_state(&selected).map(|state| state.0);
        let set = uids
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let section = if full {
            ""
        } else {
            "HEADER.FIELDS (FROM TO CC SUBJECT DATE MESSAGE-ID REPLY-TO LIST-UNSUBSCRIBE CONTENT-TYPE)"
        };
        let data = command(
            &mut w,
            &format!("UID FETCH {set} (UID FLAGS INTERNALDATE RFC822.SIZE BODY.PEEK[{section}])"),
        )
        .await?;
        release(w, key).await;
        tokio::task::spawn_blocking(move || {
            let mut messages = parse_messages(&data, &folder, full, &boxes)?;
            // Kept with the message: a UID names the same message only as long as this number stays
            if let Some(validity) = validity {
                for message in &mut messages {
                    message["uidValidity"] = json!(validity);
                }
            }
            Ok::<_, &'static str>(messages)
        })
        .await
        .map_err(|_| "worker_failed")?
    });
    let mut results = futures_util::stream::iter(futures).buffer_unordered(4);
    let mut found = BTreeMap::new();
    let mut error = None;
    while let Some(result) = results.next().await {
        match result {
            Ok(messages) => {
                for message in messages {
                    found.insert(message["id"].as_str().unwrap_or("").to_owned(), message);
                }
            }
            Err(e) => {
                error.get_or_insert(e);
            }
        }
    }
    let ordered: Vec<_> = ids.iter().filter_map(|id| found.remove(*id)).collect();
    let continuation = if end < original_ids.len() && error.is_none() {
        Some(URL_SAFE_NO_PAD.encode(serde_json::to_vec(&json!({"accountId":p["accountId"],"requestToken":p["requestToken"],"ids":p["ids"],"offset":end})).map_err(|_|"invalid_params")?))
    } else {
        None
    };
    Ok(json!({"messages":ordered,"warning":error,"continuation":continuation}))
}
fn status(data: &[u8]) -> Result<(u64, u64)> {
    for row in nodes(data)? {
        if row.len() >= 4 && row[0].is("*") && row[1].is("STATUS") {
            let fields = row[3].list();
            let mut count = None;
            let mut unseen = None;
            for pair in fields.as_chunks::<2>().0 {
                let n = std::str::from_utf8(pair[1].text())
                    .ok()
                    .and_then(|s| s.parse::<u64>().ok());
                if pair[0].is("MESSAGES") {
                    count = n;
                } else if pair[0].is("UNSEEN") {
                    unseen = n;
                }
            }
            return Ok((
                count.ok_or("imap_invalid_response")?,
                unseen.ok_or("imap_invalid_response")?,
            ));
        }
    }
    Err("imap_invalid_response")
}
pub(super) fn validate(method: &str, p: &Value) -> Result<()> {
    match method {
        "imap.list" | "imap.listContinue" => {
            query(p["query"].as_str().unwrap_or(""))?;
        }
        "imap.count" => {
            quote(string(p, "labelId")?)?;
        }
        "imap.messages" => {
            let ids = p["ids"].as_array().ok_or("invalid_params")?;
            if ids.len() > 500 {
                return Err("invalid_params");
            }
            for id in ids {
                message_id(id.as_str().ok_or("invalid_params")?)?;
            }
        }
        "imap.attachment" => {
            message_id(string(p, "messageId")?)?;
            string(p, "attachmentId")?;
        }
        _ => {}
    }
    Ok(())
}
pub(super) async fn call(method: &str, p: &Value) -> Result<Value> {
    if matches!(method, "imap.list" | "imap.listContinue")
        && p["query"].as_str().unwrap_or("").starts_with("search:")
    {
        return search::call(p).await;
    }
    if method == "imap.attachment" {
        fn part<'a>(payload: &'a Value, id: &str) -> Option<&'a str> {
            if payload["body"]["attachmentId"] == id {
                return payload["body"]["data"].as_str();
            }
            payload["parts"]
                .as_array()?
                .iter()
                .find_map(|p| part(p, id))
        }
        let mut request = p.clone();
        request["ids"] = json!([string(p, "messageId")?]);
        request["full"] = json!(true);
        request["progressive"] = json!(false);
        let data = messages(&request).await?;
        let message = data["messages"]
            .as_array()
            .and_then(|v| v.first())
            .ok_or("imap_message_missing")?;
        return Ok(
            json!({"data":part(&message["payload"],string(p,"attachmentId")?).ok_or("imap_attachment_missing")?}),
        );
    }
    if method == "imap.messages" {
        return messages(p).await;
    }
    // Refuse malformed query/folder input before any credential-bearing socket.
    if matches!(method, "imap.list" | "imap.listContinue") {
        query(p["query"].as_str().unwrap_or(""))?;
    }
    if method == "imap.count" {
        quote(string(p, "labelId")?)?;
    }
    let (mut w, key) = acquire(p).await?;
    let boxes = mailboxes(&mut w, p).await?;
    let outcome: Result<Value> = async {
        Ok(match method {
            "imap.folders" => folders_value(&boxes),
            "imap.list" | "imap.listContinue" => list(&mut w, p, &boxes).await?,
            "imap.count" => {
                let id = string(p, "labelId")?;
                let folder = resolve(&boxes, id)?;
                let data = command(
                    &mut w,
                    &format!("STATUS {} (MESSAGES UNSEEN)", quote(&folder)?),
                )
                .await?;
                let (total, unread) = status(&data)?;
                json!({"id":id,"unread":unread,"total":total,"threadsUnread":unread})
            }
            _ => return Err("method_not_found"),
        })
    }
    .await;
    let result = match outcome {
        Ok(result) => result,
        // A tagged NO/BAD (a folder that cannot be selected or counted) ends the reply read to its last line: the
        // conversation is still in step, so the connection goes back to the pool instead of being dropped and
        // logged in again by the next call. Any other error (timeout, closed socket, parse) leaves it unknown.
        Err("imap_command_failed") => {
            release(w, key).await;
            return Err("imap_command_failed");
        }
        Err(e) => return Err(e),
    };
    if result["warning"]
        .as_str()
        .is_some_and(|warning| !warning.is_empty())
    {
        return Ok(result);
    }
    release(w, key).await;
    Ok(result)
}
#[cfg(test)]
mod tests;
