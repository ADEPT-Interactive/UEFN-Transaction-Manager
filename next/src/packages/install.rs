//! A side-by-side Windows directory install. Registration and the 4.x product are
//! outside this module. NSIS supplies its own verified package and a new menu link.
//! Never enumerate profiles, run installed programs or recursively remove a tree.
use super::*;
const APP: &str = "UEFN Transaction Manager 5";
const SHORTCUT: &str = "UEFN Transaction Manager 5.lnk";
const RECEIPT: &str = "install.json";
const NATIVE: &str = "native";

fn verify(dir: &Path, pin: &str, link: &Path) -> Result<Release> {
    local_dir(dir)?;
    let mut files = HashSet::from([RECEIPT.to_string(), NATIVE.to_string()]);
    scan(dir, "", &mut files, &mut HashSet::new())?;
    if !files.is_empty() {
        return Err("Incomplete side-by-side installation.".into());
    }
    let receipt: Value = serde_json::from_slice(&read_small(&dir.join(RECEIPT), 4096)?)?;
    let link_hash = hash(&read_small(link, 1 << 20)?);
    if receipt != json!({"format":"utm.windows.install.1","manifest":pin,"link":link_hash}) {
        return Err("Installation receipt or menu link changed. Leave this copy in place.".into());
    }
    let release = Release::plan(&dir.join(NATIVE).join(MANIFEST), pin)?;
    release.verify(None)?;
    Ok(release)
}
fn same_directory(left: &Path, right: &Path) -> Result<bool> {
    Ok(left.canonicalize()? == right.canonicalize()?)
}
fn exact_remove(root: &Path, release: &Release) -> Result<()> {
    // Only retire the files authenticated by the installer. Unknown files must survive.
    let program = root.join(NATIVE);
    let mut dirs = std::collections::BTreeSet::new();
    for (name, entry) in &release.files {
        let path = program.join(name);
        verify_file(&path, name, entry, None)?;
        fs::remove_file(&path)?;
        for dir in Path::new(name).ancestors().skip(1) {
            if !dir.as_os_str().is_empty() {
                dirs.insert(program.join(dir));
            }
        }
    }
    for dir in dirs.into_iter().rev() {
        fs::remove_dir(dir)?;
    }
    fs::remove_dir(program)?;
    fs::remove_file(root.join(RECEIPT))?;
    fs::remove_dir(root)?;
    Ok(())
}
fn run(mode: &str, profile: &Path, source: &Path, id: &str) -> Result<Value> {
    let profile = local_dir(profile)?;
    let programs = local_dir(&profile.join("Programs"))?;
    let menu = local_dir(&profile.join("Menu"))?;
    let dest = programs.join(APP);
    let link = menu.join(SHORTCUT);
    let dist = Release::plan(source, id)?;
    dist.verify(None)?;
    if dist.doc["version"] != VERSION
        || !same_directory(
            &dist.root,
            &std::env::current_exe()?
                .parent()
                .ok_or("Missing installer program.")?,
        )?
    {
        return Err("The setup helper and package must come from the same reviewed build.".into());
    }
    // A profile guard also prevents a private installer being used on the live account.
    let sentinel = profile.join("DISPOSABLE-UTM-TEST");
    if read_small(&sentinel, 128)? != b"utm.private.install.1\n" {
        return Err("Missing isolated profile.".into());
    }
    let guard = File::options().read(true).write(true).open(&sentinel)?;
    guard
        .try_lock()
        .map_err(|_| "Another installer is active.")?;
    let outcome = match mode {
        "install" => {
            if present(&dest)? || present(&link)? {
                return Err("An app or shortcut already exists. Nothing was overwritten.".into());
            }
            let launch = dist
                .root
                .parent()
                .ok_or("Missing installer directory.")?
                .join("menu.lnk");
            let bytes = read_small(&launch, 1 << 20)?;
            if !bytes.starts_with(b"\x4c\0\0\0\x01\x14\x02\0") {
                return Err("Invalid menu shortcut.".into());
            }
            let pending = new_pending(&programs, "install")?;
            let program = pending.join(NATIVE);
            private_dir(&program)?;
            dist.verify(Some(&program))?;
            let receipt =
                json!({"format":"utm.windows.install.1","manifest":id,"link":hash(&bytes)});
            write_new(&pending.join(RECEIPT), receipt.to_string().as_bytes())?;
            verify(&pending, id, &launch)?;
            if present(&link)? || present(&dest)? {
                return Err("An app or shortcut appeared during installation.".into());
            }
            fs::rename(&pending, &dest)?;
            if let Err(e) = write_new(&link, &bytes) {
                if !present(&pending)? {
                    fs::rename(&dest, &pending)?;
                }
                return Err(e);
            }
            verify(&dest, id, &link)?;
            "installed"
        }
        "verify" => {
            verify(&dest, id, &link)?;
            "verified"
        }
        "remove" => {
            verify(&dest, id, &link)?;
            if dist.root.starts_with(&dest) {
                return Err("Use a separate trusted installer for removal.".into());
            }
            let quarantine = new_pending(&programs, "retire")?;
            let app = quarantine.join("original");
            let retired_link = quarantine.join("menu.lnk");
            fs::rename(&link, &retired_link)?;
            if let Err(e) = fs::rename(&dest, &app) {
                if !present(&link)? {
                    fs::rename(&retired_link, &link)?;
                }
                return Err(e.into());
            }
            let old = match verify(&app, id, &retired_link) {
                Ok(old) => old,
                Err(e) => {
                    if !present(&dest)? {
                        fs::rename(&app, &dest)?;
                    }
                    if !present(&link)? {
                        fs::rename(&retired_link, &link)?;
                    }
                    return Err(e);
                }
            };
            exact_remove(&app, &old)?;
            fs::remove_file(retired_link)?;
            fs::remove_dir(quarantine)?;
            "removed"
        }
        _ => return Err("Unknown installer operation.".into()),
    };
    Ok(json!({"state":outcome,"package":id,"registration":false,"autoUpdate":false}))
}
pub fn command(args: &[String]) -> Result<Value> {
    match args {
        [mode, profile, source, id, confirm] if confirm == "--confirm" => {
            run(mode, Path::new(profile), Path::new(source), id)
        }
        _ => Err("Use the matching private UTM setup package.".into()),
    }
}
