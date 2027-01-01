use std::path::Path;
use utm_desktop::utm::{catalog::Result, host::Host};

pub fn check_paths(prefix: &str, content: &str, reported: &str) -> Result<&'static str> {
    let prefix = Path::new(prefix);
    let content = Path::new(content);
    if !prefix.is_absolute() || !prefix.is_dir() {
        return Err("Choose an accessible absolute Wine prefix directory.".into());
    }
    if !content.is_absolute()
        || !content.is_dir()
        || !content
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("Content"))
    {
        return Err("Enter the absolute Linux path to the project's Content directory.".into());
    }
    let result = Host::Wine(prefix)
        .preflight(content, reported)
        .map_err(|err| {
            format!("Check the drive mapping, path spelling and access permissions. {err}")
        })?;
    if result["contentMatches"] != true {
        return Err(
            "The paths refer to different directories. Check the project and prefix.".into(),
        );
    }
    Ok("Both paths resolve to the selected Content directory. Editor identity and connectivity remain unverified.")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mapping_requires_same_content() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("utm-paths-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let content = root.join("drive_c/Island One/Content");
        fs::create_dir_all(&content).unwrap();
        fs::create_dir_all(root.join("drive_c/Other/Content")).unwrap();
        let check =
            |reported| check_paths(root.to_str().unwrap(), content.to_str().unwrap(), reported);
        assert!(check(r"C:\Island One\Content").is_ok());
        assert!(check(r"C:\Other\Content").is_err());
        assert!(check(r"C:\Other\..\Island One\Content").is_err());
        assert!(check("relative").is_err());
        #[cfg(unix)]
        {
            fs::create_dir(root.join("dosdevices")).unwrap();
            std::os::unix::fs::symlink(root.join("drive_c"), root.join("dosdevices/d:")).unwrap();
            assert!(check(r"D:\Island One\Content").is_ok());
            std::os::unix::fs::symlink(&root, root.join("drive_c/escape")).unwrap();
            assert!(check(r"D:\escape")
                .unwrap_err()
                .to_string()
                .contains("escaped"));
        }
        fs::remove_dir_all(root).unwrap();
    }
}

pub fn workflow(
    project: &Path,
    prefix: &Path,
    pid: u32,
    log: &Path,
    compile: bool,
) -> std::result::Result<String, String> {
    #[cfg(target_os = "linux")]
    {
        let report = utm_desktop::utm::wine::workflow(project, prefix, pid, log, compile)
            .map_err(|e| e.to_string())?;
        if !compile {
            return Ok(format!(
                "Workflow listener verified for PID {pid}. This does not verify textures."
            ));
        }
        let details = utm_desktop::utm::edit::list(&report["diagnostics"])
            .filter_map(|d| d["message"].as_str())
            .take(4)
            .collect::<Vec<_>>()
            .join("\n");
        Ok(format!(
            "{} errors · {} warnings\n{}\n{}",
            report["errors"],
            report["warnings"],
            utm_desktop::utm::edit::text(&report["next"]),
            details.chars().take(900).collect::<String>()
        ))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (project, prefix, pid, log, compile);
        Err("Wine Workflow requires native Linux.".to_owned())
    }
}
