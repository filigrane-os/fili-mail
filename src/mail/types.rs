use crate::mail::resolve_account;
use serde_json::{Map, Value, json};
use std::path::PathBuf;

const MAX_ID: usize = 8192;
const MAX_QUERY: usize = 32 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Provider {
    Gmail,
    Outlook,
    Hey,
    Jmap,
    Imap,
    M365,
}

impl Provider {
    pub fn id(self) -> &'static str {
        match self {
            Self::Gmail => "gmail",
            Self::Outlook => "outlook",
            Self::Hey => "hey",
            Self::Jmap => "jmap",
            Self::Imap => "imap",
            Self::M365 => "m365",
        }
    }
}

impl TryFrom<&str> for Provider {
    type Error = &'static str;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "gmail" => Ok(Self::Gmail),
            "outlook" => Ok(Self::Outlook),
            "hey" => Ok(Self::Hey),
            "jmap" => Ok(Self::Jmap),
            "imap" => Ok(Self::Imap),
            "m365" => Ok(Self::M365),
            _ => Err("mail_provider_unknown"),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mailbox {
    Inbox,
    Unread,
    Starred,
    Sent,
    Drafts,
    Archive,
    Spam,
    Trash,
}

impl TryFrom<&str> for Mailbox {
    type Error = &'static str;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "inbox" => Ok(Self::Inbox),
            "unread" => Ok(Self::Unread),
            "starred" => Ok(Self::Starred),
            "sent" => Ok(Self::Sent),
            "drafts" => Ok(Self::Drafts),
            "archive" => Ok(Self::Archive),
            "spam" => Ok(Self::Spam),
            "trash" => Ok(Self::Trash),
            _ => Err("mail_mailbox_unknown"),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mark {
    Read,
    Unread,
    Star,
    Unstar,
}

impl TryFrom<&str> for Mark {
    type Error = &'static str;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "read" => Ok(Self::Read),
            "unread" => Ok(Self::Unread),
            "star" => Ok(Self::Star),
            "unstar" => Ok(Self::Unstar),
            _ => Err("mail_mark_unknown"),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Account {
    pub id: String,
    pub provider: Provider,
}

pub struct ListRequest {
    pub account: Account,
    pub mailbox: Mailbox,
    pub query: String,
    pub limit: u16,
    pub page_token: String,
    /// IMAP: a folder of the account to list instead of the mailbox (empty: the mailbox)
    pub folder: String,
}

pub struct ReadRequest {
    pub account: Account,
    pub id: String,
    /// Optional {"allowRemoteImages": bool, "remoteImageData": {url: data URI}, "layout": bool} for the reader (Null:
    /// no remote image); layout keeps the sanitized HTML whole (tables, style sheets) for a real layout engine
    pub images: Value,
}

pub struct ActRequest {
    pub account: Account,
    pub operation: String,
    pub ids: Vec<String>,
    pub execute: bool,
}

pub struct AttachmentInput {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
}

pub struct SendRequest {
    pub account: Account,
    pub from: String,
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub bcc: Vec<String>,
    pub subject: String,
    pub body: String,
    /// HTML version of the body (empty: plain text only); `body` is then its text alternative
    pub html: String,
    pub attachments: Vec<AttachmentInput>,
    /// Pictures the HTML shows, each under its Content-ID (`cid:` in `html`)
    pub inline: Vec<(String, AttachmentInput)>,
    pub execute: bool,
    pub send_id: Option<String>,
    /// Server draft of this message, removed once it is delivered (empty: none)
    pub draft_id: String,
    /// Message-ID being answered and the thread's References (both empty for a new message)
    pub in_reply_to: String,
    pub references: String,
}

fn params_object<'a>(
    value: &'a Value,
    fields: &[&str],
) -> Result<&'a Map<String, Value>, &'static str> {
    let object = value.as_object().ok_or("invalid_params")?;
    if object.keys().any(|key| !fields.contains(&key.as_str())) {
        return Err("invalid_params");
    }
    Ok(object)
}

fn optional_string(
    object: &Map<String, Value>,
    field: &str,
    default: &str,
) -> Result<String, &'static str> {
    match object.get(field) {
        Some(value) => value.as_str().map(str::to_owned).ok_or("invalid_params"),
        None => Ok(default.to_owned()),
    }
}

fn account(object: &Map<String, Value>) -> Result<Account, &'static str> {
    let wanted = optional_string(object, "account", "")?;
    if wanted.len() > MAX_ID || wanted.chars().any(char::is_control) {
        return Err("invalid_params");
    }
    resolve_account(&wanted)
}

