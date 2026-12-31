//! Local preferences never enter Verse, an agent request, or a portable file path.
//! Scope them to the selected descriptor and managed filename on this computer.
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use utm_desktop::{
    model::Draft,
    utm::{
        catalog::Result,
        edit::{list, rows, text},
        json, Value,
    },
};

#[derive(Clone, Default)]
pub struct Options {
    file: Option<PathBuf>,
    workflow: Option<bool>,
    pub keep_draft: bool,
    reviewed: Vec<String>,
    legacy: Value,
    error: bool,
}

fn sha(input: &[u8]) -> String {
    format!("{:x}", Sha256::digest(input))
}
type Index<'a> = std::collections::HashMap<&'a str, &'a Value>;
fn index(d: &Draft) -> Index<'_> {
    rows(&d.data)
        .into_iter()
        .map(|(r, _)| (text(&r["id"]), r))
        .collect()
}
fn signature(d: &Draft, items: &Index<'_>, warning: &Value) -> String {
    // Tie acknowledgment to both the rule and its current input. A reworded
    // description has to be checked again even when the Verse key is unchanged.
    let item = items.get(text(&warning["id"])).copied().unwrap_or(&d.data);
    let mut value = item;
    for key in text(&warning["field"]).split('.') {
        if let Some(next) = value.get(key) {
            value = next
        } else {
            value = item;
            break;
        }
    }
    sha(json!([warning, value]).to_string().as_bytes())
}
fn summary(v: &Value) -> Value {
    let cfg = &v["config"];
    if !cfg.is_object() {
        return Value::Null;
    }
    json!({"workflow":cfg["enableVerseWorkflowServer"].as_bool(),"automaticBackup":cfg["autoBackup"].as_bool(),
      "dismissed":list(&v["dismissedWarnings"]).filter(|s|s.is_string()).count()})
}
impl Options {
    pub fn open(dir: &Path, project: Option<&Path>, d: &Draft) -> Self {
        let prefs = if d.preferences.is_object() {
            &d.preferences
        } else {
            &d.portable_options
        };
        let mut result = Self {
            legacy: summary(prefs),
            ..Self::default()
        };
        result.workflow = result.legacy["workflow"].as_bool();
        if let Some(p) = project {
            let mut scope = p.as_os_str().as_encoded_bytes().to_vec();
            scope.push(0);
            scope.extend_from_slice(d.managed_filename().as_bytes());
            let path = dir.join(format!("project-{}.json", sha(&scope)));
            match fs::symlink_metadata(&path) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Ok(m) if m.is_file() && m.len() <= 131072 => {
                    if result.read(&path).is_err() {
                        result.error = true;
                    }
                }
                _ => result.error = true,
            }
            result.file = Some(path);
        }
        result
    }
    fn read(&mut self, p: &Path) -> Result<()> {
        let v = utm_desktop::utm::parse_fields(&fs::read_to_string(p)?)?;
        let workflow = v["workflow"].as_bool().ok_or("Missing compile setting.")?;
        let ids = v["reviewed"].as_array().ok_or("Missing review records.")?;
        if v["format"] != "utm.project-options.1"
            || ids.len() > 1024
            || !ids
                .iter()
                .all(|s| text(s).len() == 64 && text(s).bytes().all(|c| c.is_ascii_hexdigit()))
        {
            return Err("Invalid project preferences.".into());
        }
        if self.legacy.is_null() && v["legacy"].is_object() {
            let old = &v["legacy"];
            self.legacy = json!({"workflow":old["workflow"].as_bool(),"automaticBackup":old["automaticBackup"].as_bool(),
                "dismissed":old["dismissed"].as_u64().unwrap_or_default()});
        }
        self.workflow = Some(workflow);
        self.keep_draft = v["keepDraft"] == true;
        self.reviewed = ids.iter().map(|i| text(i).to_owned()).collect();
        Ok(())
    }
    pub fn can_compile(&self) -> bool {
        !self.error && self.workflow.unwrap_or(true)
    }
    pub fn save(&self) -> Result<()> {
        let Some(file) = &self.file else {
            return Ok(());
        };
        if self.error {
            return Err("Project preferences need repair before saving.".into());
        }
        let data = json!({"format":"utm.project-options.1","workflow":self.can_compile(),"keepDraft":self.keep_draft,
          "legacy":self.legacy,"reviewed":self.reviewed})
        .to_string();
        let temp = file.with_extension(format!("{}.tmp", std::process::id()));
        let mut opts = fs::OpenOptions::new();
        opts.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&temp)?;
        let written = (|| -> Result<()> {
            f.write_all(data.as_bytes())?;
            f.sync_all()?;
            drop(f);
            if file.symlink_metadata().is_ok_and(|m| !m.is_file()) {
                return Err("Unexpected project settings link.".into());
            }
            fs::rename(&temp, file)?;
            Ok(())
        })();
        if written.is_err() {
            let _ = fs::remove_file(temp);
        }
        written
    }
    pub fn export(&self, d: &mut Draft) {
        if self.file.is_none() {
            return;
        }
        d.portable_options["config"]["enableVerseWorkflowServer"] = json!(self.can_compile());
        if let Some(backup) = self.legacy["automaticBackup"].as_bool() {
            d.portable_options["config"]["autoBackup"] = json!(backup);
        }
    }
    pub fn view(&self) -> Value {
        json!({"saved":self.file.is_some(),"keepDraft":self.keep_draft,"workflow":self.can_compile(),"error":self.error,"legacy":self.legacy})
    }
    pub fn annotate(&self, d: &Draft, validation: &mut Value) {
        if let Some(warnings) = validation["warnings"].as_array_mut() {
            if warnings.is_empty() {
                return;
            }
            let items = index(d);
            for w in warnings {
                let key = signature(d, &items, w);
                w["reviewed"] = json!(self.reviewed.contains(&key));
                w["reviewKey"] = json!(key);
            }
        }
    }
    pub fn update(&mut self, d: &Draft, msg: &Value) -> Result<()> {
        let mut next = self.clone();
        let value = msg["enabled"].as_bool().ok_or("Choose on or off.")?;
        match text(&msg["op"]) {
            "workflowSetting" if self.file.is_some() => next.workflow = Some(value),
            "retainDraft" if self.file.is_some() => next.keep_draft = value,
            "reviewWarning" => {
                let key = text(&msg["key"]);
                let report = utm_desktop::utm::edit::validate(&d.data);
                let items = index(d);
                if !list(&report["warnings"]).any(|i| signature(d, &items, i) == key) {
                    return Err(
                        "This suggestion is no longer current. Review validation again.".into(),
                    );
                }
                next.reviewed.retain(|i| i != key);
                if value {
                    if next.reviewed.len() >= 1024 {
                        next.reviewed.remove(0);
                    }
                    next.reviewed.push(key.to_owned())
                }
            }
            _ => return Err("Select a project to change the compile setting.".into()),
        }
        next.save()?;
        *self = next;
        Ok(())
    }
}
