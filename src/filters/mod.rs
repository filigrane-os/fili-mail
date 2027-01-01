//! Filters: rules that sort the inbox (or a folder), at once or some time after a message arrives or is read.
//! One implementation for the daemon, the window, the command line and the assistant, through `filters.*` methods.
//! Filters only move, label and mark: they never send, forward or delete for good.
pub mod engine;
pub mod model;
pub mod run;

use crate::backend::Session;
use model::Filter;
use serde_json::{Value, json};
use std::{future::Future, path::Path, pin::Pin};

/// How far into an inbox a pass or a preview looks when nothing says otherwise
pub const DEPTH: usize = 500;
/// The pass that follows an edit of the filters looks further back: a filter may be meant for the old mail
pub const DEPTH_EDITED: usize = 2000;

/// Replace a file atomically, readable by its owner only (addresses and subjects end up in these).
fn write_private(path: &Path, text: &str) -> Result<(), &'static str> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let dir = path.parent().ok_or("filter_write_failed")?;
    std::fs::create_dir_all(dir).map_err(|_| "filter_write_failed")?;
    let temporary = path.with_extension(format!("tmp{}", std::process::id()));
    let written = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .mode(0o600)
        .open(&temporary)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .and_then(|()| std::fs::rename(&temporary, path));
    written.map_err(|_| "filter_write_failed")
}

fn find<'a>(filters: &'a [Filter], id: &str) -> Result<&'a Filter, &'static str> {
    filters.iter().find(|f| f.id == id).ok_or("filter_unknown")
}

fn given(params: &Value) -> Result<Filter, &'static str> {
    let filter: Filter =
        serde_json::from_value(params["filter"].clone()).map_err(|_| "filter_invalid")?;
    filter.validate()?;
    Ok(filter)
}

/// Add the filter, or replace the one with its id.
fn upsert(filters: &mut Vec<Filter>, mut filter: Filter) -> Result<Filter, &'static str> {
    if filter.id.is_empty() {
        let mut n = filters.len() + 1;
        while filters.iter().any(|f| f.id == format!("f{n}")) {
            n += 1;
        }
        filter.id = format!("f{n}");
        if filters.len() >= model::MAX_FILTERS {
            return Err("filter_too_many");
        }
        filters.push(filter.clone());
    } else {
        let old = filters
            .iter_mut()
            .find(|f| f.id == filter.id)
            .ok_or("filter_unknown")?;
        *old = filter.clone();
    }
    Ok(filter)
}

/// Every folder the filter names must exist on every account it covers (or be created, when asked to).
async fn check_folders(
    session: &Session,
    filter: &Filter,
    create: bool,
) -> Result<(), &'static str> {
    let actions: Vec<_> = filter.actions.iter().filter(|a| a.needs_folder()).collect();
    if actions.is_empty() && filter.folder.is_empty() {
        return Ok(());
    }
    for account in run::accounts()
        .await?
        .iter()
        .filter(|a| filter.applies_to(&a.id))
    {
        // The watched folder is never created: a mistyped one would be watched empty for ever
        if !filter.folder.is_empty() {
            if !matches!(account.provider.as_str(), "imap" | "outlook") {
                return Err("filter_unsupported");
            }
            if run::find_folder(
                &run::folders(session, account).await?,
                &filter.folder,
                false,
            )
            .is_none()
            {
                return Err("filter_folder_unknown");
            }
        }
        for action in &actions {
            let label = action.kind != "move";
            let imap = matches!(account.provider.as_str(), "imap" | "outlook");
            if imap && action.kind == "unlabel" {
                return Err("filter_unsupported");
            }
            if create && action.kind != "unlabel" {
                run::create_folder(session, account, action.to.trim(), label).await?;
            } else if run::find_folder(&run::folders(session, account).await?, &action.to, label)
                .is_none()
            {
                return Err("filter_folder_unknown");
            }
        }
    }
    Ok(())
}

pub fn call<'a>(
    session: &'a Session,
    method: &'a str,
    params: &'a Value,
) -> Pin<Box<dyn Future<Output = Result<Value, &'static str>> + Send + 'a>> {
    Box::pin(async move {
        let path = model::path();
        let account = params["account"].as_str().filter(|a| !a.is_empty());
        let depth = params["depth"]
            .as_u64()
            .map_or(DEPTH, |d| d.clamp(1, 2000) as usize);
        let id = params["id"].as_str().unwrap_or("");
        match method {
            "filters.list" => Ok(json!({"filters":model::load_from(&path)?,"path":path})),
            "filters.save" => {
                let filter = given(params)?;
                check_folders(session, &filter, params["createMissing"] == true).await?;
                let mut filters = model::load_from(&path)?;
                let filter = upsert(&mut filters, filter)?;
                model::save_to(&path, &filters)?;
                Ok(json!({"filter":filter}))
            }
            "filters.remove" | "filters.enable" => {
                let mut filters = model::load_from(&path)?;
                let at = filters
                    .iter()
                    .position(|f| f.id == id)
                    .ok_or("filter_unknown")?;
                if method == "filters.remove" {
                    filters.remove(at);
                } else {
                    filters[at].enabled = params["enabled"] == true;
                }
                model::save_to(&path, &filters)?;
                Ok(json!({"id":id}))
            }
            "filters.preview" => {
                let filter = if params["filter"].is_object() {
                    given(params)?
                } else {
                    find(&model::load_from(&path)?, id)?.clone()
                };
                run::preview(session, &filter, account, depth).await
            }
            "filters.run" => {
                let execute = params["execute"] == true;
                Ok(run::pass(session, account, depth, execute)
                    .await?
                    .value(execute))
            }
            "filters.folders" => {
                let wanted = account.ok_or("invalid_params")?;
                let found = run::accounts().await?;
                let account = found
                    .iter()
                    .find(|a| a.id == wanted)
                    .ok_or("mail_account_unknown")?;
                Ok(json!({"folders":run::folders(session, account).await?}))
            }
            "filters.log" => Ok(
                json!({"entries":run::read_journal(params["limit"].as_u64().unwrap_or(50).min(500) as usize)}),
            ),
            _ => Err("unknown_method"),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_numbers_new_filters_and_replaces_known_ones() {
        let base = model::parse("[[filter]]\nname='a'\n[[filter.when]]\nfield='subject'\nvalue='x'\n[[filter.actions]]\ndo='star'\n").unwrap().remove(0);
        let mut filters = Vec::new();
        assert_eq!(upsert(&mut filters, base.clone()).unwrap().id, "f1");
        assert_eq!(upsert(&mut filters, base.clone()).unwrap().id, "f2");
        let renamed = Filter {
            id: "f1".into(),
            name: "b".into(),
            ..base.clone()
        };
        upsert(&mut filters, renamed).unwrap();
        assert_eq!((filters.len(), filters[0].name.as_str()), (2, "b"));
        assert_eq!(
            upsert(
                &mut filters,
                Filter {
                    id: "zz".into(),
                    ..base
                }
            ),
            Err("filter_unknown")
        );
    }

    #[test]
    fn the_file_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir =
            std::env::temp_dir().join(format!("fili-mail-filters-test-{}", std::process::id()));
        let path = dir.join("f.toml");
        write_private(&path, "x").unwrap();
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
