//! An append-only local choice. It is deliberately not an autostart mechanism.
//! Even a damaged current build must allow rollback to an intact previous one.
use super::*;

const FIRST: &str = "initial";
const EVENT: &str = "choice.json";
#[derive(Clone)]
struct Choice {
    head: String,
    count: usize,
    selected: String,
    previous: String,
    high: String,
    high_pin: String,
    rollback: bool,
}
impl Default for Choice {
    fn default() -> Self {
        Self {
            head: FIRST.into(),
            count: 0,
            selected: String::new(),
            previous: String::new(),
            high: String::new(),
            high_pin: String::new(),
            rollback: false,
        }
    }
}
fn slot(dir: &Path, n: usize) -> PathBuf {
    dir.join(format!("selection-{n:08}"))
}
fn verify(dir: &Path, id: &str) -> Result<Value> {
    inspect(&dir.join(pin(id)?).join(MANIFEST), id)
}
impl Choice {
    fn next(&self, undo: bool, selected: &str, v: &str) -> Result<(Self, Vec<u8>)> {
        if self.count >= 10000 {
            return Err(
                "Update history limit reached. Keep the existing store for recovery.".into(),
            );
        }
        if !selected.is_empty() {
            pin(selected)?;
        }
        if undo {
            if self.count == 0 || self.rollback || self.previous != selected {
                return Err("No previous choice to restore.".into());
            }
        } else {
            let candidate = version(v)?;
            if self.selected == selected {
                return Err("Package is already selected.".into());
            }
            if !self.high.is_empty() {
                let high = version(&self.high)?;
                if candidate < high || candidate == high && self.high_pin != selected {
                    return Err("Version rollback or a different payload for the same release requires explicit recovery.".into());
                }
            }
        }
        let bytes = serde_json::to_vec(
            &json!({"format":"utm.choice.1","sequence":self.count+1,"head":self.head,
            "from":self.selected,"selected":selected,"version":v,"rollback":undo}),
        )?;
        let mut next = self.clone();
        next.count += 1;
        next.head = hash(&bytes);
        next.previous = if undo {
            String::new()
        } else {
            self.selected.clone()
        };
        next.selected = selected.to_owned();
        next.rollback = undo;
        if !undo {
            next.high = v.to_owned();
            next.high_pin = selected.to_owned();
        }
        Ok((next, bytes))
    }
    fn read(dir: &Path) -> Result<Self> {
        let mut current = Self::default();
        let mut count = 0usize;
        for item in fs::read_dir(dir)? {
            if item?
                .file_name()
                .to_string_lossy()
                .starts_with("selection-")
            {
                count += 1;
                if count > 10000 {
                    return Err("Invalid update store history length.".into());
                }
            }
        }
        for n in 1..=count {
            let folder = slot(dir, n);
            local_dir(&folder)?;
            let raw = read_small(&folder.join(EVENT), 2048)?;
            let event: Value = serde_json::from_slice(&raw)?;
            let (next, canonical) = current.next(
                event["rollback"] == true,
                text(&event["selected"]),
                text(&event["version"]),
            )?;
            if raw != canonical {
                return Err(
                    "Changed or discontinuous update history. Retain your previous package.".into(),
                );
            }
            current = next;
        }
        Ok(current)
    }
    fn summary(&self, dir: &Path) -> Value {
        let inspect_slot = |id: &str| -> Value {
            if id.is_empty() {
                return Value::Null;
            }
            match verify(dir, id) {
                Ok(mut data) => {
                    data["desktopPath"] = json!(dir.join(id).join(GUI));
                    data["cliPath"] = json!(dir.join(id).join(CLI));
                    data
                }
                Err(e) => json!({"verified":false,"manifestSha256":id,"error":e.to_string()}),
            }
        };
        let current = inspect_slot(&self.selected);
        let previous = inspect_slot(&self.previous);
        json!({"format":"utm.update-status.1","head":self.head,"sequence":self.count,"selected":current,"previous":previous,
            "canRollback":self.count>0&&!self.rollback&&(previous.is_null()||previous["verified"]==true),
            "highestSelected":self.high,"runningVersion":VERSION,"autoUpdate":false,"started":false})
    }
    fn write(&self, dir: &Path, undo: bool, id: &str, ver: &str) -> Result<Value> {
        let (next, bytes) = self.next(undo, id, ver)?;
        let working = new_pending(dir, "selection")?;
        write_new(&working.join(EVENT), &bytes)?;
        flush_dir(&working)?;
        let path = slot(dir, next.count);
        if present(&path)? {
            return Err("The selection changed. Review it again.".into());
        }
        fs::rename(working, path)?;
        flush_dir(dir)?;
        let actual = Self::read(dir)?;
        if next.head != actual.head {
            return Err("Local package selection changed. Check update status.".into());
        }
        Ok(actual.summary(dir))
    }
}

pub fn status(store: &Path) -> Result<Value> {
    if !present(store)? {
        return Ok(Choice::default().summary(store));
    }
    let (dir, _lock) = open_store(store, false)?;
    Ok(Choice::read(&dir)?.summary(&dir))
}
/// Optimistic concurrency protects a user's decision from a stale application
/// window, including the sequence A → B → A.
pub fn select(store: &Path, expected: &str, head: &str) -> Result<Value> {
    let (dir, _lock) = open_store(store, false)?;
    let previous = Choice::read(&dir)?;
    if previous.head != head {
        return Err("The selected package changed. Review it again.".into());
    }
    let data = verify(&dir, expected)?;
    let v = text(&data["version"]);
    if version(v)? < version(VERSION)? {
        return Err("Use recovery to return to a previous build.".into());
    }
    if previous.selected == expected {
        return Ok(previous.summary(&dir));
    }
    if !previous.selected.is_empty() {
        verify(&dir, &previous.selected)?;
    }
    previous.write(&dir, false, expected, v)
}
pub fn rollback(store: &Path, expected: &str, head: &str) -> Result<Value> {
    let (dir, _lock) = open_store(store, false)?;
    let current = Choice::read(&dir)?;
    if current.head != head || current.selected != pin(expected)? {
        return Err("The recovery choice is stale. Check update status.".into());
    }
    let v = if current.previous.is_empty() {
        Value::Null
    } else {
        verify(&dir, &current.previous)?
    };
    current.write(&dir, true, &current.previous, text(&v["version"]))
}
