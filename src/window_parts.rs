//! Parts of the window that can be left out: the header (`header`, headless windows) and the footer (`footer`, the
//! status bar). `[window] header = false` / `footer = false` (written by `fili-theme header|footer off`) in
//! ~/.config/filigrane/fili-mail.toml, which takes precedence, or in the shared ~/.config/filigrane/theme.toml; the
//! `[window] attention = false` (`fili-theme attention off`) keeps the bands in their usual colours when the app waits for the
//! user (--attention / --no-attention for one window). The command-line flags --no-header / --header and --no-footer / --footer win over both. Absent or invalid: the part is shown.
//! No Qt here, so that the rule is tested with the rest of the crate.

use std::path::PathBuf;

/// `[window] KEY = true|false` of a TOML text; anything else is "not set".
fn setting(text: &str, key: &str) -> Option<bool> {
    let mut in_window = false;
    for line in text.lines() {
        // A `#` inside quotes would be a colour, never a boolean: cutting at the first one is enough here
        let line = line.split('#').next().unwrap_or("").trim();
        if let Some(name) = line.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            in_window = name.trim() == "window";
        } else if in_window {
            if let Some((k, v)) = line.split_once('=') {
                if k.trim() == key {
                    return match v.trim().trim_matches('"').trim() {
                        "true" => Some(true),
                        "false" => Some(false),
                        _ => None,
                    };
                }
            }
        }
    }
    None
}

/// Whether the part is shown: flag, then the application's file, then the shared file, then yes.
pub fn shown(key: &str, global: &str, user: &str, args: &[String]) -> bool {
    let (on, off) = (format!("--{key}"), format!("--no-{key}"));
    let flag = args.iter().rev().find_map(|a| {
        if *a == off {
            Some(false)
        } else if *a == on {
            Some(true)
        } else {
            None
        }
    });
    flag.or_else(|| setting(user, key))
        .or_else(|| setting(global, key))
        .unwrap_or(true)
}

/// A `mailto:` link given on the command line (the desktop's mail handler): it opens a new message.
pub fn is_mailto(arg: &str) -> bool {
    arg.get(..7)
        .is_some_and(|p| p.eq_ignore_ascii_case("mailto:"))
        && arg.len() <= 4000
        && !arg.chars().any(char::is_control)
}

/// What a window command line asks for: a new message from a `mailto:` link and/or with files attached
/// (`fili-mail --attach FILE`, used by the Share sheet of the other applications).
#[derive(Debug, Default, PartialEq)]
pub struct Compose {
    pub mailto: Option<String>,
    pub files: Vec<PathBuf>,
}

impl Compose {
    pub fn is_empty(&self) -> bool {
        self.mailto.is_none() && self.files.is_empty()
    }
    /// The form the window reads (ctl verb `compose`, $FILI_MAILTO at start): `compose:{"mailto":…,"files":[…]}`
    pub fn to_command(&self) -> String {
        let files: Vec<String> = self
            .files
            .iter()
            .map(|f| f.to_string_lossy().into_owned())
            .collect();
        format!(
            "compose:{}",
            serde_json::json!({ "mailto": self.mailto.clone().unwrap_or_default(), "files": files })
        )
    }
}

/// The arguments of a window command line (flags, a `mailto:` link, `--attach FILE` or `--attach=FILE`, repeatable):
/// None when one of them is something else (then it is the command-line client). Relative files are taken from `cwd`.
pub fn window_args(args: &[String], cwd: &std::path::Path) -> Option<Compose> {
    let mut c = Compose::default();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if is_flag(a) {
            continue;
        }
        if is_mailto(a) {
            c.mailto = Some(a.clone());
        } else if a == "--attach" {
            c.files.push(cwd.join(it.next()?));
        } else if let Some(f) = a.strip_prefix("--attach=") {
            c.files.push(cwd.join(f));
        } else {
            return None;
        }
    }
    Some(c)
}

/// A file the window may attach: a regular file whose path has no control character (the ctl line is one line)
pub fn attachable(path: &std::path::Path) -> bool {
    !path.to_string_lossy().chars().any(char::is_control) && path.is_file()
}

/// The window flags of the command line (`fili-mail --no-header`): they open the window like no argument does.
pub fn is_flag(arg: &str) -> bool {
    matches!(
        arg,
        "--header" | "--no-header" | "--footer" | "--no-footer" | "--attention" | "--no-attention"
    )
}

/// Incidents (src/logs.rs): a crash or a QML error is recorded and reported to the user, unless `[debug] incidents = "off"`
/// in fili-mail.toml.
pub fn incidents_on() -> bool {
    let text = std::fs::read_to_string(config_dir().join("fili-mail.toml")).unwrap_or_default();
    incidents_setting(&text)
}

