//! The two on-disk preview layouts written by 4.x. Read only the PNG for an
//! already referenced texture. The metadata sidecar is not path authority.
use super::{data, edit, fs, load, Cursor, Draft, Path, PathBuf, Raster, MAX_FILE};
use std::collections::{BTreeMap, HashSet};

const CACHE: &str = ".uem-icon-previews";
const MAX_REFERENCES: usize = 96;
const SOURCE_LIMIT: usize = 12 << 20;
const PIXEL_LIMIT: usize = 16 << 20;
const PREVIEW_LIMIT: usize = 2 << 20;
pub(super) type Images = BTreeMap<String, String>;

fn identifier(s: &str) -> bool {
    if s.len() > 128 || !edit::ident(s) {
        return false;
    }
    let name = s.to_ascii_uppercase();
    !matches!(name.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !["COM", "LPT"].iter().any(|k| {
            name.strip_prefix(k)
                .is_some_and(|v| matches!(v, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"))
        })
}
fn regular(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    !meta.file_type().is_symlink()
}
fn directory(path: &Path) -> bool {
    path.symlink_metadata()
        .is_ok_and(|m| regular(&m) && m.is_dir())
}
fn content(project: &Path, d: &Draft) -> Option<PathBuf> {
    if !project.extension()?.eq_ignore_ascii_case("uefnproject") || !d.bound_to(project).ok()? {
        return None;
    }
    let base = project.canonicalize().ok()?.parent()?.to_owned();
    let selected = d.managed_path()?.parent()?;
    if !selected.file_name()?.eq_ignore_ascii_case("Content") {
        return None;
    }
    let mut here = base.clone();
    for folder in selected.strip_prefix(&base).ok()?.components() {
        let std::path::Component::Normal(s) = folder else {
            return None;
        };
        here.push(s);
        if !directory(&here) {
            return None;
        }
    }
    let canonical = here.canonicalize().ok()?;
    (canonical == here && canonical.starts_with(&base)).then_some(canonical)
}
fn preview(root: &Path, expression: &str) -> Option<PathBuf> {
    let (folder, name) = expression.split_once('.')?;
    if !identifier(folder) || !identifier(name) {
        return None;
    }
    for hidden in [true, false] {
        let mut dir = root.to_path_buf();
        if hidden {
            dir.push(CACHE);
            if !directory(&dir) {
                continue;
            }
        }
        dir.push(folder);
        if !directory(&dir) {
            continue;
        }
        let file = dir.join(format!("{name}.png"));
        let Ok(meta) = file.symlink_metadata() else {
            continue;
        };
        if !regular(&meta) || !meta.is_file() || file.canonicalize().ok()? != file {
            return None;
        }
        return Some(file);
    }
    None
}
pub(super) fn read(project: &Path, d: &Draft, preferred: &str, budget: usize) -> Images {
    let mut images = Images::new();
    let Some(root) = content(project, d) else {
        return images;
    };
    let mut bytes = SOURCE_LIMIT;
    let mut pixels = PIXEL_LIMIT;
    let mut remaining = budget.min(PREVIEW_LIMIT);
    let mut seen = HashSet::new();
    let rows = edit::rows(&d.data);
    let first = rows
        .iter()
        .find(|(r, _)| r["id"] == preferred)
        .map(|(r, _)| *r);
    for row in first.into_iter().chain(rows.iter().map(|(r, _)| *r)) {
        let expr = edit::text(&row["iconTexture"]);
        if seen.len() >= MAX_REFERENCES || remaining < 32 || pixels == 0 || bytes == 0 {
            break;
        }
        if !seen.insert(expr) {
            continue;
        }
        let Some(path) = preview(&root, expr) else {
            continue;
        };
        let Ok(b) = load(&path, bytes.min(MAX_FILE)) else {
            continue;
        };
        bytes -= b.len();
        if preview(&root, expr).as_deref() != Some(&path) {
            continue;
        }
        let mut decoder = png::Decoder::new(Cursor::new(&b));
        let Ok(header) = decoder.read_header_info() else {
            continue;
        };
        let Some(area) = (header.width as usize).checked_mul(header.height as usize) else {
            continue;
        };
        if area > pixels {
            continue;
        }
        pixels -= area;
        let Ok(image) = Raster::decode(&b).and_then(|r| r.thumb(160)) else {
            continue;
        };
        let encoded = data(&image);
        if encoded.len() > remaining {
            continue;
        }
        remaining -= encoded.len();
        images.insert(expr.to_owned(), encoded);
    }
    images
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};
    const OTHER: &[u8] = include_bytes!("../../../brand/utm-128.png");

    struct Case(PathBuf);
    impl Drop for Case {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn fixture() -> (Case, PathBuf, PathBuf, Draft) {
        let dir = std::env::temp_dir().join(format!(
            "utm-previews-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let dir = Case(dir);
        let desc = dir.0.join("PineRidge.uefnproject");
        let content = dir.0.join("Content");
        fs::write(
            &desc,
            br#"{"title":"Pine Ridge","plugins":[{"name":"PineRidge","bIsRoot":true}]}"#,
        )
        .unwrap();
        fs::create_dir(&content).unwrap();
        fs::write(
            content.join("managed_transactions.verse"),
            include_bytes!("../../../tests/static.fixture"),
        )
        .unwrap();
        let draft = Draft::open(&desc).unwrap();
        (dir, desc, content, draft)
    }
    #[test]
    fn reads_only_referenced_png_with_hidden_cache_precedence() {
        let (_case, project, c, d) = fixture();
        let get = || read(&project, &d, &d.selection, 4 << 20);
        assert!(get().is_empty());
        fs::create_dir(c.join("Icons")).unwrap();
        let legacy = c.join("Icons/Pass.png");
        fs::write(&legacy, OTHER).unwrap();
        let older = get();
        assert_eq!(older.len(), 1);
        assert!(older.contains_key("Icons.Pass"));
        let cache = c.join(CACHE).join("Icons");
        fs::create_dir_all(&cache).unwrap();
        let file = cache.join("Pass.png");
        let side = cache.join("Pass.json");
        fs::write(
            &side,
            br#"{"filePath":"../../Icons/Other.png","assetName":"Other"}"#,
        )
        .unwrap();
        fs::write(cache.join("Other.png"), OTHER).unwrap();
        fs::write(&file, super::super::MARK).unwrap();
        let newer = get();
        assert_eq!(newer.len(), 1);
        assert_ne!(newer, older);
        assert_eq!(
            newer["Icons.Pass"],
            data(
                &Raster::decode(super::super::MARK)
                    .unwrap()
                    .thumb(160)
                    .unwrap()
            )
        );
        assert!(read(&project, &d, &d.selection, newer["Icons.Pass"].len() - 1).is_empty());
        assert_eq!(fs::read(&legacy).unwrap(), OTHER);
        assert_eq!(fs::read(&file).unwrap(), super::super::MARK);
        assert!(side.exists());
        fs::write(&file, b"broken file").unwrap();
        assert!(get().is_empty());
        fs::remove_file(&file).unwrap();
        assert_eq!(get(), older);
        let other = c.join("Other.uefnproject");
        fs::write(&other, b"{}").unwrap();
        assert!(read(&other, &d, "", usize::MAX).is_empty());
        assert!(read(d.managed_path().unwrap(), &d, "", usize::MAX).is_empty());
    }
    #[test]
    fn refuses_special_names_and_unscoped_references() {
        for invalid in [
            ".",
            "../",
            "A/B",
            "Folder:",
            "A\\B",
            "P.ass",
            "Lpt2",
            "_x/Pass",
            "COM1",
            "Aux",
            "NUL",
            "123",
            "CON",
            &"a".repeat(129),
        ] {
            assert!(!identifier(invalid), "{invalid}");
        }
        assert!(identifier("Sky_9"));
    }
    #[cfg(unix)]
    #[test]
    fn refuses_linked_folder_and_file() {
        use std::os::unix::fs::symlink;
        let (case, desc, c, d) = fixture();
        fs::write(case.0.join("Pass.png"), OTHER).unwrap();
        let icons = c.join("Icons");
        symlink(&case.0, &icons).unwrap();
        assert!(read(&desc, &d, "", 4 << 20).is_empty());
        fs::remove_file(&icons).unwrap();
        fs::create_dir(&icons).unwrap();
        symlink(case.0.join("Pass.png"), icons.join("Pass.png")).unwrap();
        assert!(read(&desc, &d, "", 4 << 20).is_empty());
    }
}
