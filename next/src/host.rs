use crate::catalog::{read, Result};
use serde_json::{json, Value};
use std::{fs, path::Path};

/// A host can map editor paths but cannot connect, inject input or write a project.
pub enum Host<'a> {
    Native,
    Wine(&'a Path),
}
impl Host<'_> {
    pub fn preflight(&self, selected: &Path, reported: &str) -> Result<Value> {
        let selected = selected.canonicalize()?;
        if !selected.is_dir() {
            return Err("select the project's Content directory".into());
        }
        let (kind, actual) = match self {
            Host::Native => ("native", Path::new(reported).canonicalize()?),
            Host::Wine(prefix) => {
                let mapping = wine(prefix, reported)?;
                (
                    "wine",
                    std::path::PathBuf::from(
                        mapping["path"].as_str().ok_or("invalid mapped path")?,
                    ),
                )
            }
        };
        let matches = selected == actual;
        Ok(
            json!({"host":kind,"contentMatches":matches,"connected":false,"writeAllowed":false,
            "next":if matches {"Verify the editor PID, mount and authenticated session before sync."}
            else {"Select the same Content directory in both applications."}}),
        )
    }
}

pub fn discover(root: &Path) -> Result<Value> {
    discover_for(root, crate::verse::DEFAULT_FILE)
}
pub fn discover_for(root: &Path, target: &str) -> Result<Value> {
    crate::verse::validate_filename(target)?;
    let mut found = vec![];
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let file = entry.path();
        if !entry.file_type()?.is_file()
            || !file
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("uefnproject"))
        {
            continue;
        }
        let bytes = read(&file)?;
        let project: Value =
            serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes))?;
        let mut roots = crate::edit::list(&project["plugins"]).filter(|p| p["bIsRoot"] == true);
        let plugin = match roots.next() {
            Some(p) => p["name"].as_str(),
            None => file.file_stem().and_then(|p| p.to_str()),
        }
        .ok_or("missing plugin")?;
        if roots.next().is_some() {
            return Err("ambiguous root plugins".into());
        }
        let guid = plugin.len() == 36
            && plugin.bytes().enumerate().all(|(i, b)| {
                if matches!(i, 8 | 13 | 18 | 23) {
                    b == b'-'
                } else {
                    b.is_ascii_hexdigit()
                }
            });
        let ordinary = !plugin.is_empty()
            && !plugin.as_bytes()[0].is_ascii_digit()
            && plugin
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_');
        if !guid && !ordinary {
            return Err("invalid project mount".into());
        }
        let content = [
            root.join("Content"),
            root.join("Plugins").join(plugin).join("Content"),
        ]
        .into_iter()
        .find(|p| p.is_dir());
        let managed = content
            .as_ref()
            .map(|p| p.join(target))
            .filter(|p| p.is_file());
        let name = project["title"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| file.file_stem().and_then(|s| s.to_str()).unwrap_or(plugin));
        found.push(json!({"project":file,"content":content,"managed":managed,"assetMount":plugin,"title":name,"targetVerseFileName":target}));
    }
    found.sort_by_key(|v| v["project"].to_string());
    Ok(json!({"projects":found}))
}

// Scan complete lines backwards. Never echo unrelated log content or infer a PID.
pub fn lifecycle(path: &Path) -> Result<Value> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = fs::File::open(path)?;
    if !f.metadata()?.is_file() {
        return Err("expected a log file".into());
    }
    let mut end = f.metadata()?.len();
    let mut carry = Vec::new();
    while end > 0 {
        let start = end.saturating_sub(256 * 1024);
        f.seek(SeekFrom::Start(start))?;
        let mut buf = vec![0; (end - start) as usize];
        f.read_exact(&mut buf)?;
        buf.append(&mut carry);
        let mut lines = buf.split(|b| *b == b'\n');
        if start != 0 {
            let partial = lines.next().unwrap_or_default();
            if partial.len() > 1024 * 1024 {
                return Err("oversize log line".into());
            }
            carry.extend_from_slice(partial);
        }
        for bytes in lines.rev() {
            let line = String::from_utf8_lossy(bytes);
            let lower = line.to_ascii_lowercase();
            if lower.contains("closing project")
                || lower.contains("current project was closed")
                || (lower.contains("successfully closed ") && lower.contains(" project(s)"))
            {
                return Ok(json!({"state":"closed"}));
            }
            if lower.contains("loginit: running delayedautoregister phase startofenginepreinit") {
                return Ok(json!({"state":"starting"}));
            }
            for (marker, state) in [
                ("successfully opened project", "opened"),
                ("opening project file", "opening"),
                ("opening project", "opening"),
            ] {
                if let Some(i) = lower.find(marker) {
                    let rest = line[i + marker.len()..]
                        .trim_start_matches([' ', ':', '=', '\t', '\'', '"']);
                    if let Some(j) = rest.to_ascii_lowercase().find(".uefnproject") {
                        return Ok(
                            json!({"state":state,"project":&rest[..j+".uefnproject".len()]}),
                        );
                    }
                }
            }
        }
        end = start;
    }
    Ok(json!({"state":"unknown"}))
}

pub fn wine(prefix: &Path, path: &str) -> Result<Value> {
    let bytes = path.as_bytes();
    if bytes.len() < 3
        || !bytes[0].is_ascii_alphabetic()
        || bytes[1] != b':'
        || !matches!(bytes[2], b'/' | b'\\')
    {
        return Err("expected an absolute Wine drive path".into());
    }
    let drive = path[..2].to_ascii_lowercase();
    let mapping = prefix.join("dosdevices").join(&drive);
    let root = if drive == "c:" && (cfg!(windows) || !mapping.try_exists()?) {
        prefix.join("drive_c")
    } else {
        mapping
    }
    .canonicalize()?;
    let mut local = root.clone();
    for part in path[3..].split(['\\', '/']).filter(|s| !s.is_empty()) {
        if matches!(part, "." | "..") || part.contains(':') {
            return Err("invalid path segment".into());
        }
        local.push(part);
    }
    let local = local.canonicalize()?;
    if !local.starts_with(root) {
        return Err("path escaped mapped drive".into());
    }
    Ok(
        json!({"path":local,"display":if std::env::var_os("WAYLAND_DISPLAY").is_some() {"wayland"}
        else if std::env::var_os("DISPLAY").is_some() {"x11"} else {"unknown"}}),
    )
}
