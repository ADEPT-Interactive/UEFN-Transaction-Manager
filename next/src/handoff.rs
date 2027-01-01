//! Offline, append-only migration evidence. No launch authority or in-place restore.
use crate::{
    catalog::{self, Result},
    edit, verse,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
};

const PLAN: &str = "01-plan.json";
const STAGED: &str = "02-staged.json";
const VERIFIED: &str = "03-reopened.json";
const STOP: &str = "rollback.json";

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn regular(path: &Path) -> Result<()> {
    if !path.symlink_metadata()?.is_file() {
        return Err("expected a regular, non-link file".into());
    }
    Ok(())
}

fn executable(path: &Path) -> Result<Value> {
    regular(path)?;
    let mut f = File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = [0; 65536];
    let mut size = 0u64;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        size += n as u64;
    }
    if size == 0 {
        return Err("empty client".into());
    }
    Ok(json!({"path":path,"size":size,"sha256":format!("{:x}",h.finalize())}))
}

fn create_dir(path: &Path) -> Result<()> {
    let builder = &mut fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)?;
    Ok(())
}

// Never replace a file, including after a torn write. A partial record fails
// exact byte comparison and requires another generation in a fresh directory.
fn put(root: &Path, name: &str, bytes: &[u8]) -> Result<()> {
    let mut opts = File::options();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts.open(root.join(name))?;
    file.write_all(bytes)?;
    file.sync_all()?;
    #[cfg(unix)]
    File::open(root)?.sync_all()?;
    Ok(())
}

fn get(root: &Path, name: &str) -> Result<Vec<u8>> {
    let path = root.join(name);
    regular(&path)?;
    catalog::read(&path)
}

fn check(root: &Path, name: &str, expected: &[u8]) -> Result<()> {
    if get(root, name)? != expected {
        return Err(format!("changed or incomplete {name}").into());
    }
    Ok(())
}

fn lock(root: &Path) -> Result<File> {
    if !root.symlink_metadata()?.is_dir() {
        return Err("expected a recovery directory".into());
    }
    let path = root.join("writer.lock");
    regular(&path)?;
    let file = File::options().read(true).write(true).open(path)?;
    file.try_lock()
        .map_err(|_| "recovery directory busy or locking unsupported")?;
    Ok(file)
}

