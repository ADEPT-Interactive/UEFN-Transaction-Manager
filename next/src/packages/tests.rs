//! Inert headers only. A separate integration run exercises the archived binaries.
use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        static N: AtomicUsize = AtomicUsize::new(1);
        let p = std::env::temp_dir().join(format!(
            "utm-store-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn path(&self, leaf: &str) -> PathBuf {
        self.0.join(leaf)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn example(root: &Path, name: &str, version: &str) -> (PathBuf, String) {
    let folder = root.join(name);
    fs::create_dir_all(folder.join("licenses/rust")).unwrap();
    let mut bin = vec![0u8; 128];
    if WINDOWS {
        bin[..2].copy_from_slice(b"MZ");
        bin[60] = 64;
        bin[64..70].copy_from_slice(b"PE\0\0\x64\x86");
        bin[86] = 2;
        bin[88..90].copy_from_slice(&[11, 2]);
    } else {
        bin[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
        bin[16] = 3;
        bin[18] = 62;
    }
    let mut entries = vec![];
    let mut sums = BTreeMap::new();
    for (file, bytes) in [
        (CLI, bin.clone()),
        (GUI, bin),
        ("LICENSE", name.as_bytes().into()),
        ("licenses/rust/legal.txt", b"Notice".to_vec()),
    ] {
        let file_path = folder.join(file);
        fs::write(&file_path, &bytes).unwrap();
        #[cfg(unix)]
        if matches!(file, CLI | GUI) {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&file_path, fs::Permissions::from_mode(0o700)).unwrap();
        }
        entries.push(json!({"path":file,"sha256":hash(&bytes),"size":bytes.len()}));
        sums.insert(file, hash(&bytes));
    }
    let doc = serde_json::to_vec(
        &json!({"product":PRODUCT,"format":"utm.offline.1","version":version,
         "os":std::env::consts::OS,"arch":std::env::consts::ARCH,
         "loader":if WINDOWS{"webview2-static"}else{"webkitgtk-4.1"},"files":entries}),
    )
    .unwrap();
    let pin = hash(&doc);
    sums.insert(MANIFEST, pin.clone());
    let sums = sums
        .iter()
        .map(|(name, h)| format!("{h}  {name}\n"))
        .collect::<String>();
    fs::write(folder.join(MANIFEST), doc).unwrap();
    fs::write(folder.join(LIST), sums).unwrap();
    (folder.join(MANIFEST), pin)
}

#[test]
fn package_names_and_versions() {
    for bad in [
        "../utm",
        "/utm-desktop",
        "licenses/../con.txt",
        "licenses/AUX.txt",
        "licenses/e:stream.txt",
        "audit//entry.json",
        "licenses/..\\evil.txt",
        "audit/bin.dll",
        "A.exe",
        "licenses/Cópy.txt",
        "licenses/CON.notes.txt",
        "licenses/COM2.txt",
        "licenses/x/.txt",
    ] {
        assert!(!name_allowed(bad), "{bad}");
    }
    for v in [
        "4.6.1",
        "05.0.1",
        "5.0.0-test",
        "5.0.0-rc.1+tag",
        "5.0.0-beta.00",
        "5.0.0-alpha.1.2",
        "5.0.0-rc.1000000000000",
        "5.00.0",
    ] {
        assert!(version(v).is_err(), "{v}");
    }
    assert!(version("5.2.10").unwrap() > version("5.2.3").unwrap());
    assert!(version("5.2.3").unwrap() > version("5.2.3-rc.9").unwrap());
    assert!(version("5.2.3-rc.1").unwrap() > version("5.2.3-beta.19").unwrap());
}

#[test]
fn inspect_rejects_damage_links_and_unexpected_files_before_writing() -> Result<()> {
    let s = Scratch::new();
    let store = s.path("store");
    let (file, h) = example(&s.0, "valid", VERSION);
    assert_eq!(inspect(&file, &h)?["verified"], true);
    assert!(stage(&file, &"0".repeat(64), &store).is_err());
    let forbidden = file.with_file_name("extra.dll");
    fs::write(&forbidden, "anything")?;
    assert!(stage(&file, &h, &store).is_err());
    fs::remove_file(&forbidden)?;
    let cli = file.with_file_name(CLI);
    let original = fs::read(&cli)?;
    let alias = s.path("hardlink");
    fs::hard_link(&cli, &alias)?;
    assert!(inspect(&file, &h).is_err());
    fs::remove_file(alias)?;
    let mut altered = original.clone();
    altered[123] ^= 1;
    fs::write(&cli, altered)?;
    assert!(stage(&file, &h, &store).is_err());
    fs::write(&cli, &original)?;
    let folder = file.with_file_name("licenses");
    fs::rename(&folder, s.path("outside"))?;
    #[cfg(unix)]
    std::os::unix::fs::symlink(s.path("outside"), &folder)?;
    assert!(stage(&file, &h, &store).is_err());
    assert!(!store.exists());
    Ok(())
}

#[test]
fn fail_closed_against_wrong_platform_loader_and_ambiguous_metadata() -> Result<()> {
    let s = Scratch::new();
    let (file, _) = example(&s.0, "root", VERSION);
    let doc: Value = serde_json::from_slice(&fs::read(&file)?)?;
    for (where_, bad) in [
        ("/os", json!("other")),
        ("/arch", json!("universal")),
        ("/loader", json!("electron")),
        ("/files/0/path", json!("../../data")),
        ("/files/1/path", json!(CLI)),
        ("/files/0/size", json!(MAX_ITEM + 1)),
        ("/version", json!("4.6.1")),
        ("/format", json!("utm.native.2")),
    ] {
        let mut row = doc.clone();
        *row.pointer_mut(where_).unwrap() = bad;
        let raw = serde_json::to_vec(&row)?;
        fs::write(&file, &raw)?;
        assert!(Release::plan(&file, &hash(&raw)).is_err(), "{where_}");
    }
    let raw = doc.to_string().replacen('{', "{\"arch\":\"x86_64\",", 1);
    fs::write(&file, &raw)?;
    assert!(Release::plan(&file, &hash(raw.as_bytes())).is_err());
    Ok(())
}

#[test]
fn explicit_stage_skip_rollback_and_optimistic_conflicts() -> Result<()> {
    let s = Scratch::new();
    let store = s.path("store");
    let (a, ha) = example(&s.0, "a", VERSION);
    let (b, hb) = example(&s.0, "b", "8.5.0");
    assert_eq!(status(&store)?["head"], "initial");
    assert!(!store.exists());
    assert_eq!(stage(&a, &ha, &store)?["reused"], false);
    assert_eq!(stage(&a, &ha, &store)?["reused"], true);
    let initial = select(&store, &ha, "initial")?;
    assert_eq!(initial["selected"]["manifestSha256"], ha);
    assert!(initial["previous"].is_null() && initial["started"] == false);
    stage(&b, &hb, &store)?;
    assert!(select(&store, &hb, "initial").is_err());
    assert_eq!(status(&store)?["head"], initial["head"]);
    let update = select(&store, &hb, text(&initial["head"]))?;
    assert_eq!(update["previous"]["manifestSha256"], ha);
    assert!(select(&store, &ha, text(&update["head"])).is_err());
    assert!(rollback(&store, &hb, text(&initial["head"])).is_err());
    assert!(rollback(&store, &ha, text(&update["head"])).is_err());
    let (c, hc) = example(&s.0, "c", "8.5.0");
    stage(&c, &hc, &store)?;
    assert!(select(&store, &hc, text(&update["head"])).is_err());
    fs::write(store.join(&hb).join(GUI), b"damaged")?;
    let damaged = status(&store)?;
    assert_eq!(damaged["selected"]["verified"], false);
    assert!(damaged["selected"]["desktopPath"].is_null());
    assert!(stage(&b, &hb, &store).is_err());
    let back = rollback(&store, &hb, text(&update["head"]))?;
    assert_eq!(back["selected"]["manifestSha256"], ha);
    assert!(back["head"] != initial["head"] && back["canRollback"] == false);
    assert!(select(&store, &hc, text(&back["head"])).is_err());
    assert!(store.join(&hb).join(MANIFEST).is_file());
    assert!(inspect(&a, &ha).is_ok() && inspect(&b, &hb).is_ok());
    Ok(())
}

#[test]
fn torn_selection_lock_and_changed_receipt() -> Result<()> {
    let s = Scratch::new();
    let store = s.path("store");
    let (a, h) = example(&s.0, "a", VERSION);
    stage(&a, &h, &store)?;
    let broken = new_pending(&store, "selection")?;
    fs::write(broken.join("choice.json"), b"{")?;
    assert_eq!(status(&store)?["head"], "initial");
    let (_, lock) = open_store(&store, false)?;
    assert!(select(&store, &h, "initial").is_err());
    drop(lock);
    let selected = select(&store, &h, "initial")?;
    assert_eq!(selected["sequence"], 1);
    let back = rollback(&store, &h, text(&selected["head"]))?;
    assert!(back["selected"].is_null());
    let event = store.join("selection-00000001/choice.json");
    fs::write(&event, b"{}")?;
    assert!(status(&store).is_err());
    assert!(select(&store, &h, "initial").is_err());
    Ok(())
}
