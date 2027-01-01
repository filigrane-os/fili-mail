//! `fili-mail filters`: the same rules as the window, in JSON, for scripts and for the assistant.
use crate::backend::Session;
use clap::Subcommand;
use serde_json::{Value, json};
use std::io::Read;

#[derive(Subcommand)]
pub(super) enum Filters {
    /// Every filter, in the order they are tried
    List,
    /// Print what a filter is made of (fields, operators, actions, an example)
    Schema,
    /// The folders and labels of an account
    Folders {
        #[arg(long, value_name = "ID")]
        account: String,
    },
    /// The messages a filter is about: a saved one by id, or the JSON of one on stdin
    Preview {
        id: Option<String>,
        #[arg(long, value_name = "ID")]
        account: Option<String>,
    },
    /// Save the filter given as JSON on stdin (with an "id": replace that one)
    Add {
        #[arg(long)]
        execute: bool,
        /// Create the folders and labels the filter names where they do not exist
        #[arg(long)]
        create_missing: bool,
    },
    /// Delete a filter
    Remove {
        id: String,
        #[arg(long)]
        execute: bool,
    },
    /// Turn a filter on
    Enable {
        id: String,
        #[arg(long)]
        execute: bool,
    },
    /// Turn a filter off
    Disable {
        id: String,
        #[arg(long)]
        execute: bool,
    },
    /// Apply the filters now (the daemon also does it by itself)
    Run {
        #[arg(long, value_name = "ID")]
        account: Option<String>,
        #[arg(long)]
        execute: bool,
    },
    /// What the filters did, newest first
    Log {
        #[arg(long, default_value_t = 50)]
        limit: u16,
    },
}

const SCHEMA: &str = r#"{
  "name": "Newsletters, a week after reading",
  "enabled": true,
  "accounts": [],
  "folder": "",
  "match": "all",
  "delay": "7d",
  "after": "read",
  "existing": false,
  "stop": false,
  "when": [{"field": "from", "op": "domain", "value": "news.example.org"}],
  "unless": [{"field": "subject", "op": "contains", "value": "invoice"}],
  "actions": [{"do": "move", "to": "Newsletters"}]
}"#;

fn schema() -> Value {
    json!({
        "example": serde_json::from_str::<Value>(SCHEMA).unwrap_or_default(),
        "accounts": "account ids; empty: all",
        "folder": "the folder whose messages are sorted; empty: the inbox (IMAP accounts only)",
        "match": ["all", "any"],
        "delay": "empty (at once) or a number followed by m, h, d or w",
        "after": {"arrival": "the delay starts when the message arrives", "read": "the delay starts when the message is first seen read"},
        "fields": crate::filters::model::FIELDS,
        "operators": {
            "text fields": ["contains", "is", "starts", "ends", "matches (regular expression)"],
            "from/to/cc/recipient": ["domain (and its subdomains)"],
            "size": ["larger", "smaller", "value like 500KB or 5MB"],
            "attachment/unread/starred": ["is with true or false"]
        },
        "actions": crate::filters::model::ACTIONS,
        "to": "folder or label name, for move, label and unlabel only",
        "limits": "one source per filter (the inbox or a folder); at most one of move, archive, trash, spam; filters never send, forward or delete for good"
    })
}

fn given() -> Result<Value, &'static str> {
    let mut text = String::new();
    std::io::stdin()
        .take(64 * 1024)
        .read_to_string(&mut text)
        .map_err(|_| "invalid_params")?;
    serde_json::from_str(&text).map_err(|_| "filter_invalid")
}

impl Filters {
    pub(super) fn run(
        self,
        session: &Session,
        runtime: &tokio::runtime::Runtime,
    ) -> Result<Value, &'static str> {
        let call =
            |method: &str, params: Value| runtime.block_on(session.dispatch(method, &params));
        // A change that is only described, as for the mail actions
        let preview = |change: Value| Ok(json!({"executed":false,"preview":change}));
        match self {
            Filters::List => call("filters.list", json!({})),
            Filters::Schema => Ok(schema()),
            Filters::Folders { account } => call("filters.folders", json!({"account":account})),
            Filters::Preview {
                id: Some(id),
                account,
            } => call("filters.preview", json!({"id":id,"account":account})),
            Filters::Preview { id: None, account } => call(
                "filters.preview",
                json!({"filter":given()?,"account":account}),
            ),
            Filters::Add {
                execute,
                create_missing,
            } => {
                let filter = given()?;
                if execute {
                    return call(
                        "filters.save",
                        json!({"filter":filter,"createMissing":create_missing}),
                    );
                }
                let parsed: crate::filters::model::Filter =
                    serde_json::from_value(filter.clone()).map_err(|_| "filter_invalid")?;
                parsed.validate()?;
                preview(filter)
            }
            Filters::Remove { id, execute: true } => call("filters.remove", json!({"id":id})),
            Filters::Enable { id, execute: true } => {
                call("filters.enable", json!({"id":id,"enabled":true}))
            }
            Filters::Disable { id, execute: true } => {
                call("filters.enable", json!({"id":id,"enabled":false}))
            }
            Filters::Remove { id, .. } => preview(json!({"remove":id})),
            Filters::Enable { id, .. } => preview(json!({"enable":id})),
            Filters::Disable { id, .. } => preview(json!({"disable":id})),
            Filters::Run { account, execute } => {
                call("filters.run", json!({"account":account,"execute":execute}))
            }
            Filters::Log { limit } => call("filters.log", json!({"limit":limit})),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_example_of_the_schema_is_a_valid_filter() {
        let filter: crate::filters::model::Filter = serde_json::from_str(SCHEMA).unwrap();
        assert_eq!(filter.validate(), Ok(()));
    }
}
