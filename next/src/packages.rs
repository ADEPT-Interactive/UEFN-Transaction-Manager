//! Explicit local updates for the native application only. The caller supplies
//! the expected digest independently of the downloaded payload. No fetching,
//! registering, running binaries or modifying a 4.x installation.
use crate::{catalog::Result, edit::text, json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, File},
    io::{Read, Write},
    path::{Component, Path, PathBuf},
};

mod selection;
mod storage;
pub mod skills;
#[cfg(windows)]
pub mod install;
pub use selection::{rollback, select, status};
use storage::*;
#[cfg(test)]
mod tests;

pub const MANIFEST: &str = "UTM-RELEASE.json";
const LIST: &str = "SHA256SUMS";
const PRODUCT: &str = "UEFN Transaction Manager";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_ITEM: u64 = 64 << 20;
const MAX_TOTAL: u64 = 256 << 20;
const MAX_MANIFEST: u64 = 1 << 20;
const MAX_FILES: usize = 2048;
const WINDOWS: bool = cfg!(target_os = "windows");
const CLI: &str = if WINDOWS { "utm.exe" } else { "utm" };
const GUI: &str = if WINDOWS {
    "utm-desktop.exe"
} else {
    "utm-desktop"
};
const LOADER: &str = "WebView2Loader.dll";

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn pin(value: &str) -> Result<&str> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
    {
        return Err(
            "Supply the 64 lowercase hex digits of the independently approved manifest SHA-256."
                .into(),
        );
    }
    Ok(value)
}

// Our native release policy intentionally accepts a narrower grammar than Cargo.
#[derive(PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Version(u32, u32, u32, u8, u32);
fn version(v: &str) -> Result<Version> {
    let clean = |s: &str| -> Result<u32> {
        let n = s.parse::<u32>()?;
        if n.to_string() != s {
            return Err("Invalid release number.".into());
        }
        Ok(n)
    };
    let (v, phase, n) = match v.split_once('-') {
        None => (v, 4, 0),
        Some((v, tail)) => {
            let (tag, n) = tail.split_once('.').ok_or("Invalid test release.")?;
            let phase = match tag {
                "dev" => 0,
                "alpha" => 1,
                "beta" => 2,
                "rc" => 3,
                _ => return Err("Unsupported release track.".into()),
            };
            (v, phase, clean(n)?)
        }
    };
    let parts: Vec<_> = v.split('.').collect();
    if parts.len() != 3 || clean(parts[0])? < 5 {
        return Err("A native UTM version of 5.x or later is required.".into());
    }
    Ok(Version(
        clean(parts[0])?,
        clean(parts[1])?,
        clean(parts[2])?,
        phase,
        n,
    ))
}
fn name_allowed(s: &str) -> bool {
    if s.len() > 180
        || s.split('/').count() > 4
        || s.split('/').any(|p| {
            let stem = p.split('.').next().unwrap_or_default().to_ascii_lowercase();
            p.is_empty()
                || p.len() > 100
                || p.ends_with('.')
                || stem.is_empty()
                || !p
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b))
                || matches!(stem.as_str(), "con" | "prn" | "aux" | "nul")
                || (stem.len() == 4
                    && (stem.starts_with("com") || stem.starts_with("lpt"))
                    && stem.as_bytes()[3].is_ascii_digit())
        })
    {
        return false;
    }
    if matches!(s, CLI | GUI | "LICENSE") || WINDOWS && s == LOADER {
        return true;
    }
    if !s.contains('/') {
        return s.ends_with(".md");
    }
    if s.starts_with("audit/") {
        return s.ends_with(".json") || s.ends_with(".lock");
    }
    s.starts_with("licenses/") && [".md", ".txt", ".html"].iter().any(|end| s.ends_with(end))
}

