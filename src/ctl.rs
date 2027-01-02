//! Control of an open window: `fili-mail ctl [--pid PID] action NAME` runs a menu command in it.
//! The fili-bar menu (appmenu/fili-mail.json) calls this instead of simulating key presses.
//! One socket per window process: $XDG_RUNTIME_DIR/fili-mail/<pid>.sock, one command per connection
//! ("action<TAB>NAME"), answered by a JSON line {"ok":true} or {"ok":false,"error":"..."}.
// The window side (serve, focus, compose) is only called by the window build
#![cfg_attr(not(feature = "gui"), allow(dead_code))]
use std::{
    fs,
    io::{Read, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::{Path, PathBuf},
    time::Duration,
};

/// The commands of the window (menu entries); the interface runs them by name.
pub const ACTIONS: &[&str] = &[
    "new-message",
    "next-message",
    "previous-message",
    "reply",
    "reply-all",
    "forward",
    "refresh",
    "archive",
    "trash",
    "spam",
    "star",
    "unstar",
    "read",
    "unread",
    "add-account",
    "about",
    "close",
    "inbox",
    "all-inboxes",
    "all-unread",
    "unread-box",
    "starred",
    "sent",
    "drafts",
    "archive-box",
    "spam-box",
    "trash-box",
    "empty-trash",
    "window-actions",
    "toggle-window-buttons",
    "toggle-category-tabs",
    "toggle-header",
    "toggle-sidebar",
    "toggle-footer",
    "shortcuts",
    "copy",
    "select-all",
    "undo-send",
    "send-now",
    "load-pictures",
    "add-to-agenda",
    "print",
    "print-conversation",
    "copy-message-link",
    "add-to-note",
    "debug",
    "attention",
    "attention-clear",
    "filters",
    "split-right",
    "split-down",
    "close-pane",
    "zoom-pane",
    "pane-left",
    "pane-right",
    "pane-up",
    "pane-down",
];

fn dir() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("fili-mail");
    fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

fn answer(request: &str) -> (String, Option<String>) {
    let (verb, name) = request
        .trim()
        .split_once('\t')
        .unwrap_or((request.trim(), ""));
    if verb == "mailto" && fili_mail::window_parts::is_mailto(name) {
        // The interface parses the link and opens a new message with it
        ("{\"ok\":true}".into(), Some(name.to_owned()))
    } else if verb == "compose" && compose_ok(name) {
        // A new message with files attached (fili-mail --attach): the interface opens it
        ("{\"ok\":true}".into(), Some(name.to_owned()))
    } else if verb == "open" && fili_mail::message_link::parse(name).is_some()
        || verb == "action" && ACTIONS.contains(&name)
    {
        ("{\"ok\":true}".into(), Some(name.to_owned()))
    } else if verb == "action" {
        (
            format!(
                "{{\"ok\":false,\"error\":\"unknown action: {}\"}}",
                name.replace(['"', '\\'], "")
            ),
            None,
        )
    } else {
        ("{\"ok\":false,\"error\":\"unknown command\"}".into(), None)
    }
}

/// `compose:{"mailto": "...", "files": [...]}` with only existing regular files
fn compose_ok(command: &str) -> bool {
    let Some(v) = command
        .strip_prefix("compose:")
        .and_then(|j| serde_json::from_str::<serde_json::Value>(j).ok())
    else {
        return false;
    };
    let mailto = v["mailto"].as_str().unwrap_or("");
    let files = v["files"].as_array();
    (mailto.is_empty() || fili_mail::window_parts::is_mailto(mailto))
        && files.is_some_and(|f| {
            f.iter().all(|p| {
                p.as_str()
                    .is_some_and(|p| fili_mail::window_parts::attachable(Path::new(p)))
            })
        })
}

/// Listen for commands in a thread (asleep on accept); `on_action` gets each valid action name.
pub fn serve(on_action: impl Fn(String) + Send + 'static) {
    let Some(dir) = dir() else { return };
    // Sockets of windows that are gone are never removed by their owner: sweep them (a reused pid must not match one)
    for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
        let path = e.path();
        if path.extension().is_some_and(|x| x == "sock")
            && !alive(&path.file_stem().unwrap_or_default().to_string_lossy())
        {
            let _ = fs::remove_file(path);
        }
    }
    let sock = dir.join(format!("{}.sock", std::process::id()));
    let _ = fs::remove_file(&sock);
    let Ok(listener) = UnixListener::bind(&sock) else {
        return;
    };
    let _ = fs::set_permissions(&sock, std::os::unix::fs::PermissionsExt::from_mode(0o600));
    std::thread::spawn(move || {
        for mut c in listener.incoming().flatten() {
            let _ = c.set_read_timeout(Some(Duration::from_secs(2)));
            let mut text = String::new();
            let _ = (&mut c).take(65536).read_to_string(&mut text);
            let (reply, action) = answer(&text);
            if let Some(name) = action {
                on_action(name);
            }
            let _ = c.write_all(format!("{reply}\n").as_bytes());
        }
    });
}

fn alive(pid: &str) -> bool {
    Path::new(&format!("/proc/{pid}")).is_dir()
}

/// The socket of the requested pid, otherwise of the most recently started window.
fn target(pid: Option<&str>) -> Option<PathBuf> {
    let dir = dir()?;
    if let Some(pid) = pid.filter(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())) {
        let s = dir.join(format!("{pid}.sock"));
        return (alive(pid) && s.exists()).then_some(s);
    }
    let mut socks: Vec<_> = fs::read_dir(&dir)
        .ok()?
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "sock"))
        .filter(|e| alive(&e.path().file_stem().unwrap_or_default().to_string_lossy()))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    socks.sort();
    socks.pop().map(|(_, p)| p)
}