fn incidents_setting(text: &str) -> bool {
    let mut in_debug = false;
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if let Some(name) = line.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            in_debug = name.trim() == "debug";
        } else if in_debug {
            if let Some((k, v)) = line.split_once('=') {
                if k.trim() == "incidents" {
                    return v.trim().trim_matches('"').trim() != "off";
                }
            }
        }
    }
    true
}

/// The folder of the settings files (fili-mail.toml, theme.toml).
pub fn config_dir() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")
        });
    base.join("filigrane")
}

/// Whether the part is shown, from the files and the arguments of this process.
pub fn shown_now(key: &str) -> bool {
    let read = |name: &str| std::fs::read_to_string(config_dir().join(name)).unwrap_or_default();
    let args: Vec<String> = std::env::args().collect();
    shown(key, &read("theme.toml"), &read("fili-mail.toml"), &args)
}

#[cfg(test)]
mod tests {
    #[test]
    fn incidents_are_on_unless_the_debug_section_turns_them_off() {
        assert!(super::incidents_setting(""));
        assert!(super::incidents_setting(
            "incidents = \"off\"\n[window]\nfooter = false"
        ));
        assert!(!super::incidents_setting(
            "[debug]\nincidents = \"off\" # quiet\n"
        ));
        assert!(super::incidents_setting("[debug]\nincidents = \"on\""));
    }

    use super::*;

    #[test]
    fn flag_then_app_then_global() {
        let none: Vec<String> = vec![];
        let flag = |f: &str| vec!["fili-mail".to_string(), f.to_string()];
        assert!(shown("header", "", "", &none));
        assert!(!shown("header", "[window]\nheader = false\n", "", &none));
        assert!(shown(
            "header",
            "[window]\nheader = false\n",
            "[window]\nheader = true # on\n",
            &none
        ));
        assert!(shown(
            "header",
            "[window]\nheader = false\n",
            "",
            &flag("--header")
        ));
        assert!(!shown(
            "header",
            "",
            "[window]\nheader = true\n",
            &flag("--no-header")
        ));
        assert!(shown("header", "[window]\nheader = maybe\n", "", &none));
        assert!(!shown(
            "header",
            "[window]\nheader = \"false\"\n",
            "",
            &none
        ));
    }

    #[test]
    fn footer_is_independent_of_the_header() {
        let none: Vec<String> = vec![];
        assert!(!shown("footer", "[window]\nfooter = false\n", "", &none));
        assert!(shown("header", "[window]\nfooter = false\n", "", &none));
        assert!(!shown("footer", "", "", &["--no-footer".to_string()]));
        assert!(shown(
            "footer",
            "[window]\nfooter = false\n",
            "",
            &["--footer".to_string()]
        ));
    }

    #[test]
    fn only_the_window_section_counts() {
        assert!(shown("header", "[theme]\nheader = false\n", "", &[]));
        assert!(!shown(
            "header",
            "[theme]\nx = 1\n[window]\nheader = false\n[other]\n",
            "",
            &[]
        ));
    }

    #[test]
    fn window_flags_are_recognised() {
        assert!(is_flag("--no-footer") && is_flag("--header"));
        assert!(!is_flag("--version") && !is_flag("ctl"));
    }

    #[test]
    fn attach_arguments_make_a_new_message() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let cwd = std::path::Path::new("/home/ana");
        assert_eq!(window_args(&a(&[]), cwd), Some(Compose::default()));
        let c = window_args(
            &a(&[
                "--no-header",
                "--attach",
                "doc.pdf",
                "--attach=/tmp/b.png",
                "mailto:x@example.org",
            ]),
            cwd,
        )
        .unwrap();
        assert_eq!(
            c.files,
            vec![
                PathBuf::from("/home/ana/doc.pdf"),
                PathBuf::from("/tmp/b.png")
            ]
        );
        assert_eq!(c.mailto.as_deref(), Some("mailto:x@example.org"));
        assert!(
            c.to_command().starts_with("compose:{") && c.to_command().contains("/home/ana/doc.pdf")
        );
        assert_eq!(window_args(&a(&["--attach"]), cwd), None);
        assert_eq!(window_args(&a(&["list"]), cwd), None);
        assert!(
            !attachable(std::path::Path::new("/nonexistent/x"))
                && !attachable(std::path::Path::new("/tmp"))
        );
    }

    #[test]
    fn mailto_links_are_recognised() {
        assert!(is_mailto("mailto:a@example.org?subject=Hi") && is_mailto("MAILTO:a@example.org"));
        assert!(
            !is_mailto("https://example.org")
                && !is_mailto("mailto")
                && !is_mailto(
                    "mailto:a
b"
                )
                && !is_mailto("é")
        );
    }
}
