//! Local, explicit agent guide installation. No client config, project or network access.
//! The compatibility manifest uses the 4.6.x filename/NUL/content/NUL fingerprint.
use super::{storage::*, *};

const NAME: &str = "uefn-transaction-manager";
const RECORD: &str = ".utm-install.json";
const LEGACY: [&str; 2] = [
    "6ad8069cae58902a71ad5edd81566039aa05c64a3d74b26a4fbc4daeffa1768a",
    "ee4ea15d1f37057b7889d5ebf79d6be337ae42a092ca5b3cf3f8ae14acb0954d",
];
// Byte-exact previous native guide from the paired 7f7c2ee9 package. As
// with 4.6.1, require the whole approved tree, not a self-asserted manifest.
const EARLIER: [&str; 2] = [
    "b1bf0796e37520e5709eb201f14d4626461158684d825cf9469ebd6779d11afe",
    "bdac36ef366af4353b01ff868866ab50ff0630e3427a26efcb535c8a75ef7e2c",
];
macro_rules! guide {
    ($($file:literal),+ $(,)?) => { &[$(($file, include_bytes!(concat!("../../agent-skill/",$file)))),+] }
}
const GUIDE: &[(&str, &[u8])] = guide!(
    "SKILL.md",
    "references/agent-setup.md",
    "references/asset-adoption.md",
    "references/catalog-workflow.md",
    "references/dynamic-transactions.md",
    "references/existing-project-adoption.md",
    "references/new-project-workflow.md",
    "references/tool-discovery.md",
    "references/transaction-semantics.md",
    "references/verification.md",
);
fn fingerprint<'a>(files: impl IntoIterator<Item = (&'a str, &'a [u8])>) -> String {
    let mut hash = Sha256::new();
    for (name, body) in files {
        hash.update(name);
        hash.update([0]);
        hash.update(body);
        hash.update([0]);
    }
    format!("{:x}", hash.finalize())
}
fn manifest(digest: &str) -> Value {
    json!({"schemaVersion":1,"product":NAME,"sourceFingerprint":digest,
        "files":GUIDE.iter().map(|(n,_)|*n).collect::<Vec<_>>()})
}

