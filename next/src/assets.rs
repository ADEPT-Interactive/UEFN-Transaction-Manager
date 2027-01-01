//! Check only the package locations resolved from the selected Content tree.
//! Package presence cannot establish the Unreal class or editor readiness.
use crate::{catalog::Result, edit, json, Value};
use std::{collections::BTreeSet, path::Path};

pub fn report(v: &Value, content: &Path, mount: &str) -> Result<Value> {
    let root = content.canonicalize()?;
    if !root.is_dir()
        || !root
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("Content"))
    {
        return Err("Select a project Content directory".into());
    }
    let mut missing = Vec::new();
    let mut references = Vec::new();
    let expressions: BTreeSet<_> = edit::rows(v)
        .into_iter()
        .map(|(r, _)| edit::text(&r["iconTexture"]))
        .collect();
    for expr in expressions {
        if !expr.contains('.') || !expr.split('.').all(edit::ident) {
            return Err("Invalid texture expression".into());
        }
        let mut path = root.clone();
        let mut components = expr.split('.').peekable();
        let mut exists = true;
        while let Some(segment) = components.next() {
            path.push(segment);
            if components.peek().is_none() {
                path.set_extension("uasset");
            }
            if !exists {
                continue;
            }
            match path.symlink_metadata() {
                Ok(meta)
                    if !meta.file_type().is_symlink()
                        && (if components.peek().is_some() {
                            meta.is_dir()
                        } else {
                            meta.is_file() && meta.len() > 0
                        })
                        && path.canonicalize()?.starts_with(&root) =>
                {
                    ()
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => exists = false,
                _ => return Err(format!("Unsafe or unreadable texture package for {expr}").into()),
            }
        }
        let name = expr.rsplit('.').next().unwrap_or_default();
        let object = format!(
            "{}/{}.{}",
            mount.trim_end_matches('/'),
            expr.replace('.', "/"),
            name
        );
        if !exists {
            missing.push(object.clone());
        }
        references.push(
            json!({"expression":expr,"objectPath":object,"packagePath":path,"present":exists}),
        );
    }
    Ok(json!({"references":references,"missingAssets":missing,"classVerified":false}))
}

