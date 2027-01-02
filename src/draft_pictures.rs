//! The pictures put in the text of a draft: copies in a private folder of its own, beside the draft. Only what is there
//! goes out inside the message, whatever its text names.
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

/// A message cannot hold more than this anyway (`attachment::MAX_BYTES`)
const MAX_BYTES: u64 = crate::attachment::MAX_BYTES as u64;
/// Kinds every mail program shows
const KINDS: [(&str, &str); 5] = [
    ("image/png", "png"),
    ("image/jpeg", "jpg"),
    ("image/jpeg", "jpeg"),
    ("image/webp", "webp"),
    ("image/gif", "gif"),
];

/// The folder of a draft, from the file the draft is kept in
pub fn folder(draft: &Path) -> Option<PathBuf> {
    (draft.extension()? == "json" && !draft.file_stem()?.is_empty())
        .then(|| draft.with_extension("pictures"))
}

/// The file an address of the text means, when it is one of the folder
pub fn resolve(folder: &Path, target: &str) -> Option<PathBuf> {
    let name = target.strip_prefix("./").unwrap_or(target);
    if name.is_empty() || name.contains('/') || name == ".." {
        return None;
    }
    let real = std::fs::canonicalize(folder.join(name)).ok()?;
    (real.is_file() && real.starts_with(std::fs::canonicalize(folder).ok()?)).then_some(real)
}

/// Copies a picture in the folder; gives the Markdown that shows it
pub fn add(folder: &Path, source: &Path) -> io::Result<String> {
    let ext = source
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .filter(|e| KINDS.iter().any(|(_, known)| known == e))
        .ok_or(io::ErrorKind::InvalidInput)?;
    if !std::fs::metadata(source)?.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(source)?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)?;
    let stem = source.file_stem().unwrap_or_default().to_string_lossy();
    write(folder, &stem, &ext, &bytes)
}

/// The picture of the clipboard, if it holds one
pub fn paste(folder: &Path, stamp: &str) -> Option<io::Result<String>> {
    let paste = |args: &[&str]| {
        std::process::Command::new("wl-paste")
            .args(args)
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| o.stdout)
    };
    let types = String::from_utf8_lossy(&paste(&["--list-types"])?).into_owned();
    let (mime, ext) = KINDS
        .into_iter()
        .find(|(mime, _)| types.lines().any(|t| t == *mime))?;
    let bytes = paste(&["--type", mime])?;
    Some(write(folder, &format!("image-{stamp}"), ext, &bytes))
}

fn write(folder: &Path, stem: &str, ext: &str, bytes: &[u8]) -> io::Result<String> {
    if bytes.is_empty() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    if bytes.len() as u64 > MAX_BYTES {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    private_folder(folder)?;
    // The name goes in the Markdown and in the message: letters, digits and dashes only
    let stem: String = stem
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .take(60)
        .collect();
    let stem = match stem.trim_matches('-') {
        "" => "image",
        s => s,
    };
    for n in 1..1000 {
        let name = if n == 1 {
            format!("{stem}.{ext}")
        } else {
            format!("{stem}-{n}.{ext}")
        };
        let path = folder.join(&name);
        let mut file = match create(&path) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            other => other?,
        };
        if let Err(e) = file.write_all(bytes) {
            let _ = std::fs::remove_file(&path);
            return Err(e);
        }
        return Ok(format!("![[{name}]]"));
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

fn create(path: &Path) -> io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}

fn private_folder(folder: &Path) -> io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_private_copies_of_the_draft() {
        let top = std::env::temp_dir().join(format!("fili-mail-pictures-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        std::fs::create_dir_all(&top).unwrap();
        let source = top.join("My [plan] (1)|é.PNG");
        std::fs::write(&source, b"pixels").unwrap();
        let own = folder(&top.join("new-1.json")).unwrap();
        assert_eq!(own, top.join("new-1.pictures"));
        assert_eq!(folder(&top.join(".json")), None);
        assert_eq!(add(&own, &source).unwrap(), "![[My--plan---1--é.png]]");
        assert_eq!(add(&own, &source).unwrap(), "![[My--plan---1--é-2.png]]");
        let copy = resolve(&own, "My--plan---1--é.png").unwrap();
        assert_eq!(std::fs::read(&copy).unwrap(), b"pixels");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!((mode(&own), mode(&copy)), (0o700, 0o600));
            std::os::unix::fs::symlink(&source, own.join("trap.png")).unwrap();
            assert_eq!(resolve(&own, "trap.png"), None);
        }
        // Nothing outside the folder is named by the text
        let outside = source.to_string_lossy().into_owned();
        for target in ["", ".", "..", "../x.png", outside.as_str(), "none.png"] {
            assert_eq!(resolve(&own, target), None, "{target}");
        }
        // Only pictures, and only files
        let text = top.join("notes.txt");
        std::fs::write(&text, b"x").unwrap();
        assert!(add(&own, &text).is_err());
        std::fs::create_dir(top.join("dir.png")).unwrap();
        assert!(add(&own, &top.join("dir.png")).is_err());
        let _ = std::fs::remove_dir_all(&top);
    }
}