fn describe(client: &str) -> Result<(&'static str, &'static str)> {
    match client {
        "codex" => Ok(("Codex", ".agents")),
        "claude" => Ok(("Claude Code", ".claude")),
        "cursor" => Ok(("Cursor", ".cursor")),
        _ => Err("Choose codex, claude or cursor.".into()),
    }
}
fn home() -> Result<PathBuf> {
    let key = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    let home = std::env::var_os(key)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute() && p.parent().is_some())
        .ok_or("No absolute user home.")?;
    local_dir(&home)
}
fn documents(folder: &Path) -> Result<String> {
    local_dir(folder)?;
    let mut files: HashSet<_> = GUIDE.iter().map(|(n, _)| n.to_string()).collect();
    files.insert(RECORD.into());
    let mut dirs = HashSet::from([String::from("references")]);
    scan(folder, "", &mut files, &mut dirs)?;
    if !files.is_empty() || !dirs.is_empty() {
        return Err("Incomplete client guide.".into());
    }
    let bytes: Vec<_> = GUIDE
        .iter()
        .map(|(name, _)| read_small(&folder.join(name), 256 * 1024))
        .collect::<Result<_>>()?;
    let digest = fingerprint(
        GUIDE
            .iter()
            .zip(&bytes)
            .map(|((name, _), b)| (*name, b.as_slice())),
    );
    let saved: Value = serde_json::from_slice(&read_small(&folder.join(RECORD), 4096)?)?;
    if saved != manifest(&digest) {
        return Err("Guide or manifest changed.".into());
    }
    Ok(digest)
}
// Only inspect the known guide and its fixed recovery slot. No recursive home scan.
struct Place {
    app: PathBuf,
    target: PathBuf,
    vault: PathBuf,
    prior: PathBuf,
}
impl Place {
    fn new(home: &Path, client: &str) -> Result<Self> {
        let (_, folder) = describe(client)?;
        let app = local_dir(home)?.join(folder);
        let vault = app.join(".utm-skill-recovery");
        let target = app.join("skills").join(NAME);
        let prior = vault.join("previous");
        let place = Self {
            app,
            target,
            prior,
            vault,
        };
        place.check()?;
        Ok(place)
    }
    fn check(&self) -> Result<()> {
        for dir in [&self.app, self.target.parent().unwrap(), &self.vault] {
            if present(dir)? {
                local_dir(dir).map_err(|_|"The client path must contain only ordinary local directories. Linked folders are left unchanged.")?;
            }
        }
        Ok(())
    }
    fn kind(&self, path: &Path, expected: &str) -> Result<(&'static str, String)> {
        if !present(path)? {
            return Ok(("absent", String::new()));
        }
        Ok(match documents(path) {
            Ok(pin) if pin == expected => ("current", pin),
            Ok(pin) if LEGACY.contains(&pin.as_str()) => ("legacy", pin),
            Ok(pin) if EARLIER.contains(&pin.as_str()) => ("earlier", pin),
            _ => ("protected", String::new()),
        })
    }
    fn status(&self, client: &str) -> Result<Value> {
        self.check()?;
        let digest = fingerprint(GUIDE.iter().copied());
        let (kind, active) = self.kind(&self.target, &digest)?;
        let (prior, old) = self.kind(&self.prior, &digest)?;
        let action = match (kind, prior) {
            ("absent", "absent") => "install",
            ("legacy", "absent") => "update",
            ("earlier", "absent" | "legacy") => "update",
            ("absent" | "current", "legacy" | "earlier") => "restore",
            ("current", "absent") => "remove",
            _ => "",
        };
        let label = describe(client)?.0;
        let destination = self
            .target
            .to_str()
            .ok_or("Client directory is not valid Unicode.")?;
        let state = json!([
            client,
            destination,
            kind,
            prior,
            active,
            old,
            digest,
            action
        ]);
        Ok(
            json!({"client":client,"label":label,"targetPath":destination,"state":kind,"backup":prior,
            "recoveryPath":self.vault,"action":action,"review":hash(state.to_string().as_bytes()),"fingerprint":digest,
            "files":GUIDE.iter().map(|(n,b)|json!({"path":n,"bytes":b.len()})).collect::<Vec<_>>(),
            "installedFingerprint":active,"backupFingerprint":old,
            "installed":matches!(kind,"current"|"legacy"|"earlier"),"upToDate":kind=="current"}),
        )
    }
    fn install(&self, digest: &str) -> Result<PathBuf> {
        let temp = new_pending(&self.vault, "install")?;
        private_dir(&temp.join("references"))?;
        for (name, bytes) in GUIDE {
            write_new(&temp.join(name), bytes)?;
        }
        write_new(&temp.join(RECORD), manifest(digest).to_string().as_bytes())?;
        flush_dir(&temp.join("references"))?;
        flush_dir(&temp)?;
        if documents(&temp)? != digest {
            return Err("The staged guide did not verify.".into());
        }
        Ok(temp)
    }
    fn apply(&self, client: &str, action: &str, review: &str) -> Result<Value> {
        let check = || -> Result<Value> {
            let s = self.status(client)?;
            if action.is_empty() || s["action"] != action || s["review"] != review {
                return Err(
                    "The guide or installation changed. Review it again before continuing.".into(),
                );
            }
            Ok(s)
        };
        let s = check()?; // No directories or locks are created before the reviewed state matches.
        ensure_dirs(&self.vault)?;
        ensure_dirs(self.target.parent().unwrap())?;
        let lock = self.vault.join("writer.lock");
        if !present(&lock)? {
            write_new(&lock, b"UTM guide 1\n")?;
        }
        if read_small(&lock, 32)? != b"UTM guide 1\n" {
            return Err("Unexpected agent recovery folder.".into());
        }
        let guard = File::options().read(true).write(true).open(lock)?;
        guard
            .try_lock()
            .map_err(|_| "Another UTM window is updating this guide.")?;
        let digest = text(&s["fingerprint"]);
        let incoming = match action {
            "install" | "update" => Some(self.install(digest)?),
            "restore" => Some(self.prior.clone()),
            "remove" => None,
            _ => return Err("Invalid guide operation.".into()),
        };
        let backup = match action {
            "update" if s["backup"] == "absent" => Some(self.prior.clone()),
            "update" => Some(new_pending(&self.vault, "retained")?.join(NAME)),
            "restore" | "remove" if s["state"] == "current" => {
                Some(new_pending(&self.vault, "retained")?.join(NAME))
            }
            _ => None,
        };
        check()?;
        if let Some(saved) = &backup {
            if present(saved)? {
                return Err("Recovery position already exists.".into());
            }
            fs::rename(&self.target, saved)?;
            let (retained_kind, retained_digest) = self.kind(saved, digest)?;
            if retained_kind != s["state"] || retained_digest != s["installedFingerprint"] {
                if !present(&self.target)? {
                    fs::rename(saved, &self.target)?;
                }
                return Err(
                    "Client guide changed while being archived. No new files installed.".into(),
                );
            }
            flush_dir(saved.parent().unwrap())?;
        }
        if let Some(stage) = incoming {
            let publish = || -> Result<()> {
                self.check()?;
                let want = if action == "restore" {
                    text(&s["backupFingerprint"])
                } else {
                    digest
                };
                if present(&self.target)? || documents(&stage)? != want {
                    return Err("Guide changed before activation.".into());
                }
                fs::rename(stage, &self.target)?;
                Ok(())
            };
            if let Err(e) = publish() {
                if let Some(p) = &backup {
                    if !present(&self.target)? {
                        fs::rename(p, &self.target)?;
                    }
                }
                return Err(e);
            }
        }
        flush_dir(self.target.parent().unwrap())?;
        flush_dir(&self.vault)?;
        let mut after = self.status(client)?;
        let expected = match action {
            "restore" => text(&s["backup"]),
            "remove" => "absent",
            _ => "current",
        };
        let expected_pin = match action {
            "restore" => text(&s["backupFingerprint"]),
            "remove" => "",
            _ => digest,
        };
        if after["state"] != expected || after["installedFingerprint"] != expected_pin {
            return Err(
                "The guide could not be verified. Keep the recovery folder and inspect again."
                    .into(),
            );
        }
        after["changed"] = json!(true);
        after["retained"] = json!(backup);
        Ok(after)
    }
}
pub fn status(client: &str) -> Result<Value> {
    Place::new(&home()?, client)?.status(client)
}
pub fn apply(client: &str, action: &str, review: &str) -> Result<Value> {
    Place::new(&home()?, client)?.apply(client, action, review)
}
pub fn read(name: &str) -> Result<Value> {
    let (_, bytes) = GUIDE
        .iter()
        .find(|(key, _)| *key == name)
        .ok_or("Choose a document from the UTM guide.")?;
    Ok(json!({"path":name,"body":std::str::from_utf8(bytes)?}))
}
pub fn location(client: &str, review: &str) -> Result<PathBuf> {
    let place = Place::new(&home()?, client)?;
    let v = place.status(client)?;
    if v["review"] != review || v["installed"] != true {
        return Err("Review a verified installation first.".into());
    }
    Ok(place.target)
}