pub fn require(v: &Value, content: &Path, mount: &str, first: bool) -> Result<()> {
    let result = report(v, content, mount)?;
    if first && edit::list(&result["references"]).next().is_some() {
        return Err("EDITOR_CONNECTION_REQUIRED: initial texture references require verified editor setup. Export a draft and initialize with 4.6.1.".into());
    }
    if let Some(first) = edit::list(&result["missingAssets"]).next() {
        return Err(format!(
            "MISSING_TEXTURE_PACKAGE: {}. Restore or adopt the texture before saving.",
            edit::text(first)
        )
        .into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unsafe_adoption_never_reaches_editor() -> Result<()> {
        let root = std::env::temp_dir().join(format!("utm-scope-{}", std::process::id()));
        let descriptor = root.join("Demo.uefnproject");
        let content = root.join("Content");
        std::fs::create_dir(&root)?;
        std::fs::create_dir(&content)?;
        std::fs::create_dir(content.join("Icons"))?;
        std::fs::write(&descriptor, "{}")?;
        std::fs::write(content.join("Icons/Taken.uasset"), "fixture")?;
        for (source, destination, code) in [
            ("/Demo2/Pass.Pass", "Icons.New", "EDITOR_PROJECT_MISMATCH"),
            ("/Demo/../Pass.Pass", "Icons.New", "INVALID_TEXTURE_PATH"),
            ("/Demo/Pass.Other", "Icons.New", "INVALID_TEXTURE_PATH"),
            ("/Demo/Pass.Pass", "../Bad", "INVALID_TEXTURE_PATH"),
            ("/Demo/Pass.Pass", "Icons.Taken", "TARGET_EXISTS"),
        ] {
            assert_eq!(
                editor_check(
                    &descriptor,
                    &content,
                    &json!({}),
                    Some((source, destination))
                )
                .unwrap_err()
                .to_string(),
                code
            );
        }
        std::fs::remove_dir_all(root)?;
        Ok(())
    }
    #[test]
    fn reference_and_first_run() -> Result<()> {
        let root = std::env::temp_dir().join(format!("utm-assets-{}", std::process::id()));
        std::fs::create_dir(&root)?;
        let content = root.join("Content");
        std::fs::create_dir(&content)?;
        let v = json!({"entitlements":[{"iconTexture":"Icons.Pass","alternateOffers":[{"iconTexture":"Icons.Pass"}]}]});
        let r = report(&v, &content, "/Demo")?;
        assert_eq!(r["missingAssets"], json!(["/Demo/Icons/Pass.Pass"]));
        assert!(require(&v, &content, "/Demo", false).is_err());
        std::fs::create_dir(content.join("Icons"))?;
        std::fs::write(
            content.join("Icons/Pass.uasset"),
            b"synthetic presence test only",
        )?;
        require(&v, &content, "/Demo", false)?;
        assert!(require(&v, &content, "/Demo", true).is_err());
        assert!(report(
            &json!({"entitlements":[{"iconTexture":"../Outside.File"}]}),
            &content,
            "/Demo"
        )
        .is_err());
        std::fs::remove_dir_all(root)?;
        Ok(())
    }
}

fn checked_mount(project: &Path, content: &Path) -> Result<(std::path::PathBuf, String)> {
    let descriptor = project.canonicalize()?;
    let info = crate::host::discover(descriptor.parent().ok_or("Missing project")?)?;
    let row = edit::list(&info["projects"])
        .find(|p| Path::new(edit::text(&p["project"])) == descriptor)
        .ok_or("Unknown project")?;
    if Path::new(edit::text(&row["content"])).canonicalize()? != content.canonicalize()? {
        return Err("EDITOR_PROJECT_MISMATCH".into());
    }
    if !content
        .canonicalize()?
        .starts_with(descriptor.parent().ok_or("Missing project")?)
    {
        return Err("EXTERNAL_CONTENT".into());
    }
    let mount = format!("/{}", edit::text(&row["assetMount"]));
    Ok((descriptor, mount))
}
/// A Wine binding is local to a single open draft. A failed or stale check
/// blocks editor-facing changes until the creator explicitly verifies again.
/// The default Windows path always performs a fresh OS observation.
#[derive(Default, Clone)]
pub struct EditorLink {
    #[cfg(target_os = "linux")]
    wine: Option<crate::wine::Binding>,
    #[cfg(target_os = "linux")]
    attempted: bool,
}
impl EditorLink {
    #[cfg(target_os = "linux")]
    pub fn bind_wine(
        &mut self,
        project: &Path,
        prefix: &Path,
        pid: u32,
        log: &Path,
        build: bool,
    ) -> Result<Value> {
        self.invalidate();
        let binding = crate::wine::Binding::connect(project, prefix, pid, log)?;
        let report = if build {
            binding.compile()?
        } else {
            binding.status()
        };
        self.wine = Some(binding);
        Ok(report)
    }
    #[cfg(target_os = "linux")]
    pub fn invalidate(&mut self) {
        self.wine = None;
        self.attempted = true;
    }
    pub fn before_write(&self, _project: &Path) -> Result<()> {
        #[cfg(target_os = "linux")]
        {
            if let Some(link) = &self.wine {
                return link.verify(_project);
            }
            if self.attempted {
                return Err("Recheck the selected project and Wine process before saving.".into());
            }
        }
        Ok(())
    }
    fn textures(&self, project: &Path, job: Value) -> Result<()> {
        #[cfg(windows)]
        {
            crate::native::textures(project, job)
        }
        #[cfg(target_os = "linux")]
        {
            self.wine.as_ref().ok_or("EDITOR_CONNECTION_REQUIRED: Verify the Wine prefix, PID and selected project before checking assets.")?.textures(project,job)
        }
        #[cfg(not(any(windows, target_os = "linux")))]
        {
            let _ = (project, job);
            Err("EDITOR_CONNECTION_REQUIRED".into())
        }
    }
    /// A local PNG must come from the reviewed native copy. Expose no MCP method
    /// that accepts arbitrary host paths, editor code or arbitrary destinations.
    pub fn import_prepared_png(
        &self,
        project: &Path,
        content: &Path,
        expr: &str,
        png: &Path,
        hash: &str,
    ) -> Result<()> {
        if expr.split('.').count() != 2
            || !expr.split('.').all(edit::ident)
            || !png.is_absolute()
            || !png.symlink_metadata()?.is_file()
            || png.file_stem().and_then(|s| s.to_str()) != expr.split('.').next_back()
            || hash.len() != 64
            || !hash.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err("INVALID_TEXTURE_PATH".into());
        }
        let (descriptor, mount) = checked_mount(project, content)?;
        let target = report(
            &json!({"entitlements":[{"iconTexture":expr}]}),
            content,
            &mount,
        )?;
        let row = &target["references"][0];
        if row["present"] == true {
            return Err("TARGET_EXISTS".into());
        }
        self.textures(
            &descriptor,
            json!({"mount":mount,"check":[],"target":row["objectPath"],"png":png,"digest":hash}),
        )
    }
    pub fn editor_check(
        &self,
        project: &Path,
        content: &Path,
        v: &Value,
        adopt: Option<(&str, &str)>,
    ) -> Result<()> {
        let (_descriptor, mount) = checked_mount(project, content)?;
        let r = report(v, content, &mount)?;
        let mut job = json!({"mount":mount,"check":edit::list(&r["references"]).map(|p| &p["objectPath"]).collect::<Vec<_>>()});
        if let Some((source, expr)) = adopt {
            let relative = source
                .strip_prefix(&format!("{mount}/"))
                .ok_or("EDITOR_PROJECT_MISMATCH")?;
            let (path, name) = relative.rsplit_once('.').ok_or("INVALID_TEXTURE_PATH")?;
            if !path.split('/').all(edit::ident)
                || path.rsplit('/').next() != Some(name)
                || expr.split('.').count() != 2
                || !expr.split('.').all(edit::ident)
            {
                return Err("INVALID_TEXTURE_PATH".into());
            }
            let target = report(
                &json!({"entitlements":[{"iconTexture":expr}]}),
                content,
                &mount,
            )?;
            let row = &target["references"][0];
            if row["present"] == true {
                return Err("TARGET_EXISTS".into());
            }
            job["source"] = json!(source);
            job["target"] = row["objectPath"].clone();
        }
        self.textures(&_descriptor, job)
    }
    pub fn require_project(&self, v: &Value, content: &Path, project: &Path) -> Result<()> {
        if edit::rows(v).is_empty() {
            return Ok(());
        }
        require(v, content, "", false).map_err(|e| format!("EDITOR_CONNECTION_REQUIRED: {e}"))?;
        self.editor_check(project, content, v, None)
            .map_err(|e| format!("EDITOR_CONNECTION_REQUIRED: {e}"))?;
        require(v, content, "", false)
    }
}
pub fn editor_check(
    project: &Path,
    content: &Path,
    v: &Value,
    adopt: Option<(&str, &str)>,
) -> Result<()> {
    EditorLink::default().editor_check(project, content, v, adopt)
}
pub fn require_project(v: &Value, content: &Path, project: &Path) -> Result<()> {
    EditorLink::default().require_project(v, content, project)
}
