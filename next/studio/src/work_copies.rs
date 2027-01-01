//! Recover applied edits without touching a project or silently replaying a
//! previous permission. Each window owns at most one automatic copy per open.
//! Manual copies are independent. An explicit review is required to restore.
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use utm_desktop::{
    model::Draft,
    utm::{
        self,
        catalog::Result,
        edit::{self, text},
        json, Value,
    },
};

const MAX_COPIES: usize = 48;
const LIMIT: u64 = 16 << 20;
fn sha(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn regular(p: &Path) -> Result<Vec<u8>> {
    let m = p.symlink_metadata()?;
    if !m.is_file() || m.len() > LIMIT {
        return Err("Unexpected draft link or oversized copy.".into());
    }
    utm::catalog::read(p)
}
fn folder(dir: &Path, make: bool) -> Result<bool> {
    if !dir.try_exists()? {
        if !make {
            return Ok(false);
        }
        #[cfg(unix)]
        let opts = {
            use std::os::unix::fs::DirBuilderExt;
            let mut b = fs::DirBuilder::new();
            b.mode(0o700);
            b
        };
        #[cfg(not(unix))]
        let opts = fs::DirBuilder::new();
        if let Err(e) = opts.create(dir) {
            if e.kind() != std::io::ErrorKind::AlreadyExists {
                return Err(e.into());
            }
        }
    }
    if !dir.symlink_metadata()?.is_dir()
        || dir.canonicalize()?.ancestors().any(|p| {
            p.file_name()
                .is_some_and(|f| f.eq_ignore_ascii_case("Content"))
        })
    {
        return Err("Choose a private recovery location outside Content.".into());
    }
    Ok(true)
}
fn timestamp() -> Result<u128> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos())
}