/// Starting Facteur while a window is already open: focus that one (through niri, which owns focus on Filigrane)
/// instead of opening a second. True when a window exists, whether or not niri could focus it.
pub fn focus_existing() -> bool {
    let Some(sock) = target(None) else {
        return false;
    };
    let Some(pid) = sock
        .file_stem()
        .and_then(|s| s.to_str())
        .and_then(|s| s.parse::<u64>().ok())
    else {
        return false;
    };
    let windows = std::process::Command::new("niri")
        .args(["msg", "-j", "windows"])
        .output()
        .ok();
    let id = windows
        .and_then(|o| serde_json::from_slice::<serde_json::Value>(&o.stdout).ok())
        .and_then(|v| {
            v.as_array()?
                .iter()
                .find(|w| w["pid"].as_u64() == Some(pid))?["id"]
                .as_u64()
        });
    if let Some(id) = id {
        let _ = std::process::Command::new("niri")
            .args(["msg", "action", "focus-window", "--id", &id.to_string()])
            .status();
    }
    true
}

/// Hands a `mailto:` link, a `compose:` command (files to attach) or a `message:` link to the open window; false when no
/// window is open.
pub fn send_compose(command: &str) -> bool {
    let Some(sock) = target(None) else {
        return false;
    };
    let Ok(mut c) = UnixStream::connect(sock) else {
        return false;
    };
    c.set_read_timeout(Some(Duration::from_secs(5))).ok();
    let verb = if command.starts_with("compose:") {
        "compose"
    } else if fili_mail::message_link::is_link(command) {
        "open"
    } else {
        "mailto"
    };
    if c.write_all(format!("{verb}\t{command}\n").as_bytes())
        .is_err()
    {
        return false;
    }
    c.shutdown(std::net::Shutdown::Write).ok();
    let mut reply = String::new();
    let _ = c.read_to_string(&mut reply);
    reply.starts_with("{\"ok\":true")
}

const USAGE: &str = "usage: fili-mail ctl [--pid PID] action NAME | actions";

/// `fili-mail ctl ...` (arguments after `ctl`): prints the JSON answer; Err carries the reason.
pub fn run(args: &[String]) -> Result<String, String> {
    let (pid, rest) = match args {
        [flag, pid, rest @ ..] if flag == "--pid" => (Some(pid.as_str()), rest),
        _ => (None, args),
    };
    match rest {
        [verb] if verb == "actions" => Ok(format!(
            "[{}]",
            ACTIONS
                .iter()
                .map(|a| format!("\"{a}\""))
                .collect::<Vec<_>>()
                .join(",")
        )),
        [verb, name] if verb == "action" => {
            let sock = target(pid).ok_or("no fili-mail window")?;
            let mut c = UnixStream::connect(sock).map_err(|e| e.to_string())?;
            c.set_read_timeout(Some(Duration::from_secs(5))).ok();
            c.write_all(format!("action\t{name}\n").as_bytes())
                .map_err(|e| e.to_string())?;
            c.shutdown(std::net::Shutdown::Write).ok();
            let mut reply = String::new();
            let _ = c.read_to_string(&mut reply);
            let reply = reply.trim().to_owned();
            if reply.starts_with("{\"ok\":true") {
                Ok(reply)
            } else {
                Err(reply)
            }
        }
        _ => Err(USAGE.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mailto_is_forwarded_and_other_links_refused() {
        let (reply, action) = answer("mailto\tmailto:a@example.org?subject=Hi\n");
        assert_eq!(reply, "{\"ok\":true}");
        assert_eq!(action.as_deref(), Some("mailto:a@example.org?subject=Hi"));
        assert!(answer("mailto\thttps://example.org\n").1.is_none());
    }

    #[test]
    fn message_links_are_opened() {
        let (reply, action) = answer("open\tmessage://%3Ca@x%3E\n");
        assert_eq!(reply, "{\"ok\":true}");
        assert_eq!(action.as_deref(), Some("message://%3Ca@x%3E"));
        assert!(answer("open\thttps://example.org\n").1.is_none());
    }

    #[test]
    fn compose_needs_existing_files() {
        let dir = std::env::temp_dir().join(format!("fili-mail-ctl-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a.pdf");
        fs::write(&f, b"%PDF").unwrap();
        let good = format!(
            "compose:{}",
            serde_json::json!({"mailto": "", "files": [f]})
        );
        assert_eq!(
            answer(&format!("compose\t{good}\n")).1.as_deref(),
            Some(good.as_str())
        );
        let missing = format!(
            "compose:{}",
            serde_json::json!({"mailto": "", "files": [dir.join("b.pdf")]})
        );
        assert!(answer(&format!("compose\t{missing}\n")).1.is_none());
        let folder = format!(
            "compose:{}",
            serde_json::json!({"mailto": "", "files": [dir]})
        );
        assert!(answer(&format!("compose\t{folder}\n")).1.is_none());
        assert!(
            answer("compose\tcompose:{\"mailto\":\"https://x\",\"files\":[]}\n")
                .1
                .is_none()
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn known_action_is_forwarded() {
        let (reply, action) = answer("action\treply\n");
        assert_eq!(reply, "{\"ok\":true}");
        assert_eq!(action.as_deref(), Some("reply"));
    }

    #[test]
    fn unknown_action_is_refused() {
        let (reply, action) = answer("action\trm -rf\n");
        assert!(reply.contains("\"ok\":false"));
        assert!(action.is_none());
        assert!(answer("nope").0.contains("unknown command"));
    }

    #[test]
    fn usage_without_a_command() {
        assert!(run(&[]).is_err());
        assert!(run(&["actions".into()]).unwrap().contains("new-message"));
    }
}