#[derive(Clone)]
struct Entry {
    size: u64,
    sha: String,
}
struct Release {
    root: PathBuf,
    doc: Value,
    digest: String,
    files: BTreeMap<String, Entry>,
    size: u64,
}
impl Release {
    fn plan(path: &Path, expected: &str) -> Result<Self> {
        pin(expected)?;
        if path.file_name().and_then(|f| f.to_str()) != Some(MANIFEST) {
            return Err("Select UTM-RELEASE.json in an extracted native package.".into());
        }
        let root = local_dir(
            path.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new(".")),
        )?;
        let bytes = read_small(&root.join(MANIFEST), MAX_MANIFEST)?;
        let digest = hash(&bytes);
        if digest != expected {
            return Err(
                "The manifest did not match the independent SHA-256. Nothing was installed.".into(),
            );
        }
        let doc: Value = serde_json::from_slice(&bytes)?;
        // Sorting and round-tripping also disallows duplicate JSON keys.
        if serde_json::to_vec(&doc)? != bytes
            || doc.as_object().is_none_or(|o| o.len() != 7)
            || doc["format"] != "utm.offline.1"
            || doc["product"] != PRODUCT
            || doc["os"] != std::env::consts::OS
            || doc["arch"] != std::env::consts::ARCH
            || std::env::consts::ARCH != "x86_64"
            || !matches!(std::env::consts::OS, "windows" | "linux")
        {
            return Err(
                "The native package format, product, platform or architecture is incompatible."
                    .into(),
            );
        }
        version(text(&doc["version"]))?;
        let loader = match (WINDOWS, text(&doc["loader"])) {
            (true, "webview2-dynamic") => true,
            (true, "webview2-static") | (false, "webkitgtk-4.1") => false,
            _ => return Err("The package uses a different desktop runtime.".into()),
        };
        let list = doc["files"]
            .as_array()
            .filter(|a| !a.is_empty() && a.len() <= MAX_FILES)
            .ok_or("Missing or oversized native payload.")?;
        let mut fold = HashSet::new();
        let mut files = BTreeMap::new();
        let mut size = 0;
        for row in list {
            let name = text(&row["path"]);
            let len = row["size"]
                .as_u64()
                .filter(|n| *n > 0 && *n <= MAX_ITEM)
                .ok_or("File size outside package limits.")?;
            let sha = pin(text(&row["sha256"]))?.to_owned();
            if !name_allowed(name)
                || !fold.insert(name.to_ascii_lowercase())
                || row.as_object().is_none_or(|o| o.len() != 3)
            {
                return Err("The manifest contains an unsupported or ambiguous file path.".into());
            }
            size += len;
            if size > MAX_TOTAL {
                return Err("Native package exceeds the expanded size limit.".into());
            }
            files.insert(name.to_owned(), Entry { sha, size: len });
        }
        if ![CLI, GUI, "LICENSE"].iter().all(|k| files.contains_key(*k))
            || loader != files.contains_key(LOADER)
        {
            return Err("The package must contain the CLI, desktop, applicable loader and source-available license.".into());
        }
        files.insert(
            MANIFEST.into(),
            Entry {
                sha: digest.clone(),
                size: bytes.len() as u64,
            },
        );
        let sums = files
            .iter()
            .map(|(p, e)| format!("{}  {p}\n", e.sha))
            .collect::<String>();
        files.insert(
            LIST.into(),
            Entry {
                sha: hash(sums.as_bytes()),
                size: sums.len() as u64,
            },
        );
        size += bytes.len() as u64 + sums.len() as u64;
        Ok(Self {
            root,
            doc,
            digest,
            files,
            size,
        })
    }
    fn verify(&self, dest: Option<&Path>) -> Result<()> {
        let mut names: HashSet<_> = self.files.keys().cloned().collect();
        let mut folders = HashSet::new();
        for k in self.files.keys() {
            for (i, _) in k.match_indices('/') {
                folders.insert(k[..i].to_owned());
            }
        }
        scan(&self.root, "", &mut names, &mut folders)?;
        if !names.is_empty() || !folders.is_empty() {
            return Err("Incomplete package. Extract the archive in a new folder.".into());
        }
        for (name, entry) in &self.files {
            let path = self.root.join(name);
            let target = dest.map(|d| d.join(name));
            verify_file(&path, name, entry, target.as_deref())?;
        }
        Ok(())
    }
    fn report(&self) -> Value {
        json!({"format":"utm.package-verification.1","product":PRODUCT,"version":self.doc["version"],"runningVersion":VERSION,
            "manifestSha256":self.digest,"bytes":self.size,"files":self.files.len(),"os":self.doc["os"],"arch":self.doc["arch"],
            "loader":self.doc["loader"],"private":true,"verified":true,"started":false,"projectWrites":false,"signatureVerified":false})
    }
}
pub fn inspect(path: &Path, expected: &str) -> Result<Value> {
    let release = Release::plan(path, expected)?;
    release.verify(None)?;
    Ok(release.report())
}
pub fn stage(path: &Path, expected: &str, store: &Path) -> Result<Value> {
    let release = Release::plan(path, expected)?;
    if version(text(&release.doc["version"]))? < version(VERSION)? {
        return Err("Staging an older build is disabled. Use the verified rollback path.".into());
    }
    release.verify(None)?;
    if store.starts_with(&release.root) {
        return Err("Extract the package outside the update store.".into());
    }
    let (dir, _lock) = open_store(store, true)?;
    let slot = dir.join(expected);
    let exists = present(&slot)?;
    if !exists {
        let pending = new_pending(&dir, "stage")?;
        // Source bytes are verified again while copying. No partially written
        // directory is selectable. Preserve any interrupted copy for inspection.
        release.verify(Some(&pending))?;
        inspect(&pending.join(MANIFEST), expected)?;
        if present(&slot)? {
            return Err("Another copy appeared during staging.".into());
        }
        fs::rename(&pending, &slot)?;
        flush_dir(&dir)?;
    }
    let mut receipt = inspect(&slot.join(MANIFEST), expected)?;
    receipt["state"] = json!("staged");
    receipt["reused"] = json!(exists);
    receipt["directory"] = json!(slot);
    Ok(receipt)
}

pub fn command(args: &[String]) -> Result<Value> {
    let root = || -> Result<PathBuf> {
        #[cfg(windows)]
        let dir = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        #[cfg(not(windows))]
        let dir = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state")));
        Ok(dir
            .filter(|p| p.is_absolute())
            .ok_or("Missing private state directory.")?
            .join("UTM-Studio/Packages"))
    };
    match args {
        [a,file,h] if a=="inspect"=>inspect(Path::new(file),h),
        [a,file,h,flag] if a=="stage"&&flag=="--confirm"=>stage(Path::new(file),h,&root()?),
        [a] if a=="status"=>status(&root()?),
        [a,h,head,flag] if a=="select"&&flag=="--confirm"=>select(&root()?,h,head),
        [a,h,head,flag] if a=="rollback"&&flag=="--confirm"=>rollback(&root()?,h,head),
        _=>Err("update inspect UTM-RELEASE.json SHA256 | stage UTM-RELEASE.json SHA256 --confirm | status | select SHA256 HEAD --confirm | rollback CURRENT_SHA256 HEAD --confirm".into())
    }
}
