//! Reversible offline edits of a recognized managed source. No editor control.
use crate::{
    catalog::{self, Result},
    edit, json, verse, Value,
};
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::Path,
};

fn create(path: &Path, bytes: &[u8]) -> Result<File> {
    let mut opts = OpenOptions::new();
    opts.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(path)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    if catalog::read(path)? != bytes {
        return Err("File verification failed".into());
    }
    Ok(f)
}
fn basename(path: &Path) -> Result<&str> {
    verse::validate_filename(
        path.file_name()
            .and_then(|n| n.to_str())
            .ok_or("Missing Verse filename")?,
    )
}
fn body(v: &Value, store: bool, filename: &str) -> Result<Vec<u8>> {
    let result = verse::generate_for(v, store, filename)?;
    Ok(result["verse"]
        .as_str()
        .ok_or("Incomplete generation")?
        .as_bytes()
        .to_vec())
}
fn rewrite(path: &Path, old: &[u8], new: &[u8]) -> Result<()> {
    let tmp = path.with_extension("utm-pending");
    let f = create(&tmp, new)?;
    f.set_permissions(fs::metadata(path)?.permissions())?;
    f.sync_all()?;
    drop(f);
    if catalog::read(path)? != old {
        return Err("Source changed. Pending copy retained for inspection.".into());
    }
    fs::rename(&tmp, path)?;
    #[cfg(unix)]
    File::open(path.parent().ok_or("No parent")?)?.sync_all()?;
    if catalog::read(path)? != new {
        return Err("Unexpected bytes after replacement. Check backup.".into());
    }
    Ok(())
}
pub fn command(action: &str, path: &Path, ops: &Path, backup: &Path) -> Result<Value> {
    if !path
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("verse"))
        || !path.symlink_metadata()?.is_file()
    {
        return Err("Select a regular managed Verse source".into());
    }
    if !backup
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("utmbak"))
    {
        return Err("Choose a .utmbak recovery file outside Content".into());
    }
    let path = path.canonicalize()?;
    let absolute_backup = std::path::absolute(backup)?;
    let backup = absolute_backup.as_path();
    if backup
        .parent()
        .ok_or("Missing backup parent")?
        .canonicalize()?
        .ancestors()
        .any(|p| {
            p.file_name()
                .is_some_and(|f| f.eq_ignore_ascii_case("Content"))
        })
    {
        return Err("Keep backups outside Content".into());
    }
    let mut opts = OpenOptions::new();
    opts.read(true);
    #[cfg(windows)]
    if action != "plan" {
        use std::os::windows::fs::OpenOptionsExt;
        opts.share_mode(1 | 4);
    }
    let _guard = opts.open(&path)?;
    #[cfg(unix)]
    if action != "plan" {
        _guard.try_lock().map_err(|_| "Source in use")?;
    }
    let current = catalog::read(&path)?;
    let original = if backup.try_exists()? {
        if !backup.symlink_metadata()?.is_file() {
            return Err("Invalid backup".into());
        }
        catalog::read(backup)?
    } else if action == "rollback" {
        return Err("Missing recovery file".into());
    } else {
        current.clone()
    };
    let data = catalog::parse(&original)?;
    let store = std::str::from_utf8(&original)?
        .lines()
        .any(|s| s.trim() == "AllOffersStore_OpenButtons : []button_device = array{}");
    let filename = basename(&path)?;
    if body(&data, store, filename)? != original {
        return Err(
            "Cannot reproduce original exactly. Preserve custom code and review with 4.x.".into(),
        );
    }
    let operations: Value = serde_json::from_slice(&catalog::read(ops)?)?;
    let (result, store) = if operations["format"] == "utm.draft.1" {
        if operations["target"] != json!(path) {
            return Err("Recovery journal belongs to another project.".into());
        }
        let binding = operations["store"]
            .as_bool()
            .ok_or("Missing binding setting")?;
        (replay_for(data, &operations["batches"], filename)?, binding)
    } else {
        (edit::patch(data, &operations)?, store)
    };
    if !result["catalog"].is_object() {
        return Err(format!("Draft issues: {}", result["validation"]["issues"]).into());
    }
    if action == "apply"
        && path
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|p| p.eq_ignore_ascii_case("Content"))
    {
        crate::assets::require(&result["catalog"], path.parent().unwrap(), "", false)?;
    }
    let generated = body(&result["catalog"], store, filename)?;
    if generated.len() as u64 > catalog::LIMIT || catalog::parse(&generated)? != result["catalog"] {
        return Err("Generated catalog did not round trip".into());
    }
    let (old, new) = if action == "rollback" {
        (&generated, &original)
    } else {
        (&original, &generated)
    };
    if current != *old && current != *new {
        return Err("Source diverged from this operation. Nothing replaced.".into());
    }
    let state = match action {
        "plan" => "preview",
        "apply" | "rollback" if current == *new => "unchanged",
        "apply" | "rollback" => {
            if action == "apply" && !backup.try_exists()? {
                let _f = create(backup, &original)?;
                #[cfg(unix)]
                File::open(backup.parent().unwrap())?.sync_all()?;
            }
            if catalog::read(backup)? != original {
                return Err("Recovery copy mismatch".into());
            }
            rewrite(&path, &current, new)?;
            if action == "apply" {
                "applied"
            } else {
                "restored"
            }
        }
        _ => return Err("Use plan, apply or rollback".into()),
    };
    Ok(
        json!({"state":state,"compiled":false,"changed":old!=new,"beforeBytes":old.len(),"afterBytes":new.len(),"storefrontBinding":store,"validation":result["validation"],"catalog":result["catalog"]}),
    )
}