pub(crate) fn opaque_id(value: &str) -> Result<String, &'static str> {
    if value.is_empty()
        || value.len() > MAX_ID
        || value.chars().any(|character| {
            character.is_control()
                || matches!(
                    character,
                    '\u{061c}'
                        | '\u{200e}'
                        | '\u{200f}'
                        | '\u{202a}'..='\u{202e}'
                        | '\u{2066}'..='\u{2069}'
                )
        })
    {
        return Err("invalid_params");
    }
    Ok(value.to_owned())
}

fn ids(object: &Map<String, Value>) -> Result<Vec<String>, &'static str> {
    let values = object
        .get("ids")
        .and_then(Value::as_array)
        .ok_or("invalid_params")?;
    if values.is_empty() || values.len() > 1000 {
        return Err("invalid_params");
    }
    values
        .iter()
        .map(|value| value.as_str().ok_or("invalid_params").and_then(opaque_id))
        .collect()
}

fn addresses(object: &Map<String, Value>, field: &str) -> Result<Vec<String>, &'static str> {
    let Some(values) = object.get(field) else {
        return Ok(Vec::new());
    };
    values
        .as_array()
        .ok_or("invalid_params")?
        .iter()
        .map(|value| {
            let value = value.as_str().ok_or("invalid_params")?;
            if value.chars().any(char::is_control) {
                return Err("invalid_params");
            }
            Ok(value.to_owned())
        })
        .collect()
}

fn execute(object: &Map<String, Value>) -> Result<bool, &'static str> {
    match object.get("execute") {
        Some(value) => value.as_bool().ok_or("invalid_params"),
        None => Ok(false),
    }
}

impl TryFrom<&Value> for ListRequest {
    type Error = &'static str;

    fn try_from(value: &Value) -> Result<Self, Self::Error> {
        let object = params_object(
            value,
            &[
                "account",
                "mailbox",
                "query",
                "limit",
                "pageToken",
                "folder",
            ],
        )?;
        let mailbox = Mailbox::try_from(optional_string(object, "mailbox", "inbox")?.as_str())?;
        let query = optional_string(object, "query", "")?;
        let page_token = optional_string(object, "pageToken", "")?;
        let folder = optional_string(object, "folder", "")?;
        if query.len() > MAX_QUERY
            || page_token.len() > MAX_QUERY
            || query.chars().any(char::is_control)
            || page_token.chars().any(char::is_control)
            || folder.len() > 1024
            || folder.chars().any(char::is_control)
        {
            return Err("invalid_params");
        }
        let limit = match object.get("limit") {
            Some(value) => value.as_u64().and_then(|value| u16::try_from(value).ok()),
            None => Some(25),
        }
        .filter(|limit| (1..=100).contains(limit))
        .ok_or("invalid_params")?;
        Ok(Self {
            account: account(object)?,
            mailbox,
            query,
            limit,
            page_token,
            folder,
        })
    }
}

impl TryFrom<&Value> for ReadRequest {
    type Error = &'static str;