fn present(root: &Path, name: &str) -> Result<bool> {
    match root.join(name).symlink_metadata() {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

fn preferences(raw: &[u8]) -> Result<Value> {
    let p: Value = serde_json::from_slice(raw)?;
    for (key, v) in p
        .as_object()
        .ok_or("expected decoded project preferences")?
    {
        let valid = match key.as_str() {
            "config" => v.is_object(),
            "dismissedWarnings" | "retiredVerseKeys" => {
                v.as_array().is_some_and(|a| a.iter().all(Value::is_string))
            }
            "entitlements" | "bundles" | "offerDisplayGroups" => {
                v.as_array().is_some_and(|a| a.iter().all(Value::is_object))
            }
            "storefrontMembership" => v["focused"].is_array() && v["allOffers"].is_array(),
            _ => false,
        };
        if !valid {
            return Err("unexpected or malformed project preference".into());
        }
    }
    for (key, v) in p["config"].as_object().ok_or("missing project config")? {
        let valid = match key.as_str() {
            "generateStorefrontBinding" | "autoBackup" | "enableVerseWorkflowServer" => {
                v.is_boolean()
            }
            "contentFolderPath"
            | "targetVerseFileName"
            | "assetFolderName"
            | "deviceClassName"
            | "infoModuleName"
            | "entitlementsModuleName"
            | "pricesModuleName"
            | "offersModuleName" => v.is_string(),
            _ => false,
        };
        if !valid {
            return Err("unexpected or malformed project setting".into());
        }
    }
    Ok(p)
}

struct Inputs {
    plan: Vec<u8>,
    source: Vec<u8>,
    prefs: Vec<u8>,
    snapshot: Vec<u8>,
}

impl Inputs {
    fn load(root: &Path, source: &str, prefs: &str, old: &str) -> Result<Self> {
        regular(Path::new(source))?;
        regular(Path::new(prefs))?;
        let source_path = fs::canonicalize(source)?;
        let prefs_path = fs::canonicalize(prefs)?;
        let legacy = fs::canonicalize(old)?;
        let candidate = fs::canonicalize(std::env::current_exe()?)?;
        if legacy == candidate {
            return Err("expected separate clients".into());
        }
        for path in [&source_path, &prefs_path, &legacy, &candidate] {
            regular(path)?;
            if root.starts_with(path.parent().ok_or("missing parent")?) || path.starts_with(root) {
                return Err("recovery must be outside source and client directories".into());
            }
        }
        let prefs = catalog::read(&prefs_path)?;
        let settings = preferences(&prefs)?;
        if let Some(name) = settings["config"]["targetVerseFileName"].as_str() {
            verse::validate_filename(name)?;
            if source_path.file_name().and_then(|f| f.to_str()) != Some(name) {
                return Err("Saved settings refer to a different managed file.".into());
            }
        }
        let source = catalog::read(&source_path)?;
        if source.len() > 16 << 20
            || prefs.len() > 16 << 20
            || std::str::from_utf8(&source)?
                .trim_start_matches('\u{feff}')
                .trim_start()
                .starts_with('{')
        {
            return Err("expected managed Verse and settings up to 16 MiB each".into());
        }
        let data = catalog::parse(&source)?;
        let snapshot = serde_json::to_vec(&json!({"format":"utm5.snapshot.1","catalog":data,
            "preferences":settings,"originalBase64":STANDARD.encode(&source)}))?;
        if snapshot.len() as u64 > catalog::LIMIT {
            return Err("snapshot too large".into());
        }
        let plan = serde_json::to_vec(&json!({
            "format":"utm.handoff.1","root":root,"source":source_path,"preferences":prefs_path,
            "legacy":executable(&legacy)?,"candidate":executable(&candidate)?,"version":env!("CARGO_PKG_VERSION"),
            "original.verse":digest(&source),"preferences.json":digest(&prefs),"native.snapshot":digest(&snapshot)
        }))?;
        Ok(Self {
            plan,
            source,
            prefs,
            snapshot,
        })
    }

    fn marker(&self, state: &str) -> Vec<u8> {
        json!({"format":"utm.handoff.1","generation":digest(&self.plan),"state":state,"launch":"legacy"}).to_string().into_bytes()
    }

    fn stage(&self, root: &Path) -> Result<()> {
        put(root, PLAN, &self.plan)?;
        put(root, "original.verse", &self.source)?;
        put(root, "preferences.json", &self.prefs)?;
        put(root, "native.snapshot", &self.snapshot)?;
        put(root, STAGED, &self.marker("staged"))
    }

    fn verify(&self, root: &Path, approved_generation: Option<&str>) -> Result<Value> {
        check(root, PLAN, &self.plan)?;
        check(root, STAGED, &self.marker("staged"))?;
        check(root, "original.verse", &self.source)?;
        check(root, "preferences.json", &self.prefs)?;
        let raw = get(root, "native.snapshot")?;
        if raw != self.snapshot {
            return Err("changed or incomplete native.snapshot".into());
        }
        let saved: Value = serde_json::from_slice(&raw)?;
        let data = catalog::parse(&raw)?;
        let p = preferences(&self.prefs)?;
        if data != catalog::parse(&self.source)?
            || saved["preferences"] != p
            || STANDARD
                .decode(saved["originalBase64"].as_str().ok_or("missing original")?)
                .map_err(|_| "bad backup encoding")?
                != self.source
        {
            return Err("reopened data differs".into());
        }
        let mut conflicts = Vec::new();
        for key in [
            "entitlements",
            "bundles",
            "storefrontMembership",
            "offerDisplayGroups",
            "retiredVerseKeys",
        ] {
            // 4.6.1 cleanManagedData omits an empty retired list in Verse.
            // Its renderer persists an explicit [] for the same document.
            if key == "retiredVerseKeys"
                && data.get(key).is_none()
                && p[key].as_array().is_some_and(Vec::is_empty)
            {
                continue;
            }
            if p.get(key).is_some_and(|draft| draft != &data[key]) {
                conflicts.push(key);
            }
        }
        for key in [
            "assetFolderName",
            "deviceClassName",
            "infoModuleName",
            "entitlementsModuleName",
            "pricesModuleName",
            "offersModuleName",
        ] {
            if p["config"]
                .get(key)
                .is_some_and(|name| name != &data["generatedModuleConfiguration"][key])
            {
                conflicts.push(key);
            }
        }
        if !conflicts.is_empty() {
            return Ok(json!({"state":"review","launch":"legacy","conflicts":conflicts}));
        }
        if edit::validate(&data)["valid"] != true {
            return Err("catalog validation failed".into());
        }
        let binding = p["config"]["generateStorefrontBinding"]
            .as_bool()
            .unwrap_or(false);
        let target = p["config"]["targetVerseFileName"]
            .as_str()
            .unwrap_or(verse::DEFAULT_FILE);
        let generated = verse::generate_for(&data, binding, target)?;
        let bytes = generated["verse"]
            .as_str()
            .ok_or("missing generated Verse")?
            .as_bytes();
        let mut choice = None;
        if bytes != self.source {
            let offset = bytes
                .iter()
                .zip(&self.source)
                .take_while(|(a, b)| a == b)
                .count();
            let mut review = json!({"state":"review","launch":"legacy","firstDifferentByte":offset,
                "originalSha256":digest(&self.source),"generatedSha256":digest(bytes)});
            // A fresh 4.x dashboard can forget its button setting. Offer one
            // resolution only when the alternate setting reproduces every byte.
            // Never infer a different catalog, target, identity or preference.
            let (actual_target, saved) = verse::source_options(&self.source)?;
            if target == actual_target
                && saved != binding
                && verse::generate_for(&data, saved, target)?["verse"]
                    .as_str()
                    .map(str::as_bytes)
                    == Some(self.source.as_slice())
            {
                let generation = digest(&self.plan);
                review["generation"] = json!(generation);
                review["displayedBinding"] = p["config"]["generateStorefrontBinding"].clone();
                review["savedBinding"] = json!(saved);
                if let Some(approved) = approved_generation {
                    if approved != generation {
                        return Err("The reviewed migration generation changed.".into());
                    }
                    choice = Some(saved);
                }
            }
            if choice.is_none() {
                if approved_generation.is_some() {
                    return Err("The saved button setting cannot reproduce this source.".into());
                }
                return Ok(review);
            }
        } else if approved_generation.is_some() {
            return Err("This source does not need a storefront binding choice.".into());
        }
        let mut receipt: Value = serde_json::from_slice(&self.marker("reopened"))?;
        if let Some(saved) = choice {
            receipt["savedBinding"] = json!(saved)
        }
        let bytes = serde_json::to_vec(&receipt)?;
        if !present(root, VERIFIED)? {
            put(root, VERIFIED, &bytes)?;
        }
        check(root, VERIFIED, &bytes)?;
        Ok(receipt)
    }
}

fn recover(root: &Path, destination: &Path) -> Result<Value> {
    let raw = get(root, PLAN)?;
    let plan: Value = serde_json::from_slice(&raw)?;
    if plan["format"] != "utm.handoff.1" {
        return Err("unknown journal".into());
    }
    let original = get(root, "original.verse")?;
    let prefs = get(root, "preferences.json")?;
    if plan["original.verse"] != digest(&original) || plan["preferences.json"] != digest(&prefs) {
        return Err("damaged recovery copies".into());
    }
    create_dir(destination)?;
    put(destination, "original.verse", &original)?;
    put(destination, "preferences.json", &prefs)?;
    check(destination, "original.verse", &original)?;
    check(destination, "preferences.json", &prefs)?;
    Ok(json!({"state":"recovered","launch":"legacy","generation":digest(&raw)}))
}

// Explicit operator pin supplied independently of the local distribution.
// A staged release is inert. There is no shell command or executable path in the manifest.
fn stage_client(root: &Path, lane: &str, old: &Path, manifest: &Path, pin: &str) -> Result<Value> {
    regular(old)?;
    regular(manifest)?;
    let manifest_bytes = catalog::read(manifest)?;
    if digest(&manifest_bytes) != pin {
        return Err("manifest does not match the approved digest".into());
    }
    let info: Value = serde_json::from_slice(&manifest_bytes)?;
    if info["format"] != "utm.native.2"
        || info["lane"] != lane
        || info["version"] != env!("CARGO_PKG_VERSION")
        || info["arch"] != std::env::consts::ARCH
    {
        return Err("wrong native channel, version or architecture".into());
    }
    let legacy = fs::canonicalize(old)?;
    let marker = legacy.with_file_name("portable.json");
    let channel = match lane {
        "windows-portable" | "windows-installed" => {
            if legacy.file_name().and_then(|n| n.to_str()) != Some("UEFN Transaction Manager.exe") {
                return Err("select the original legacy executable".into());
            }
            if marker.try_exists()? {
                regular(&marker)?;
                let raw = catalog::read(&marker)?;
                let m: Value = serde_json::from_slice(&raw)?;
                if lane != "windows-portable"
                    || m["distribution"] != "portable"
                    || m["schemaVersion"] != 1
                    || !m["version"].is_string()
                    || !m["managedFiles"].as_array().is_some_and(|a| {
                        a.iter().all(|s| {
                            s.as_str().is_some_and(|f| {
                                !f.contains(':')
                                    && !f.split(['/', '\\']).any(|x| matches!(x, "" | "." | ".."))
                            })
                        })
                    })
                {
                    return Err("invalid or mismatched portable marker".into());
                }
                json!({"markerSha256":digest(&raw),"from":m["version"]})
            } else if lane == "windows-installed" {
                json!({"appId":"AD3PTInteractive.UEFNEntitlementManager","registrationVerified":false})
            } else {
                return Err("missing portable marker".into());
            }
        }
        _ => return Err("unsupported migration lane".into()),
    };
    let dir = manifest
        .canonicalize()?
        .parent()
        .ok_or("missing package directory")?
        .to_owned();
    let parent = root
        .parent()
        .ok_or("missing staging parent")?
        .canonicalize()?;
    if parent.starts_with(&dir)
        || parent.starts_with(legacy.parent().ok_or("missing installation")?)
    {
        return Err("stage outside package and legacy trees".into());
    }
    let mut names = vec!["utm.exe", "utm-desktop.exe"];
    match info["loader"].as_str() {
        Some("dynamic") if !cfg!(target_env = "msvc") => names.push("WebView2Loader.dll"),
        Some("linked") if cfg!(target_env = "msvc") => {}
        _ => return Err("Unexpected WebView2 linking mode.".into()),
    }
    if info["files"]
        .as_object()
        .is_none_or(|o| o.len() != names.len())
    {
        return Err("The native manifest must declare the complete payload.".into());
    }
    if cfg!(target_env = "msvc") && dir.join("WebView2Loader.dll").try_exists()? {
        return Err("Unexpected loader for a statically linked build.".into());
    }
    let mut payloads = vec![];
    for name in names {
        let file = dir.join(name);
        regular(&file)?;
        let bytes = catalog::read(&file)?;
        if bytes.is_empty()
            || info["files"][name]["size"] != bytes.len()
            || info["files"][name]["sha256"] != digest(&bytes)
        {
            return Err(format!("package mismatch for {name}").into());
        }
        payloads.push((name, bytes));
    }
    let receipt = json!({"lane":lane,"channel":channel,"legacy":executable(&legacy)?,"manifestSha256":pin,"state":"staged","launch":"legacy"});
    create_dir(root)?;
    for (name, bytes) in payloads {
        put(root, name, &bytes)?;
        check(root, name, &bytes)?;
    }
    put(root, "manifest.json", &manifest_bytes)?;
    put(root, "staged.json", receipt.to_string().as_bytes())?;
    Ok(receipt)
}

pub fn command(args: &[String]) -> Result<Value> {
    let [action, dir, rest @ ..] = args else {
        return Err("expected handoff action and directory".into());
    };
    let root = Path::new(dir);
    match (action.as_str(),rest) {
        ("stage-client",[lane,legacy,manifest,pin])=>stage_client(root,lane,Path::new(legacy),Path::new(manifest),pin),
        ("prepare" | "verify",[source,prefs,legacy,decision @ ..]) => {
            let approved=match decision {
                []=>None,
                [flag,generation] if action=="verify" && flag=="--saved-binding" => Some(generation.as_str()),
                _=>return Err("Verify the saved binding with the reviewed generation.".into()),
            };
            let prepare = action == "prepare";
            let absolute: PathBuf = if prepare {
                let parent = root.parent().ok_or("missing parent")?;
                fs::canonicalize(if parent.as_os_str().is_empty() { Path::new(".") } else { parent })?
                    .join(root.file_name().ok_or("expected new recovery directory")?)
            } else { fs::canonicalize(root)? };
            let inputs = Inputs::load(&absolute,source,prefs,legacy)?;
            if prepare {
                create_dir(root)?;
                put(root,"writer.lock",b"")?;
            }
            let _guard = lock(root)?;
            if present(root,STOP)? { return Err("generation rolled back".into()); }
            if prepare {
                inputs.stage(root)?;
                Ok(serde_json::from_slice(&inputs.marker("staged"))?)
            } else { inputs.verify(root,approved) }
        }
        ("recover",[destination]) => {
            let _guard = lock(root)?;
            recover(root,Path::new(destination))
        }
        ("status" | "rollback",[]) => {
            let _guard = lock(root)?;
            if action == "rollback" && !present(root,STOP)? {
                put(root,STOP,br#"{"launch":"legacy"}"#)?;
            }
            let state = if present(root,STOP)? { "rolled-back" }
                else if present(root,VERIFIED)? { "receipt-present" }
                else if present(root,STAGED)? { "stage-present" }
                else { "interrupted" };
            Ok(json!({"state":state,"launch":"legacy","verified":false}))
        }
        _ => Err("handoff prepare/verify ROOT SOURCE PREFS LEGACY [--saved-binding GENERATION for verify only] | status/rollback ROOT | recover ROOT NEW_DIRECTORY".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Case(PathBuf);
    impl Drop for Case {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
    impl Case {
        fn new() -> Self {
            static ID: AtomicUsize = AtomicUsize::new(0);
            let base = std::env::temp_dir().join(format!(
                "utm-handoff-{}-{}",
                std::process::id(),
                ID.fetch_add(1, Ordering::Relaxed)
            ));
            create_dir(&base).unwrap();
            let case = Self(base);
            let inputs = case.0.join("inputs");
            create_dir(&inputs).unwrap();
            put(
                &inputs,
                "source.verse",
                include_bytes!("../tests/static.fixture"),
            )
            .unwrap();
            put(
                &inputs,
                "prefs.json",
                br#"{"config":{"generateStorefrontBinding":false}}"#,
            )
            .unwrap();
            put(&inputs, "old.exe", b"fixture only").unwrap();
            case
        }

        fn run(&self, action: &str) -> Result<Value> {
            let mut args = vec![
                action.to_string(),
                self.0.join("journal").to_str().unwrap().into(),
            ];
            if matches!(action, "prepare" | "verify") {
                for name in ["source.verse", "prefs.json", "old.exe"] {
                    args.push(self.0.join("inputs").join(name).to_str().unwrap().into());
                }
            } else if action == "recover" {
                args.push(self.0.join("copies").to_str().unwrap().into());
            }
            command(&args)
        }
    }

    #[test]
    fn reopen_rollback_and_independent_restore() {
        let c = Case::new();
        let stage = c.run("prepare").unwrap();
        assert!(c.run("prepare").is_err());
        let proof = c.run("verify").unwrap();
        assert_eq!(proof["state"], "reopened");
        assert_eq!(proof["generation"], stage["generation"]);
        assert_eq!(proof["launch"], "legacy");
        assert_eq!(proof, c.run("verify").unwrap());
        assert_eq!(c.run("rollback").unwrap()["state"], "rolled-back");
        assert!(c.run("verify").is_err());
        fs::remove_file(c.0.join("inputs/source.verse")).unwrap();
        c.run("recover").unwrap();
        assert_eq!(
            get(&c.0.join("copies"), "original.verse").unwrap(),
            include_bytes!("../tests/static.fixture").as_slice()
        );
        assert!(c.run("recover").is_err());
    }

    #[test]
    fn damage_busy_writer_and_changed_client_block_proof() {
        let c = Case::new();
        c.run("prepare").unwrap();
        let root = c.0.join("journal");
        let guard = lock(&root).unwrap();
        assert!(c.run("rollback").is_err());
        drop(guard);
        for name in [
            STAGED,
            "native.snapshot",
            "original.verse",
            "preferences.json",
            PLAN,
        ] {
            let good = get(&root, name).unwrap();
            fs::write(root.join(name), b"{").unwrap();
            assert!(c.run("verify").is_err());
            assert!(!present(&root, VERIFIED).unwrap());
            fs::write(root.join(name), good).unwrap();
        }
        fs::write(c.0.join("inputs/old.exe"), b"changed").unwrap();
        assert!(c.run("verify").is_err());
    }

    #[test]
    fn absent_registry_only_matches_empty_list() {
        for (keys, expected) in [(json!([]), "reopened"), (json!(["published"]), "review")] {
            let c = Case::new();
            fs::write(
                c.0.join("inputs/prefs.json"),
                json!({"config":{},"retiredVerseKeys":keys}).to_string(),
            )
            .unwrap();
            c.run("prepare").unwrap();
            assert_eq!(c.run("verify").unwrap()["state"], expected);
        }
    }
    #[test]
    fn saved_binding_needs_exact_bytes_and_explicit_review_of_this_generation() {
        for saved in [true, false] {
            let c = Case::new();
            let dir = c.0.join("inputs");
            let source = dir.join("AlpineShop.verse");
            let prefs = dir.join("prefs.json");
            let original = include_bytes!("../tests/legacy-preset.fixture");
            let mut settings: Value =
                serde_json::from_slice(include_bytes!("../tests/legacy-preset.json")).unwrap();
            settings.as_object_mut().unwrap().remove("schemaVersion");
            settings["config"]["generateStorefrontBinding"] = json!(!saved);
            let raw = if saved {
                original.to_vec()
            } else {
                verse::generate_for(
                    &catalog::parse(original).unwrap(),
                    false,
                    "AlpineShop.verse",
                )
                .unwrap()["verse"]
                    .as_str()
                    .unwrap()
                    .as_bytes()
                    .to_vec()
            };
            let unchanged = settings.to_string();
            fs::write(&prefs, &unchanged).unwrap();
            fs::write(&source, &raw).unwrap();
            let root = c.0.join("custom");
            let run = |action: &str, decision: Option<&str>| {
                let mut args = vec![
                    action.to_string(),
                    root.to_str().unwrap().into(),
                    source.to_str().unwrap().into(),
                    prefs.to_str().unwrap().into(),
                    dir.join("old.exe").to_str().unwrap().into(),
                ];
                if let Some(pin) = decision {
                    args.extend(["--saved-binding".into(), pin.into()]);
                }
                command(&args)
            };
            let stamp = run("prepare", None).unwrap();
            let pin = stamp["generation"].as_str().unwrap();
            let proposal = run("verify", None).unwrap();
            assert_eq!(proposal["state"], "review");
            assert_eq!(proposal["generation"], pin);
            assert_eq!(proposal["savedBinding"], saved);
            assert_eq!(proposal["displayedBinding"], !saved);
            assert_eq!(proposal["launch"], "legacy");
            assert!(run("verify", Some(&"0".repeat(64))).is_err());
            assert!(!present(&root, VERIFIED).unwrap());
            let approved = run("verify", Some(pin)).unwrap();
            assert_eq!(approved["state"], "reopened");
            assert_eq!(approved["savedBinding"], saved);
            assert_eq!(approved["launch"], "legacy");
            assert_eq!(approved, run("verify", Some(pin)).unwrap());
            assert_eq!(run("verify", None).unwrap()["state"], "review");
            assert_eq!(fs::read(&source).unwrap(), raw);
            let archived = get(&root, "native.snapshot").unwrap();
            assert!(catalog::verify_snapshot_source(&archived, &raw).is_ok());
            assert!(catalog::verify_snapshot_source(&archived, &raw[1..]).is_err());
            assert_eq!(
                get(&root, "preferences.json").unwrap(),
                unchanged.as_bytes()
            );
            assert_eq!(
                crate::preset::authoring(&get(&root, "native.snapshot").unwrap())
                    .unwrap()
                    .binding,
                saved
            );
            fs::write(&source, [&raw[..], b"\n"].concat()).unwrap();
            assert!(run("verify", Some(pin)).is_err());
            let other = c.0.join("different");
            let other_inputs = Inputs::load(
                &other,
                source.to_str().unwrap(),
                prefs.to_str().unwrap(),
                dir.join("old.exe").to_str().unwrap(),
            )
            .unwrap();
            create_dir(&other).unwrap();
            other_inputs.stage(&other).unwrap();
            let diff = other_inputs.verify(&other, None).unwrap();
            assert_eq!(diff["state"], "review");
            assert!(diff.get("savedBinding").is_none());
            assert!(other_inputs
                .verify(&other, Some(&digest(&other_inputs.plan)))
                .is_err());
            assert!(!present(&other, VERIFIED).unwrap());
        }
    }

    #[test]
    fn preserve_conflicting_draft_and_require_review() {
        let c = Case::new();
        let prefs = c.0.join("inputs/prefs.json");
        fs::write(&prefs, br#"{"config":{"unexpected":true}}"#).unwrap();
        assert!(c.run("prepare").is_err());
        fs::write(&prefs, br#"{"config":{},"entitlements":[]}"#).unwrap();
        c.run("prepare").unwrap();
        assert_eq!(
            c.run("verify").unwrap()["conflicts"],
            json!(["entitlements"])
        );
        assert!(!present(&c.0.join("journal"), VERIFIED).unwrap());
        c.run("recover").unwrap();
        assert_eq!(
            fs::read(prefs).unwrap(),
            get(&c.0.join("copies"), "preferences.json").unwrap()
        );
    }
}
