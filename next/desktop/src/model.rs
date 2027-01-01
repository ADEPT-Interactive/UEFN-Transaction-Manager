use std::{fs::OpenOptions, io::Write, path::Path};
use utm::{
    catalog::{self, Result},
    edit, json, Value,
};

#[derive(Default, Clone)]
pub struct Draft {
    pub data: Value,
    pub label: String,
    pub selection: String,
    undo: Vec<(Value, bool)>,
    redo: Vec<(Value, bool, Value)>,
    reference_draft: Option<(Value, bool)>,
    opening: Option<(Value, bool)>,
    timeline: Vec<Value>,
    pub dirty: bool,
    pub store_binding: bool,
    pub preferences: Value,
    pub portable_options: Value,
    pub editor: utm::assets::EditorLink,
    managed: Option<std::path::PathBuf>,
    baseline: Vec<u8>,
    project: Option<(std::path::PathBuf, Vec<u8>)>,
    pub revision: u64,
    pub saved_revision: u64,
    batches: Vec<Value>,
}
impl Draft {
    /// Only the legacy parent receives this reply on its inherited pipe.
    pub fn review_proof(&self, challenge: &str) -> Result<Value> {
        use sha2::{Digest, Sha256};
        if challenge.len() != 64
            || !challenge.bytes().all(|b| b.is_ascii_hexdigit())
            || self.revision != 0
            || self.dirty
            || !self.preferences.is_object()
        {
            return Err("Expected a newly reopened migration snapshot".into());
        }
        let raw: Value = utm::parse_fields(std::str::from_utf8(&self.baseline)?)?;
        if raw["format"] != "utm5.snapshot.1"
            || raw["preferences"] != self.preferences
            || raw["catalog"] != self.data
        {
            return Err("Snapshot changed".into());
        }
        let generated = self.preview()?;
        catalog::verify_snapshot_source(&self.baseline, generated.as_bytes())?;
        let hash = |bytes: &[u8]| format!("{:x}", Sha256::digest(bytes));
        Ok(
            json!({"challenge":challenge,"snapshot":hash(&self.baseline),"verse":hash(generated.as_bytes()),"pid":std::process::id()}),
        )
    }
    pub fn preview(&self) -> Result<String> {
        if self.data["schemaVersion"] == 4 && self.data["storefrontMembership"].is_object() {
            let result =
                utm::verse::generate_for(&self.data, self.store_binding, self.managed_filename())?;
            return Ok(result["verse"]
                .as_str()
                .ok_or("No managed preview")?
                .to_string());
        }
        let result = utm::verse::preview(&self.data)?;
        let mut code = result["verse"]
            .as_str()
            .ok_or("Validate the catalog before previewing Verse.")?
            .to_owned();
        if let Some(methods) = result["dynamicPurchaseMethods"]
            .as_array()
            .filter(|m| !m.is_empty())
        {
            code += "\n# Device method excerpts for review\n";
            for method in methods {
                code += "\n";
                code += edit::text(method);
            }
        }
        Ok(code)
    }
    pub fn resume(project: &Path, snapshot: &Path, expected: &str) -> Result<Self> {
        let old = Self::open(snapshot)?;
        let proof = old.review_proof(&"0".repeat(64))?;
        let mut current = Self::open_target(project, old.managed_filename())?;
        use sha2::{Digest, Sha256};
        if current.project.is_none()
            || current.first_source()
            || !current.source_current()?
            || proof["snapshot"] != expected
            || old.data != current.data
            || old.store_binding != current.store_binding
            || proof["verse"] != format!("{:x}", Sha256::digest(&current.baseline))
        {
            return Err("Project and reviewed snapshot no longer match".into());
        }
        current.preferences = old.preferences;
        Ok(current)
    }
    pub fn open(path: &Path) -> Result<Self> {
        Self::open_target(path, utm::verse::DEFAULT_FILE)
    }
    pub fn open_target(path: &Path, target: &str) -> Result<Self> {
        let target = utm::verse::validate_filename(target)?;
        if path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("uefnproject"))
        {
            let path = &path.canonicalize()?;
            let descriptor = catalog::read(path)?;
            let report =
                utm::host::discover_for(path.parent().ok_or("Missing project directory")?, target)?;
            let row = edit::list(&report["projects"])
                .find(|r| r["project"].as_str().is_some_and(|p| Path::new(p) == path))
                .ok_or("Select the project descriptor again")?;
            if row["managed"].is_null() {
                let content = std::path::Path::new(
                    row["content"]
                        .as_str()
                        .ok_or("No project Content directory found.")?,
                );
                if !content
                    .canonicalize()?
                    .starts_with(path.parent().unwrap().canonicalize()?)
                {
                    return Err("External Content requires direct selection".into());
                }
                let mut draft = Self::empty(
                    path.file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                );
                let new_file = content.canonicalize()?.join(target);
                if !matches!(new_file.symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound)
                {
                    return Err("The managed file is not an absent, safe target.".into());
                }
                if target != utm::verse::DEFAULT_FILE
                    && content.join(utm::verse::DEFAULT_FILE).try_exists()?
                {
                    return Err("An existing default managed file is present. Open it instead of creating a duplicate device.".into());
                }
                draft.managed = Some(new_file);
                draft.project = Some((path.clone(), descriptor));
                return Ok(draft);
            }
            let managed = Path::new(
                row["managed"]
                    .as_str()
                    .ok_or("No managed_transactions.verse in this project's Content directory")?,
            );
            if !managed
                .canonicalize()?
                .starts_with(path.parent().unwrap().canonicalize()?)
            {
                return Err("External managed path requires direct selection".into());
            }
            if !managed.symlink_metadata()?.is_file() {
                return Err("Managed file must not be a link".into());
            }
            if managed.parent().ok_or("Missing folder")?.canonicalize()?
                != managed.canonicalize()?.parent().ok_or("Missing Content")?
            {
                return Err("The managed source is outside the project's Content folder.".into());
            }
            let mut d = Self::open(managed)?;
            if utm::verse::source_options(&d.baseline)?.0 != target {
                return Err("The filename differs from the managed Verse header. Open the file directly to inspect it.".into());
            }
            d.project = Some((path.clone(), descriptor));
            d.label = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            return Ok(d);
        }
        if path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("verse"))
            && !path.symlink_metadata()?.is_file()
        {
            return Err("Select a regular managed source, not a link.".into());
        }
        let bytes = catalog::read(path)?;
        let input = utm::preset::authoring(&bytes)?;
        let data = input.data;
        let preferences = input.preferences;
        let mut portable_options = input.portable;
        let store_binding = input.binding;
        // Preserve the header on a standalone snapshot, even when no separate
        // project-local preference export was available.
        if path
            .extension()
            .is_none_or(|s| !s.eq_ignore_ascii_case("verse"))
            && input.target != utm::verse::DEFAULT_FILE
        {
            portable_options["config"]["targetVerseFileName"] = json!(input.target);
        }
        catalog::editable_shape(&data)?;
        Ok(Self {
            data,
            store_binding,
            preferences,
            portable_options,
            managed: if path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("verse"))
            {
                Some(path.canonicalize()?)
            } else {
                None
            },
            baseline: bytes,
            label: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            ..Self::default()
        })
    }
    pub fn empty(label: String) -> Self {
        Self {
            label,
            data: json!({"schemaVersion":4,"entitlements":[],"bundles":[],"retiredVerseKeys":[],"storefrontMembership":{"allOffers":[],"focused":[]},"generatedModuleConfiguration":{"assetFolderName":"EntitlementIcons","deviceClassName":"managed_transactions_device","infoModuleName":"ManagedEntitlementInfo","entitlementsModuleName":"ManagedEntitlements","offersModuleName":"ManagedOffers","pricesModuleName":"ManagedTransactionPrices"}}),
            ..Self::default()
        }
    }
    pub fn sample() -> Self {
        Self {
            data: parse_sample(),
            label: "Sample island".into(),
            ..Self::default()
        }
    }
    pub fn rows(&self, query: &str) -> Vec<(String, String)> {
        let query = query.to_lowercase();
        edit::rows(&self.data)
            .into_iter()
            .filter_map(|(r, p)| {
                let name = edit::text(&r["name"]);
                let key = edit::text(&r["verseKey"]);
                if !format!("{name} {key}").to_lowercase().contains(&query) {
                    return None;
                }
                let kind = if !std::ptr::eq(r, p) {
                    "Alternate offer"
                } else if r.get("items").is_some() {
                    "Bundle"
                } else if r["itemType"] == "consumable" {
                    "Consumable"
                } else {
                    "Durable"
                };
                Some((
                    edit::text(&r["id"]).into(),
                    format!("{name}\t{kind}\t{} VB", r["priceVBucks"]),
                ))
            })
            .collect()
    }
    pub fn selected(&self) -> Option<(&Value, &Value)> {
        edit::rows(&self.data)
            .into_iter()
            .find(|(r, _)| r["id"] == self.selection)
    }
    pub fn apply(&mut self, name: &str, price: &str, short: &str, description: &str) -> Result<()> {
        let (r, p) = self.selected().ok_or("Choose a record first.")?;
        let group = if !std::ptr::eq(r, p) {
            "alternateOffers"
        } else if r.get("items").is_some() {
            "bundles"
        } else {
            "entitlements"
        };
        if name.trim().is_empty() || name.chars().count() > 50 {
            return Err("Use a display name of 1–50 characters.".into());
        }
        if short.trim().is_empty() || short.chars().count() > 100 {
            return Err("Use a short description of 1–100 characters.".into());
        }
        if description.trim().is_empty() || description.chars().count() > 500 {
            return Err("Use a description of 1–500 characters.".into());
        }
        let price = price
            .parse::<u64>()
            .ok()
            .filter(|n| (50..=5000).contains(n) && n % 50 == 0)
            .ok_or("Enter 50–5,000 V-Bucks in steps of 50.")?;
        let ops = json!([{"op":"update","id":self.selection,"group":group,"parentId":p["id"],
            "value":{"name":name,"priceVBucks":price,"shortDescription":short,"description":description}}]);
        self.transact(ops)
    }
    pub fn transact(&mut self, ops: Value) -> Result<()> {
        let mut result = edit::patch(self.data.clone(), &ops)?;
        if !result["catalog"].is_object() {
            return Err(crate::report::summary(&result["validation"]).into());
        }
        if self.data != result["catalog"] {
            self.commit(result["catalog"].take(), self.store_binding, ops);
        }
        Ok(())
    }
    /// Only the interactive inspector can commit a partial repair. A journal
    /// contains the single allowed operation, never an unchecked replacement.
    pub fn inspect_edit(&mut self, ops: Value) -> Result<()> {
        if edit::validate(&self.data)["draftValid"] == true {
            return self.transact(ops);
        }
        let items = ops.as_array().ok_or("Expected inspector changes.")?;
        if items.len() != 1 {
            return Err("Repair one record at a time in Validation.".into());
        }
        let op = &items[0];
        let mut result = edit::repair(self.data.clone(), op)?;
        self.commit(
            result["catalog"].take(),
            self.store_binding,
            json!({"format":"utm.repair.1","operation":op}),
        );
        Ok(())
    }
    pub fn managed_filename(&self) -> &str {
        self.managed_path()
            .and_then(Path::file_name)
            .and_then(|f| f.to_str())
            .or_else(|| self.preferences["config"]["targetVerseFileName"].as_str())
            .or_else(|| self.portable_options["config"]["targetVerseFileName"].as_str())
            .unwrap_or(utm::verse::DEFAULT_FILE)
    }
    pub(crate) fn apply_adoption(&mut self, request: &Value, expected: &Value) -> Result<()> {
        let file = self.managed_filename();
        let journal = utm::adoption::journal(request, file)?;
        let mut preview = utm::adoption::preview(&self.data, self.store_binding, file, &journal)?;
        if &preview["catalog"] != expected {
            return Err("The migration preview changed. Review again.".into());
        }
        if self.data == *expected {
            return Err("The draft already has these identities.".into());
        }
        self.commit(preview["catalog"].take(), self.store_binding, journal);
        Ok(())
    }
    fn commit(&mut self, data: Value, binding: bool, ops: Value) {
        self.redo.clear();
        self.reference_draft
            .get_or_insert_with(|| (self.data.clone(), self.store_binding));
        if self.managed.is_some() {
            self.batches.push(ops);
        }
        if self.undo.len() >= 8 {
            self.undo.remove(0);
        }
        self.undo
            .push((std::mem::replace(&mut self.data, data), self.store_binding));
        self.store_binding = binding;
        self.revision += 1;
        self.dirty = true;
    }
    pub fn replace_catalog(&mut self, data: Value, binding: bool) -> Result<()> {
        let data = utm::preset::replacement(&self.data, data)?;
        if self.data != data || self.store_binding != binding {
            let ops = json!({"format":"utm.preset.1","catalog":data});
            self.commit(data, binding, ops);
        }
        Ok(())
    }
    pub fn set_modules(&mut self, fields: &Value) -> Result<()> {
        if !self.first_source() && self.managed.is_some() {
            return Err("Existing projects retain published module names.".into());
        }
        let mut data = self.data.clone();
        data["generatedModuleConfiguration"] = utm::preset::config(fields)?;
        if self.managed.is_some() {
            self.replace_catalog(data, self.store_binding)
        } else {
            utm::verse::generate(&data, self.store_binding)?;
            if self.data != data {
                self.commit(data, self.store_binding, json!([]))
            }
            Ok(())
        }
    }
    pub fn preset_export(&self, path: &Path) -> Result<()> {
        let mut data = self.data.clone();
        let mut cfg = utm::preset::config(&data["generatedModuleConfiguration"])?;
        cfg["generateStorefrontBinding"] = json!(self.store_binding);
        cfg["targetVerseFileName"] = json!(self.managed_filename());
        for key in ["autoBackup", "enableVerseWorkflowServer"] {
            if let Some(v) = self.portable_options["config"][key]
                .as_bool()
                .or_else(|| self.preferences["config"][key].as_bool())
            {
                cfg[key] = json!(v);
            }
        }
        data["config"] = cfg;
        self.write_catalog(path, &data)
    }
    pub fn toggle_binding(&mut self) -> Result<()> {
        utm::verse::generate(&self.data, !self.store_binding)?;
        self.commit(self.data.clone(), !self.store_binding, json!([]));
        Ok(())
    }
    pub fn revert(&mut self) -> Result<bool> {
        let Some((old, binding)) = self.undo.pop() else {
            return Ok(false);
        };
        let ops = self.batches.pop().unwrap_or_default();
        self.revision += 1;
        self.redo.push((
            std::mem::replace(&mut self.data, old),
            self.store_binding,
            ops,
        ));
        self.store_binding = binding;
        self.dirty = if self.managed.is_some() {
            self.unsynced()
        } else {
            self.reference_draft
                .as_ref()
                .is_some_and(|(data, store)| self.data != *data || self.store_binding != *store)
        };
        if !self.dirty {
            self.saved_revision = self.revision;
        }
        Ok(true)
    }
    pub fn redo(&mut self) -> bool {
        let Some((new, binding, ops)) = self.redo.pop() else {
            return false;
        };
        self.undo
            .push((std::mem::replace(&mut self.data, new), self.store_binding));
        if self.managed.is_some() {
            self.batches.push(ops);
        }
        self.store_binding = binding;
        self.revision += 1;
        self.dirty = true;
        true
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    /// Compact summaries only. Keep file contents, client leases and secrets out of the ledger.
    pub fn record(&mut self, actor: &str, action: &str) {
        let time = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let previous = if action == "undo" {
            self.redo.last().map(|(v, b, _)| (v, *b))
        } else {
            self.undo.last().map(|(v, b)| (v, *b))
        };
        let changes = previous
            .and_then(|(v, b)| utm::review::catalog(v, b, &self.data, self.store_binding).ok())
            .unwrap_or_default();
        let affected:Vec<_>=edit::list(&changes["changes"]).take(10).map(|change|{
            let fields:Vec<_>=edit::list(&change["changes"]).take(10).map(|f|&f["field"]).collect();
            json!({"id":change["id"],"name":edit::text(&change["name"]).chars().take(90).collect::<String>(),"action":change["action"],"fields":fields})
        }).collect();
        if self.timeline.len() >= 100 {
            self.timeline.remove(0);
        }
        self.timeline.push(json!({"revision":self.revision,"at":time,"actor":actor,"operation":action,"affected":affected,"count":edit::list(&changes["changes"]).count()}));
    }
    pub fn review(&self, from_open: bool, code: bool) -> Result<Value> {
        let reference = if from_open {
            self.opening.as_ref().or(self.reference_draft.as_ref())
        } else {
            self.reference_draft.as_ref()
        };
        let (data, binding) = reference
            .map(|(v, b)| (v, *b))
            .unwrap_or((&self.data, self.store_binding));
        let mut change = utm::review::catalog(data, binding, &self.data, self.store_binding)?;
        change["timeline"] = json!(self.timeline);
        change["baseline"] = json!(if from_open {
            "opened"
        } else if self.managed.is_some() {
            "saved"
        } else {
            "opened"
        });
        if code {
            let saved = !from_open && self.managed.is_some();
            let original = if saved {
                std::str::from_utf8(&self.baseline)?
                    .trim_start_matches('\u{feff}')
                    .to_owned()
            } else {
                edit::text(
                    &utm::verse::generate_for(data, binding, self.managed_filename())?["verse"],
                )
                .into()
            };
            change["verse"] = utm::review::verse(&original, &self.preview()?)?;
            change["actualFile"] = json!(saved);
        }
        Ok(change)
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn unsynced(&self) -> bool {
        !self.batches.is_empty()
    }
    pub fn first_source(&self) -> bool {
        self.project.is_some() && self.baseline.is_empty()
    }
    pub fn bound_to(&self, descriptor: &Path) -> Result<bool> {
        let Some((path, _)) = &self.project else {
            return Ok(false);
        };
        Ok(path == &descriptor.canonicalize()?)
    }
    pub fn source_current(&self) -> Result<bool> {
        let Some(source) = self.managed_path() else {
            return Ok(false);
        };
        if let Some((path, original)) = &self.project {
            if catalog::read(path)? != *original {
                return Ok(false);
            }
            let discovery = utm::host::discover(path.parent().ok_or("Missing descriptor parent")?)?;
            let row = edit::list(&discovery["projects"])
                .find(|p| Path::new(edit::text(&p["project"])) == path)
                .ok_or("Project changed")?;
            let content =
                Path::new(row["content"].as_str().ok_or("Missing Content")?).canonicalize()?;
            if content.join(self.managed_filename()) != source
                || !content.starts_with(path.parent().ok_or("Missing descriptor directory")?)
            {
                return Ok(false);
            }
        }
        if self.first_source() {
            return Ok(
                matches!(source.symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound),
            );
        }
        Ok(source.symlink_metadata()?.is_file() && catalog::read(source)? == self.baseline)
    }
    /// Tie offline work to the descriptor and exact source bytes the author saw.
    /// A missing first file and an existing source are distinct inputs.
    pub fn opening_fingerprint(&self) -> Result<String> {
        use sha2::{Digest, Sha256};
        let (project, original) = self.project.as_ref().ok_or("Open a project first.")?;
        let source = self.managed_path().ok_or("Missing target.")?;
        let mut h = Sha256::new();
        for input in [
            project.as_os_str().as_encoded_bytes(),
            source.as_os_str().as_encoded_bytes(),
            original.as_slice(),
            self.baseline.as_slice(),
        ] {
            h.update((input.len() as u64).to_le_bytes());
            h.update(input);
        }
        Ok(format!("{:x}", h.finalize()))
    }
    pub fn managed_path(&self) -> Option<&Path> {
        self.managed.as_deref()
    }
    pub fn sync_to(&mut self, dir: &Path) -> Result<()> {
        if let Some((file, _)) = &self.project {
            self.editor.before_write(file)?;
        }
        let source = self
            .managed_path()
            .ok_or("Open a managed Verse file or UEFN project first.")?
            .to_owned();
        if self.batches.is_empty() {
            return Err("Apply an edit before syncing.".into());
        }
        let parent = dir
            .parent()
            .ok_or("Choose a private recovery location")?
            .canonicalize()?;
        if parent.ancestors().any(|p| {
            p.file_name()
                .is_some_and(|f| f.eq_ignore_ascii_case("Content"))
        }) {
            return Err("Keep recovery data outside Content.".into());
        }
        if !self.source_current()? {
            return Err("Source changed since opening. Export the draft and reload.".into());
        }
        if !self.first_source() {
            utm::assets::require(
                &self.data,
                source.parent().ok_or("Missing Content")?,
                "",
                false,
            )?;
        }
        let ops = json!({"format":"utm.draft.1","target":source,"store":self.store_binding,"batches":self.batches});
        let initial = if self.first_source() {
            Self::empty(self.label.clone()).data
        } else {
            catalog::parse(&self.baseline)?
        };
        let result = utm::sync::replay_for(initial, &ops["batches"], self.managed_filename())?;
        if result["catalog"] != self.data {
            return Err("Draft replay differs. Export a copy and review.".into());
        }
        if self.first_source() {
            utm::sync::initialize_with(
                &self.project.as_ref().ok_or("Missing project")?.0,
                &source,
                dir,
                &ops,
                &self.data,
                self.store_binding,
                &self.editor,
            )?;
            return self.reopen(&source);
        }
        std::fs::create_dir(dir)?;
        let journal = dir.join("operations.json");
        let backup = dir.join("original.utmbak");
        for (file, bytes) in [
            (&journal, ops.to_string().as_bytes()),
            (&backup, self.baseline.as_slice()),
        ] {
            let mut opts = OpenOptions::new();
            opts.create_new(true).write(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(0o600);
            }
            let mut out = opts.open(file)?;
            out.write_all(bytes)?;
            out.sync_all()?;
        }
        let plan = utm::sync::command("plan", &source, &journal, &backup)?;
        if plan["storefrontBinding"] != self.store_binding || plan["catalog"] != self.data {
            return Err("Binding or identity differs. Export separately for review.".into());
        }
        utm::sync::command("apply", &source, &journal, &backup)?;
        self.reopen(&source)
    }
    fn reopen(&mut self, source: &Path) -> Result<()> {
        let mut fresh = Self::open_target(
            self.project
                .as_ref()
                .map(|p| p.0.as_path())
                .unwrap_or(source),
            self.managed_filename(),
        )?;
        fresh.preferences = self.preferences.clone();
        fresh.editor = self.editor.clone();
        fresh.label = self.label.clone();
        fresh.selection = self.selection.clone();
        fresh.revision = self.revision + 1;
        fresh.saved_revision = fresh.revision;
        fresh.opening = self
            .opening
            .take()
            .or_else(|| self.reference_draft.take())
            .or_else(|| Some((self.data.clone(), self.store_binding)));
        fresh.timeline = std::mem::take(&mut self.timeline);
        *self = fresh;
        Ok(())
    }
    pub fn restore_from(&mut self, dir: &Path) -> Result<()> {
        let source = self
            .managed_path()
            .ok_or("Open the managed file first.")?
            .to_owned();
        if !self.source_current()? {
            return Err("Project or source changed. Reload before restoring.".into());
        }
        if dir.join("created.utmbak").try_exists()? {
            if self.project.is_none() {
                return Err("Open the original project descriptor to undo first creation.".into());
            }
            utm::sync::undo_initial(&source, dir)?;
            return self.reopen(&source);
        }
        utm::sync::command(
            "rollback",
            &source,
            &dir.join("operations.json"),
            &dir.join("original.utmbak"),
        )?;
        self.reopen(&source)
    }
    pub fn import_settings(&mut self, mut fields: Value, source: &str) -> Result<()> {
        let (file, _) = self
            .project
            .as_ref()
            .ok_or("Open the .uefnproject descriptor first.")?;
        if !self.source_current()? {
            return Err("Source changed. Reload the project.".into());
        }
        let content = self
            .managed_path()
            .and_then(Path::parent)
            .ok_or("Missing Content")?;
        let op = self.target()?;
        let kind = match edit::text(&op["group"]) {
            "bundles" => "bundle",
            "alternateOffers" => "alternate",
            _ => "primary",
        };
        let (_, expr) = crate::agent::adoption_patch(
            &self.data,
            &json!({"kind":kind,"id":op["id"],"parentId":op["parentId"]}),
        )?;
        fields["iconTexture"] = json!(expr);
        let mut proposed = self.clone();
        proposed.apply_details(fields)?;
        self.editor
            .editor_check(file, content, &json!({}), Some((source, &expr)))?;
        utm::assets::require(
            &json!({"entitlements":[{"iconTexture":expr}]}),
            content,
            "",
            false,
        )?;
        if !self.source_current()? {
            return Err("Project changed during import. Review Content before retrying.".into());
        }
        *self = proposed;
        Ok(())
    }
    pub fn settings_fields(
        &self,
        icon: &str,
        count: &str,
        duration: &str,
        codes: &str,
        families: &str,
        age: &str,
    ) -> Result<Value> {
        let mut fields = json!({"iconTexture":icon});
        let r = self.selected().ok_or("Choose an offer")?.0;
        if r["itemType"] == "consumable" {
            fields["maxCount"] = json!(count
                .parse::<u64>()
                .map_err(|_| "Use a whole number for max count")?);
        }

        fields["durationDescription"] = if duration.is_empty() {
            Value::Null
        } else {
            json!(duration)
        };
        let k = if r.get("itemType").is_some() {
            "offerRestrictions"
        } else {
            "restrictions"
        };
        let mut countries = Vec::new();
        for code in codes
            .split([',', '\n'])
            .map(str::trim)
            .filter(|c| !c.is_empty())
        {
            if code.len() != 2 || !code.bytes().all(|x| x.is_ascii_alphabetic()) {
                return Err("Use two-letter country codes such as US, CA".into());
            }
            let c = code.to_ascii_uppercase();
            if !countries.contains(&c) {
                countries.push(c);
            }
        }
        let mut platforms = Vec::new();
        for name in families.split(',').map(str::trim).filter(|n| !n.is_empty()) {
            let family = edit::PLATFORMS
                .into_iter()
                .find(|s| s.eq_ignore_ascii_case(name))
                .ok_or_else(|| {
                    format!("Supported platforms include {}", edit::PLATFORMS.join(", "))
                })?;
            if !platforms.contains(&family) {
                platforms.push(family);
            }
        }

        let age = if age.trim().is_empty() {
            None
        } else {
            Some(
                age.trim()
                    .parse::<u64>()
                    .map_err(|_| "Use a whole number for minimum age.")?,
            )
        };
        if age.is_some() || !platforms.is_empty() || !countries.is_empty() || r.get(k).is_some() {
            let mut v = r
                .get(k)
                .cloned()
                .unwrap_or_else(|| json!({"blockedPlatformFamilies":[]}));
            v["blockedCountryCodes"] = json!(countries);
            v["blockedPlatformFamilies"] = json!(platforms);
            if let Some(n) = age {
                v["minimumPurchaseAge"] = json!(n);
            } else if let Some(obj) = v.as_object_mut() {
                obj.remove("minimumPurchaseAge");
            }
            fields[k] = v;
        }

        Ok(fields)
    }
    pub fn apply_details(&mut self, fields: Value) -> Result<()> {
        let mut op = self.target()?;
        let flags = &fields["flags"];
        if flags["paidRandomItem"] == true
            && edit::text(&flags["paidRandomItemOdds"]).trim().is_empty()
        {
            return Err("Add the odds disclosure before enabling a paid random item.".into());
        }
        op["value"] = fields;
        self.transact(json!([op]))
    }
    pub fn target(&self) -> Result<Value> {
        let (r, p) = self.selected().ok_or("Select an offer")?;
        let group = if !std::ptr::eq(r, p) {
            "alternateOffers"
        } else if r.get("items").is_some() {
            "bundles"
        } else {
            "entitlements"
        };
        Ok(json!({"op":"update","id":r["id"],"parentId":p["id"],"group":group}))
    }
    pub fn reference(&self) -> Result<Value> {
        let op = self.target()?;
        Ok(match edit::text(&op["group"]) {
            "bundles" => json!({"bundleId":self.selection}),
            "alternateOffers" => {
                json!({"entitlementId":op["parentId"],"offerVerseKey":self.selected().unwrap().0["verseKey"]})
            }
            _ => json!({"entitlementId":self.selection}),
        })
    }
    pub fn membership(&mut self) -> Result<()> {
        let item = self.reference()?;
        let mut entries = self.data["storefrontMembership"]["allOffers"].clone();
        let a = entries.as_array_mut().ok_or("Missing storefront")?;
        if a.contains(&item) {
            a.retain(|r| r != &item)
        } else {
            a.push(item)
        }
        self.transact(json!([{"group":"allOffers","op":"set","value":entries}]))
    }
    pub fn group_actions(&self, group: &str) -> Result<Vec<(String, String, &'static str)>> {
        let item = self.reference()?;
        let (records, field) = match group {
            "bundles" => (&self.data["bundles"], "items"),
            "focused" => (&self.data["storefrontMembership"]["focused"], "entries"),
            _ => return Err("Choose bundles or storefronts".into()),
        };
        let mut choices = Vec::new();
        if group == "focused" {
            choices.push((
                "Create storefront with this offer".into(),
                String::new(),
                "create",
            ))
        }
        for row in edit::list(records) {
            let id = edit::text(&row["id"]);
            if id == self.selection {
                continue;
            }
            let name = edit::text(&row["name"]);
            let entries = &row[field];
            let found = edit::list(entries).enumerate().find(|(_, e)| {
                ["bundleId", "entitlementId", "offerVerseKey"]
                    .iter()
                    .all(|k| e[*k] == item[*k])
            });
            let mut choice = |label: &str, action: &'static str| {
                choices.push((format!("{name}   /   {label}"), id.to_string(), action))
            };
            if let Some((i, e)) = found {
                choice("Remove offer", "toggle");
                if i > 0 {
                    choice("Move up", "up")
                }
                if i + 1 < edit::list(entries).count() {
                    choice("Move down", "down")
                }
                if group == "bundles" {
                    if e.get("quantityBehavior").is_none() && row["dynamicRemaining"] != true {
                        choice(&format!("Increase quantity from {}", e["quantity"]), "more");
                        if e["quantity"].as_u64().unwrap_or_default() > 1 {
                            choice("Decrease quantity", "less")
                        }
                    } else {
                        choice("Use fixed quantity", "fixed")
                    }
                    if item["entitlementId"].is_string() {
                        if e["quantityBehavior"] != "runtime" {
                            choice("Calculate quantity at runtime", "runtime")
                        }
                        if edit::list(entries).count() == 1
                            && row["dynamicOffer"]["priceBehavior"] != "runtime"
                            && e["quantityBehavior"] != "fill-to-max"
                            && row["dynamicRemaining"] != true
                        {
                            choice("Fill remaining quantity", "fill-to-max")
                        }
                    }
                }
            } else {
                choice("Add offer", "toggle")
            }
            if group == "focused" {
                choice(
                    if row["generateTriggerBinding"] == true {
                        "Remove trigger binding"
                    } else {
                        "Add trigger binding"
                    },
                    "binding",
                );
            }
        }
        Ok(choices)
    }
    pub fn group_change(&mut self, group: &str, id: &str, action: &str) -> Result<()> {
        let mut item = self.reference()?;
        let (groups, field) = match group {
            "bundles" => (&self.data["bundles"], "items"),
            "focused" => (&self.data["storefrontMembership"]["focused"], "entries"),
            _ => return Err("Select a bundle or storefront".into()),
        };
        if action == "create" && group == "focused" {
            let mut n = 1;
            let key = loop {
                let k = format!("storefront_{n}");
                if !edit::list(groups).any(|g| g["id"] == k || g["verseKey"] == k)
                    && !edit::list(&self.data["retiredVerseKeys"]).any(|v| v == &k)
                    && !edit::rows(&self.data)
                        .iter()
                        .any(|(r, _)| r["id"] == k || r["verseKey"] == k)
                {
                    break k;
                }
                n += 1;
            };
            return self.transact(json!([{"op":"create","group":"focused","value":{"name":format!("Storefront {n}"),"id":key,"verseKey":key,"entries":[item],"generateTriggerBinding":true}}]));
        }
        let target = edit::list(groups)
            .find(|row| row["id"] == id)
            .ok_or("No matching group")?;
        if action == "binding" && group == "focused" {
            return self.transact(json!([{"op":"update","group":group,"id":id,"value":{"generateTriggerBinding":target["generateTriggerBinding"]!=true}}]));
        }
        let mut entries = target[field].clone();
        let a = entries.as_array_mut().ok_or("Missing entries")?;
        let i = a.iter().position(|e| {
            ["bundleId", "entitlementId", "offerVerseKey"]
                .iter()
                .all(|k| e[*k] == item[*k])
        });
        match (action, i) {
            ("toggle", Some(index)) => {
                if group == "bundles" && a.len() == 1 {
                    return Err("A bundle needs at least one item. Add another offer first.".into());
                }
                a.remove(index);
            }
            ("toggle", None) => {
                if group == "bundles" {
                    item["quantity"] = json!(1);
                }
                a.push(item);
            }
            ("more" | "less", Some(index)) if group == "bundles" => {
                let n = a[index]["quantity"].as_u64().ok_or("Invalid item count")?;
                if a[index].get("quantityBehavior").is_some() {
                    return Err("Choose fixed quantity first".into());
                }
                a[index]["quantity"] = json!(if action == "more" {
                    n + 1
                } else {
                    n.saturating_sub(1)
                });
            }
            ("fixed" | "runtime" | "fill-to-max", Some(index))
                if group == "bundles" && item["entitlementId"].is_string() =>
            {
                let entry = a[index].as_object_mut().ok_or("Invalid member")?;
                entry.remove("quantityBehavior");
                if action != "fixed" {
                    entry.insert("quantityBehavior".into(), json!(action));
                }
                if action == "fill-to-max" {
                    entry.insert("quantity".into(), json!(1));
                }
                return self.transact(json!([{"op":"update","group":group,"id":id,"value":{"items":entries,"dynamicRemaining":null}}]));
            }
            ("down", Some(index)) if index + 1 < a.len() => a.swap(index, index + 1),
            ("up", Some(index)) if index > 0 => a.swap(index, index - 1),
            _ => return Err("Choose an existing member and a valid adjustment.".into()),
        }
        self.transact(json!([{"op":"update","group":group,"id":id,"value":{(field):entries}}]))
    }
    pub fn remove(&mut self) -> Result<()> {
        let mut op = self.target()?;
        op["op"] = json!("delete");
        let item = self.reference()?;
        let mut entries = self.data["storefrontMembership"]["allOffers"].clone();
        entries
            .as_array_mut()
            .ok_or("Missing storefront")?
            .retain(|r| {
                r != &item
                    && !(op["group"] == "entitlements" && r["entitlementId"] == self.selection)
            });
        self.transact(json!([{"group":"allOffers","op":"set","value":entries},op]))
    }
    pub fn add(&mut self, kind: &str) -> Result<()> {
        let mut n = 1;
        let id = loop {
            let key = format!("{kind}_{n}");
            if !edit::rows(&self.data).into_iter().any(|(r, _)| {
                r["id"] == key || edit::text(&r["verseKey"]).eq_ignore_ascii_case(&key)
            }) && !edit::list(&self.data["retiredVerseKeys"])
                .any(|k| edit::text(k).eq_ignore_ascii_case(&key))
            {
                break key;
            }
            n += 1
        };
        let mut r = json!({"id":id,"verseKey":id,"name":format!("New {kind} {n}"),"priceVBucks":500,"description":"Describe this offer.","shortDescription":"New offer","iconTexture":format!("{}.Icon",edit::text(&self.data["generatedModuleConfiguration"]["assetFolderName"]))});
        let mut parent = Value::Null;
        let group = match kind {
            "bundle" => {
                let mut entry = self.reference()?;
                entry["quantity"] = json!(1);
                r["items"] = json!([entry]);
                "bundles"
            }
            "alternate" => {
                let op = self.target()?;
                if op["group"] == "bundles" {
                    return Err("Select an entitlement first".into());
                }
                parent = op["parentId"].clone();
                "alternateOffers"
            }
            "durable" | "consumable" => {
                r["itemType"] = json!(kind);
                r["maxCount"] = json!(if kind == "durable" { 1 } else { 10 });
                r["alternateOffers"] = json!([]);
                r["flags"] = json!({"paidArea":false,"paidRandomItem":false,"consequentialToGameplay":false,"paidRandomItemOdds":""});
                r["autoConsume"] = json!(false);
                r["triggers"] = json!({"generateButtonBinding":false,"generateTriggerBinding":false,"generateSuccessTriggerBinding":false});
                "entitlements"
            }
            _ => return Err("Unknown offer type".into()),
        };
        self.transact(json!([{"op":"create","group":group,"parentId":parent,"value":r}]))?;
        self.selection = id;
        Ok(())
    }
    pub fn export(&self, path: &Path) -> Result<()> {
        self.write_catalog(path, &self.data)
    }
    fn write_catalog(&self, path: &Path, data: &Value) -> Result<()> {
        if edit::validate(&self.data)["valid"] != true {
            return Err("Resolve validation issues before export.".into());
        }
        if !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("json"))
        {
            return Err("Choose a new .json filename.".into());
        }
        let bytes = data.to_string();
        let mut file = OpenOptions::new().create_new(true).write(true).open(path)?;
        file.write_all(bytes.as_bytes())?;
        file.sync_all()?;
        Ok(())
    }
}
fn parse_sample() -> Value {
    let mut data = catalog::parse(include_bytes!("../../tests/catalog.json")).unwrap();
    let pass = &mut data["entitlements"][0];
    pass["name"] = json!("Explorer Pass");
    pass["description"] = json!("Unlock the observatory and its collection of island trails.");
    pass["alternateOffers"][0]["name"] = json!("Explorer Pass · Weekend");
    data["entitlements"][1]["name"] = json!("Supply crate");
    data["bundles"][0]["name"] = json!("Starter kit");
    data
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn project_sync() -> Result<()> {
        let root = std::env::temp_dir().join(format!("utm-desktop-sync-{}", std::process::id()));
        let content = root.join("Content");
        std::fs::create_dir(&root)?;
        std::fs::create_dir(&content)?;
        let file = content.join("managed_transactions.verse");
        let project = root.join("Demo.uefnproject");
        std::fs::write(&project, "{}")?;
        std::fs::create_dir(content.join("Icons"))?;
        std::fs::write(
            content.join("Icons/Pass.uasset"),
            b"synthetic presence test only",
        )?;
        let original = include_bytes!("../../tests/static.fixture");
        std::fs::write(&file, original)?;
        let mut d = Draft::open(&project)?;
        assert_eq!(d.label, "Demo");
        d.selection = edit::text(&d.data["entitlements"][0]["id"]).into();
        d.apply("Changed", "550", "Short", "Text")?;
        let backup = root.join("recovery");
        d.sync_to(&backup)?;
        assert_eq!(Draft::open(&file)?.data, d.data);
        d.restore_from(&backup)?;
        assert_eq!(std::fs::read(&file)?, original);
        let binding = d.store_binding;
        let revision = d.revision;
        d.toggle_binding()?;
        assert!(d.unsynced() && d.revision > revision);
        d.revert()?;
        assert!(!d.unsynced() && !d.dirty && d.store_binding == binding);
        d.toggle_binding()?;
        let dir = root.join("binding");
        d.sync_to(&dir)?;
        assert_eq!(Draft::open(&project)?.store_binding, !binding);
        d.restore_from(&dir)?;
        assert_eq!(std::fs::read(file)?, original);
        std::fs::remove_dir_all(root)?;
        Ok(())
    }
    #[test]
    fn first_sync_guards_project_and_restores_absence() -> Result<()> {
        let root = std::env::temp_dir().join(format!("utm-initial-{}", std::process::id()));
        std::fs::create_dir(&root)?;
        let content = root.join("Content");
        std::fs::create_dir(&content)?;
        let file = content.join("managed_transactions.verse");
        let project = root.join("Demo.uefnproject");
        std::fs::write(&project, "{}")?;
        let mut draft = Draft::open(&project)?;
        assert!(draft.first_source());
        draft.add("durable")?;
        let backup = root.join("first");
        assert!(draft
            .sync_to(&backup)
            .unwrap_err()
            .to_string()
            .contains("EDITOR_CONNECTION_REQUIRED"));
        assert!(!backup.exists());
        draft.revert()?;
        draft.toggle_binding()?;
        std::fs::write(&project, "{ }")?;
        assert!(draft.sync_to(&backup).is_err());
        std::fs::write(&project, "{}")?;
        std::fs::write(&file, b"concurrent source")?;
        assert!(draft.sync_to(&backup).is_err());
        assert_eq!(std::fs::read(&file)?, b"concurrent source");
        std::fs::remove_file(&file)?;
        draft.sync_to(&backup)?;
        assert!(!draft.first_source());
        assert_eq!(draft.data, Draft::open(&project)?.data);
        let created = std::fs::read(&file)?;
        std::fs::write(&file, b"edited")?;
        assert!(draft.restore_from(&backup).is_err());
        std::fs::write(&file, &created)?;
        draft.restore_from(&backup)?;
        assert!(draft.first_source() && !file.exists());
        assert_eq!(std::fs::read(backup.join("created.utmbak"))?, created);
        std::fs::remove_dir_all(root)?;
        Ok(())
    }
    #[test]
    fn restriction_fields_and_disclosures() -> Result<()> {
        let mut d = Draft::sample();
        d.selection = "box".into();
        let fields =
            d.settings_fields("Icons.Box", "7", "One use", "us,CA,US", "XBOX,iOS", "18")?;
        d.apply_details(fields)?;
        let r = d.selected().unwrap().0;
        assert_eq!(
            r["offerRestrictions"]["blockedCountryCodes"],
            json!(["US", "CA"])
        );
        assert_eq!(
            r["offerRestrictions"]["blockedPlatformFamilies"],
            json!(["Xbox", "iOS"])
        );
        assert_eq!(r["offerRestrictions"]["minimumPurchaseAge"], 18);
        assert!(d
            .apply_details(json!({"flags":{"paidRandomItem":true}}))
            .is_err());
        let clear = d.settings_fields("Icons.Box", "7", "", "", "", "")?;
        d.apply_details(clear)?;
        assert!(d.selected().unwrap().0["offerRestrictions"]
            .get("minimumPurchaseAge")
            .is_none());
        Ok(())
    }
    #[test]
    fn empty_catalog() -> Result<()> {
        let mut d = Draft::empty("Empty".into());
        d.add("durable")?;
        d.membership()?;
        assert!(d.preview()?.contains("managed_transactions_device"));
        Ok(())
    }
    #[test]
    fn groups() -> Result<()> {
        let mut d = Draft::sample();
        d.selection = "box".into();
        let orig = d.data.clone();
        d.group_change("bundles", "kit", "more")?;
        assert_eq!(d.data["bundles"][0]["items"][1]["quantity"], 3);
        d.group_change("bundles", "kit", "up")?;
        assert!(d.group_actions("bundles")?.iter().any(|c| c.2 == "runtime"));
        // Fixed storefronts cannot supply player-specific arguments.
        let unchanged = d.data.clone();
        assert!(d.group_change("bundles", "kit", "runtime").is_err());
        assert_eq!(d.data, unchanged);
        d.selection = "kit".into();
        d.membership()?;
        d.selection = "box".into();
        d.group_change("bundles", "kit", "runtime")?;
        assert!(d.preview()?.contains("BoxQuantity:int"));
        d.group_change("bundles", "kit", "fixed")?;
        d.revert()?;
        d.revert()?;
        d.revert()?;
        d.group_change("focused", "", "create")?;
        d.selection = "pass".into();
        d.group_change("focused", "storefront_1", "toggle")?;
        assert_eq!(
            d.data["storefrontMembership"]["focused"][0]["entries"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert!(d.preview()?.contains("Storefront1"));
        for _ in 0..4 {
            assert!(d.revert()?);
        }
        assert_eq!(d.data, orig);
        Ok(())
    }
    #[test]
    fn lifecycle() -> Result<()> {
        let mut d = Draft::sample();
        d.add("durable")?;
        let a = d.selection.clone();
        d.membership()?;
        d.add("alternate")?;
        d.add("bundle")?;
        assert!(d.preview()?.contains("bundle_1"));
        d.remove()?;
        assert!(d.revert()?);
        d.selection = a;
        assert!(d.remove().is_err());
        d.add("consumable")?;
        Ok(())
    }
    #[test]
    fn draft_preserves_keys() {
        let mut d = Draft::sample();
        d.selection = "pass".into();
        let before = d.data.clone();
        for invalid in ["", "5", "99999", "125"] {
            assert!(d.apply("Test", invalid, "Summary", "Text").is_err());
            assert_eq!(before, d.data);
        }
        d.apply("Test", "550", "Summary", "Text").unwrap();
        assert_eq!(
            d.data["entitlements"][0]["publicIdentity"],
            before["entitlements"][0]["publicIdentity"]
        );
        assert!(d.revert().unwrap());
        assert_eq!(d.data, before);
        let path =
            std::env::temp_dir().join(format!("utm-export-test-{}.json", std::process::id()));
        d.export(&path).unwrap();
        assert!(d.export(&path).is_err());
        assert_eq!(Draft::open(&path).unwrap().data, d.data);
        std::fs::remove_file(path).unwrap();
    }
}