    fn try_from(value: &Value) -> Result<Self, Self::Error> {
        let object = params_object(
            value,
            &[
                "account",
                "id",
                "allowRemoteImages",
                "remoteImageData",
                "layout",
                "cached",
            ],
        )?;
        let id = object
            .get("id")
            .and_then(Value::as_str)
            .ok_or("invalid_params")?;
        let data = object
            .get("remoteImageData")
            .cloned()
            .unwrap_or_else(|| json!({}));
        if !data.is_object()
            || object
                .get("allowRemoteImages")
                .is_some_and(|v| !v.is_boolean())
            || object.get("layout").is_some_and(|v| !v.is_boolean())
            || object.get("cached").is_some_and(|v| !v.is_boolean())
        {
            return Err("invalid_params");
        }
        Ok(Self {
            account: account(object)?,
            id: opaque_id(id)?,
            images: json!({"allowRemoteImages":object.get("allowRemoteImages").unwrap_or(&json!(false)),"remoteImageData":data,"layout":object.get("layout").unwrap_or(&json!(false)),"cached":object.get("cached").unwrap_or(&json!(false))}),
        })
    }
}

impl TryFrom<&Value> for ActRequest {
    type Error = &'static str;

    fn try_from(value: &Value) -> Result<Self, Self::Error> {
        let object = params_object(value, &["account", "operation", "ids", "execute"])?;
        let operation = object
            .get("operation")
            .and_then(Value::as_str)
            .filter(|value| {
                matches!(
                    *value,
                    "read" | "unread" | "star" | "unstar" | "archive" | "trash" | "spam"
                )
            })
            .ok_or("invalid_params")?;
        Ok(Self {
            account: account(object)?,
            operation: operation.to_owned(),
            ids: ids(object)?,
            execute: execute(object)?,
        })
    }
}

fn attachment_input(object: &Map<String, Value>) -> Result<AttachmentInput, &'static str> {
    let text = |key: &str| {
        object
            .get(key)
            .and_then(Value::as_str)
            .ok_or("invalid_params")
    };
    Ok(AttachmentInput {
        path: PathBuf::from(text("path")?),
        name: text("name")?.to_owned(),
        size: object
            .get("size")
            .and_then(Value::as_u64)
            .ok_or("invalid_params")?,
    })
}

impl TryFrom<&Value> for SendRequest {
    type Error = &'static str;

    fn try_from(value: &Value) -> Result<Self, Self::Error> {
        let object = params_object(
            value,
            &[
                "account",
                "from",
                "to",
                "cc",
                "bcc",
                "subject",
                "body",
                "html",
                "attachments",
                "inline",
                "execute",
                "sendId",
                "draftId",
                "inReplyTo",
                "references",
            ],
        )?;
        let from = optional_string(object, "from", "")?;
        let subject = optional_string(object, "subject", "")?;
        if from.chars().any(char::is_control) || subject.chars().any(char::is_control) {
            return Err("invalid_params");
        }
        let attachments = match object.get("attachments") {
            Some(values) => values
                .as_array()
                .ok_or("invalid_params")?
                .iter()
                .map(|value| attachment_input(params_object(value, &["path", "name", "size"])?))
                .collect::<Result<Vec<_>, _>>()?,
            None => Vec::new(),
        };
        let inline = match object.get("inline") {
            Some(values) => values
                .as_array()
                .ok_or("invalid_params")?
                .iter()
                .map(|value| {
                    let object = params_object(value, &["cid", "path", "name", "size"])?;
                    let cid = object
                        .get("cid")
                        .and_then(Value::as_str)
                        .ok_or("invalid_params")?;
                    Ok((cid.to_owned(), attachment_input(object)?))
                })
                .collect::<Result<Vec<_>, &'static str>>()?,
            None => Vec::new(),
        };
        Ok(Self {
            account: account(object)?,
            from,
            to: addresses(object, "to")?,
            cc: addresses(object, "cc")?,
            bcc: addresses(object, "bcc")?,
            subject,
            body: optional_string(object, "body", "")?,
            html: optional_string(object, "html", "")?,
            attachments,
            inline,
            execute: execute(object)?,
            in_reply_to: optional_string(object, "inReplyTo", "")?,
            references: optional_string(object, "references", "")?,
            draft_id: optional_string(object, "draftId", "")?,
            send_id: object
                .get("sendId")
                .map(|value| {
                    let value = value.as_str().ok_or("invalid_params")?;
                    if value.len() > 1024 {
                        return Err("invalid_params");
                    }
                    opaque_id(value)
                })
                .transpose()?,
        })
    }
}