#[derive(Default)]
pub struct Copies {
    folder: Option<PathBuf>,
    scope: String,
    anchor: String,
    saved_revision: u64,
    // Path, expected SHA-256, last written revision.
    automatic: Option<(PathBuf, String, u64)>,
    protected: Option<(String, u64)>,
    pending: Option<(String, String)>,
    // At most one verified comparison suggestion on open. Never load it as the draft.
    suggested: Option<Value>,
    pub error: Option<String>,
    pub rows: Vec<Value>,
    count: usize,
    unavailable: usize,
}
impl Copies {
    pub fn open(root: &Path, project: Option<&Path>, d: &Draft) -> Self {
        let mut s = Self::default();
        if let Some(p) = project {
            let mut bytes = p.as_os_str().as_encoded_bytes().to_vec();
            bytes.push(0);
            bytes.extend_from_slice(d.managed_filename().as_bytes());
            s.scope = sha(&bytes);
            s.saved_revision = d.saved_revision;
            match d.opening_fingerprint() {
                Ok(a) => s.anchor = a,
                Err(e) => {
                    s.error = Some(e.to_string());
                    return s;
                }
            }
            s.folder = Some(root.join("Drafts").join(&s.scope));
            match s.files(false) {
                Ok(v) => {
                    s.count = v.len();
                    // A rolling file keeps its name. Use modification time for
                    // ordering only and inspect a single candidate at startup.
                    let newest = v
                        .iter()
                        .filter_map(|file| {
                            let m = file.symlink_metadata().ok()?;
                            if !m.is_file() || m.len() > LIMIT {
                                return None;
                            }
                            Some((m.modified().ok()?, file))
                        })
                        .max();
                    if let Some((_, file)) = newest {
                        match s.suggestion(file, d) {
                            Ok(note) => s.suggested = note,
                            Err(_) => s.unavailable = 1,
                        }
                    }
                }
                Err(e) => s.error = Some(e.to_string()),
            }
        }
        s
    }
    fn suggestion(&self, path: &Path, d: &Draft) -> Result<Option<Value>> {
        let b = regular(path)?;
        let v = self.decode(&b, d)?;
        if v["opening"] != self.anchor
            || (v["catalog"] == d.data && v["binding"] == d.store_binding)
        {
            return Ok(None);
        }
        Ok(Some(
            json!({"id":sha(&b),"time":v["time"],"automatic":v["automatic"]}),
        ))
    }
    fn files(&self, make: bool) -> Result<Vec<PathBuf>> {
        let Some(dir) = &self.folder else {
            return Ok(vec![]);
        };
        if !folder(dir.parent().ok_or("Missing drafts root.")?, make)? || !folder(dir, make)? {
            return Ok(vec![]);
        }
        let mut paths = vec![];
        for entry in fs::read_dir(dir)? {
            let e = entry?;
            let Some(s) = e.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            let Some(id) = s.strip_suffix(".utm-work") else {
                continue;
            };
            if id.is_empty()
                || id.len() > 72
                || !id.bytes().all(|c| c.is_ascii_digit() || c == b'-')
                || !e.file_type()?.is_file()
            {
                continue;
            }
            paths.push(e.path());
            if paths.len() > MAX_COPIES * 2 {
                return Err("Unexpected draft count. Inspect the local Drafts folder.".into());
            }
        }
        paths.sort_unstable_by(|a, b| b.cmp(a));
        Ok(paths)
    }
    pub fn view(&self, revision: u64) -> Value {
        json!({"count":self.count,"suggested":self.suggested,"unavailable":self.unavailable,"rows":self.rows,"error":self.error,
          "saved":self.protected.as_ref().is_some_and(|(_,r)|*r==revision)})
    }
    /// A sync or rollback changes the source covered by future copies. Undo to
    /// the clean state only changes the saved revision. Keep that slot intact.
    /// Applies to both human and agent edits, including edits queued after sync.
    pub fn after_revision(&mut self, d: &Draft, retain: bool) {
        self.suggested = None;
        if self.folder.is_none() {
            return;
        }
        if self.saved_revision != d.saved_revision {
            let stamp = match d.opening_fingerprint() {
                Ok(s) => s,
                Err(e) => {
                    self.error = Some(e.to_string());
                    return;
                }
            };
            if stamp != self.anchor {
                self.anchor = stamp;
                self.automatic = None;
                self.protected = None;
                self.pending = None;
                self.rows.clear();
                self.error = self.refresh(d).err().map(|e| e.to_string());
            }
            self.saved_revision = d.saved_revision;
        }
        if retain {
            self.automatic(d);
        }
    }
    pub fn automatic(&mut self, d: &Draft) {
        if !d.unsynced() {
            return;
        }
        if let Err(e) = self.write(d, true) {
            self.error = Some(e.to_string())
        }
    }
    pub fn write(&mut self, d: &Draft, auto: bool) -> Result<()> {
        if self.folder.is_none() || !d.unsynced() || d.opening_fingerprint()? != self.anchor {
            return Err("Apply an edit in this project before saving a local draft.".into());
        }
        let paths = self.files(true)?;
        let dir = self.folder.as_ref().ok_or("Open a project.")?;
        let stamp = timestamp()?;
        let slot = if auto { self.automatic.as_ref() } else { None };
        let path = if let Some((p, _, _)) = slot {
            p.clone()
        } else {
            if paths.len() >= MAX_COPIES {
                return Err("This catalog has 48 local copies. Review and remove one before saving another.".into());
            }
            dir.join(format!("{stamp}-{}.utm-work", std::process::id()))
        };
        let mut content = json!({"format":"utm.work.1","scope":self.scope,"opening":self.anchor,
          "time":(stamp/1_000_000) as u64,"automatic":auto,"target":d.managed_filename(),
          "catalog":d.data,"binding":d.store_binding});
        content["digest"] = json!(sha(content.to_string().as_bytes()));
        let b = content.to_string().into_bytes();
        if b.len() as u64 > LIMIT {
            return Err("Local drafts are limited to 16 MiB. Export a catalog instead.".into());
        }
        let digest = sha(&b);
        let tmp = dir.join(format!("write-{stamp}-{}.tmp", std::process::id()));
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp)?;
        let result = (|| -> Result<()> {
            f.write_all(&b)?;
            f.sync_all()?;
            drop(f);
            if regular(&tmp)? != b {
                return Err("Local draft write failed verification.".into());
            }
            if let Some((_, last, _)) = slot {
                if sha(&regular(&path)?) != *last {
                    return Err("The automatic copy changed. Save a separate draft.".into());
                }
            } else if !matches!(path.symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound)
            {
                return Err("Draft already exists. Save again to create a new copy.".into());
            }
            fs::rename(&tmp, &path)?;
            #[cfg(unix)]
            fs::File::open(dir)?.sync_all()?;
            if sha(&regular(&path)?) != digest {
                return Err("The saved draft changed. Save another copy.".into());
            }
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result?;
        self.count = paths.len() + usize::from(slot.is_none());
        if auto {
            self.automatic = Some((path, digest.clone(), d.revision))
        }
        self.protected = Some((digest, d.revision));
        self.pending = None;
        self.error = None;
        Ok(())
    }
    fn decode(&self, bytes: &[u8], d: &Draft) -> Result<Value> {
        let mut v = utm::parse_fields(std::str::from_utf8(bytes)?)?;
        let digest = v
            .as_object_mut()
            .and_then(|o| o.remove("digest"))
            .ok_or("Missing draft integrity check.")?;
        if digest != sha(v.to_string().as_bytes()) {
            return Err("Local draft failed its integrity check.".into());
        }
        if v["format"] != "utm.work.1"
            || v["scope"] != self.scope
            || v["target"] != d.managed_filename()
            || !v["binding"].is_boolean()
            || !v["time"].is_u64()
            || !v["automatic"].is_boolean()
            || !v["opening"].is_string()
        {
            return Err("This is not a local copy for the current project.".into());
        }
        utm::catalog::editable_shape(&v["catalog"])?;
        Ok(v)
    }
    pub fn refresh(&mut self, d: &Draft) -> Result<()> {
        let mut rows = vec![];
        let paths = self.files(false)?;
        self.count = paths.len();
        self.unavailable = 0;
        for file in paths {
            let Ok(bytes) = regular(&file) else {
                self.unavailable += 1;
                continue;
            };
            let Ok(v) = self.decode(&bytes, d) else {
                self.unavailable += 1;
                continue;
            };
            rows.push(
                json!({"id":sha(&bytes),"time":v["time"],"automatic":v["automatic"],
              "matches":v["opening"]==self.anchor,"listings":edit::rows(&v["catalog"]).len(),
              "current":v["catalog"]==d.data&&v["binding"]==d.store_binding}),
            );
        }
        rows.sort_by_key(|r| std::cmp::Reverse(r["time"].as_u64().unwrap_or(0)));
        if self
            .protected
            .as_ref()
            .is_some_and(|(id, _)| !rows.iter().any(|r| r["id"] == *id))
        {
            self.protected = None;
        }
        if self
            .suggested
            .as_ref()
            .is_some_and(|v| !rows.iter().any(|r| v["id"] == r["id"]))
        {
            self.suggested = None;
        }
        self.rows = rows;
        Ok(())
    }
    fn resolve(&self, d: &Draft, id: &str) -> Result<(PathBuf, Value)> {
        if id.len() != 64 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err("Invalid local draft selection.".into());
        }
        for file in self.files(false)? {
            let Ok(b) = regular(&file) else { continue };
            if sha(&b) == id {
                return Ok((file, self.decode(&b, d)?));
            }
        }
        Err("This draft changed or was removed. Refresh Recovery.".into())
    }
    fn proposal(&self, d: &Draft, copy: &Value) -> Result<Value> {
        if copy["opening"] != self.anchor
            || d.opening_fingerprint()? != self.anchor
            || !d.source_current()?
        {
            return Err("The saved project changed. Open a separate copy to inspect it.".into());
        }
        if !d.first_source()
            && d.data["generatedModuleConfiguration"]
                != copy["catalog"]["generatedModuleConfiguration"]
        {
            return Err("Existing module names are protected. Open a separate copy.".into());
        }
        utm::preset::replacement(&d.data, copy["catalog"].clone())
    }
    pub fn review(&mut self, d: &Draft, id: &str, revision: String) -> Result<Value> {
        self.pending = None;
        let (_, copy) = self.resolve(d, id)?;
        let result = self.proposal(d, &copy);
        let data = result.as_ref().unwrap_or(&copy["catalog"]);
        let diff = utm::review::catalog(&d.data, d.store_binding, data, copy["binding"] == true)?;
        let can_apply =
            result.is_ok() && (diff["changes"].as_array().is_some_and(|a| !a.is_empty()));
        self.pending = Some((id.into(), revision.clone()));
        Ok(
            json!({"id":id,"revision":revision,"time":copy["time"],"diff":diff,"target":d.managed_filename(),
           "canApply":can_apply,"reason":result.err().map(|e|e.to_string()),"automatic":copy["automatic"]}),
        )
    }
    pub fn decide(&mut self, d: &mut Draft, msg: &Value, revision: &str) -> Result<Option<Draft>> {
        let id = text(&msg["key"]);
        if self.pending.take() != Some((id.into(), revision.into())) || msg["reviewed"] != revision
        {
            return Err("Compare this local draft again before continuing.".into());
        }
        let (path, mut copy) = self.resolve(d, id)?;
        match text(&msg["op"]) {
            "localRestore" => {
                let expected = self.proposal(d, &copy)?;
                d.replace_catalog(expected, copy["binding"] == true)?;
            }
            "localOpen" => {
                let mut local = Draft::empty(format!("{} · Local copy", d.label));
                local.data = copy["catalog"].take();
                local.store_binding = copy["binding"] == true;
                local.portable_options =
                    json!({"config":{"targetVerseFileName":d.managed_filename()}});
                return Ok(Some(local));
            }
            "localRemove" => {
                // Only the precise in-scope bytes the user reviewed are eligible.
                if sha(&regular(&path)?) != id {
                    return Err("The local copy changed.".into());
                }
                fs::remove_file(&path)?;
                if self.automatic.as_ref().is_some_and(|(p, _, _)| p == &path) {
                    self.automatic = None;
                }
                if self.protected.as_ref().is_some_and(|(k, _)| k == id) {
                    self.protected = None;
                }
                self.refresh(d)?;
            }
            _ => return Err("Unknown local draft action.".into()),
        }
        Ok(None)
    }
}