/// Initialize only the canonical, absent target. A hard link publishes the
/// complete file without a replace race. Unsupported filesystems fail closed.
pub fn initialize(
    project: &Path,
    path: &Path,
    root: &Path,
    ops: &Value,
    data: &Value,
    store: bool,
) -> Result<()> {
    initialize_with(
        project,
        path,
        root,
        ops,
        data,
        store,
        &crate::assets::EditorLink::default(),
    )
}
pub fn initialize_with(
    project: &Path,
    path: &Path,
    root: &Path,
    ops: &Value,
    data: &Value,
    store: bool,
    editor: &crate::assets::EditorLink,
) -> Result<()> {
    let filename = basename(path)?;
    if path.try_exists()? {
        return Err("A managed file already exists. Reopen the project.".into());
    }
    let parent = path.parent().ok_or("Missing Content")?;
    if parent.canonicalize()? != parent
        || !parent
            .file_name()
            .is_some_and(|s| s.eq_ignore_ascii_case("Content"))
    {
        return Err("Content changed. Reopen the project.".into());
    }
    if root
        .parent()
        .ok_or("Missing recovery parent")?
        .canonicalize()?
        .ancestors()
        .any(|p| {
            p.file_name()
                .is_some_and(|s| s.eq_ignore_ascii_case("Content"))
        })
    {
        return Err("Keep recovery data outside Content.".into());
    }
    editor.require_project(data, parent, project)?;
    let bytes = body(data, store, filename)?;
    if catalog::parse(&bytes)? != *data {
        return Err("Generated catalog changed on reopen".into());
    }
    fs::create_dir(root)?;
    let record =
        json!({"format":"utm.first-source.1","target":path,"operations":ops,"store":store});
    create(&root.join("operations.json"), record.to_string().as_bytes())?;
    create(&root.join("created.utmbak"), &bytes)?;
    let pending = path.with_extension("utm-pending");
    create(&pending, &bytes)?;
    fs::hard_link(&pending,path).map_err(|_|"Could not create the managed file exclusively. Inspect the pending copy and check hard link support.")?;
    if catalog::read(path)? != bytes {
        return Err("File changed after publication. Inspect the recovery copy.".into());
    }
    fs::remove_file(pending)?;
    Ok(())
}

pub fn undo_initial(path: &Path, root: &Path) -> Result<()> {
    let record: Value = serde_json::from_slice(&catalog::read(&root.join("operations.json"))?)?;
    let bytes = catalog::read(&root.join("created.utmbak"))?;
    if record["format"] != "utm.first-source.1"
        || record["target"] != json!(path)
        || basename(path).is_err()
        || !path.symlink_metadata()?.is_file()
        || path.canonicalize()? != path
        || catalog::read(path)? != bytes
        || body(
            &catalog::parse(&bytes)?,
            record["store"].as_bool().ok_or("Missing binding state")?,
            basename(path)?,
        )? != bytes
    {
        return Err("Initial source changed or recovery record belongs to another project.".into());
    }
    // Retain the whole source in a unique same-volume directory even if a
    // non-cooperating writer replaces the path during rollback.
    let quarantine = path
        .parent()
        .and_then(Path::parent)
        .ok_or("No project parent")?
        .join(format!(
            ".utm-recovered-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
    fs::create_dir(&quarantine)?;
    let original = quarantine.join("initial.utmbak");
    fs::rename(path, &original)?;
    if catalog::read(&original)? != bytes {
        return Err(
            "Concurrent edit detected. Inspect the retained initial.utmbak immediately.".into(),
        );
    }
    Ok(())
}

/// Replay one validated transaction at a time. Preserve the original atomic
/// boundaries so a long editing session never becomes one oversized patch.
pub fn replay(data: Value, batches: &Value) -> Result<Value> {
    replay_for(data, batches, verse::DEFAULT_FILE)
}
pub fn replay_for(data: Value, batches: &Value, target: &str) -> Result<Value> {
    verse::validate_filename(target)?;
    let mut result = json!({"validation":edit::validate(&data),"catalog":data});
    for batch in batches.as_array().ok_or("Missing transaction list")? {
        if batch.as_array().is_some_and(Vec::is_empty) {
            continue;
        }
        if batch["format"] == "utm.repair.1" {
            result = edit::repair(result["catalog"].take(), &batch["operation"])?;
        } else if batch["format"] == crate::adoption::FORMAT {
            if batch["targetFile"] != target {
                return Err("The identity journal refers to another managed file.".into());
            }
            let outcome = crate::adoption::preview(
                &result["catalog"],
                false,
                edit::text(&batch["targetFile"]),
                batch,
            )?;
            result = json!({"catalog":outcome["catalog"],"validation":outcome["validation"]});
        } else if batch.get("format").is_some_and(|v| v == "utm.preset.1") {
            let data = crate::preset::replacement(&result["catalog"], batch["catalog"].clone())?;
            result = json!({"validation":edit::validate(&data),"catalog":data});
        } else {
            result = edit::patch(result["catalog"].take(), batch)?;
        }
        if !result["catalog"].is_object() {
            return Err("Recovery transaction no longer validates".into());
        }
    }
    Ok(result)
}
