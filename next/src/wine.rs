//! Explicit Wine Workflow probe. Never enumerate user processes or dump command
//! lines or environment variables. No Wine, editor or shell is launched.
use crate::{catalog::Result, host};
#[cfg(any(target_os = "linux", all(windows, test)))]
mod http;
use std::path::{Path, PathBuf};

fn mapped(prefix: &Path, reported: &str) -> Result<PathBuf> {
    let mapping = host::wine(prefix, reported)?;
    Ok(PathBuf::from(
        mapping["path"].as_str().ok_or("Invalid Wine mapping")?,
    ))
}
fn project_argument(cmd: &[u8]) -> Result<&str> {
    let mut items = cmd.split(|c| *c == 0).filter(|s| !s.is_empty());
    let editor = std::str::from_utf8(items.next().ok_or("No process arguments")?)?;
    if !editor
        .rsplit(['\\', '/'])
        .next()
        .is_some_and(|n| n.eq_ignore_ascii_case("UnrealEditorFortnite-Win64-Shipping.exe"))
    {
        return Err("PID is not the expected Wine editor".into());
    }
    let mut project = None;
    for raw in items {
        let arg = std::str::from_utf8(raw)?;
        if arg.to_ascii_lowercase().ends_with(".uefnproject") {
            if project.is_some() {
                return Err("Ambiguous project arguments".into());
            }
            project = Some(arg);
        }
    }
    project.ok_or("Launch the editor with one absolute mapped project descriptor".into())
}
fn started(stat: &str) -> Result<u64> {
    // Field 2 (comm) may contain spaces and parentheses. Field 3 follows the last ')'.
    stat.rsplit_once(')')
        .and_then(|(_, tail)| tail.split_whitespace().nth(19))
        .and_then(|s| s.parse().ok())
        .filter(|n| *n > 0)
        .ok_or("Cannot identify process start time".into())
}
fn listener(table: &str, uid: u32, port: u16) -> Result<u64> {
    let suffix = format!(":{port:04X}");
    let mut matches = table
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>())
        .filter(|cols| {
            cols.get(1).is_some_and(|s| s.ends_with(&suffix)) && cols.get(3) == Some(&"0A")
        });
    let row = matches
        .next()
        .ok_or_else(|| format!("No IPv4 loopback listener on {port}"))?;
    if matches.next().is_some()
        || !row[1].starts_with("0100007F:")
        || row.get(7).and_then(|s| s.parse().ok()) != Some(uid)
    {
        return Err(format!("Ambiguous or foreign listener on {port}").into());
    }
    row.get(9)
        .and_then(|s| s.parse().ok())
        .filter(|n| *n > 0)
        .ok_or("Missing listener inode".into())
}

fn prefix_argument(bytes: &[u8]) -> Result<Option<&Path>> {
    let mut items = bytes
        .split(|c| *c == 0)
        .filter_map(|s| s.strip_prefix(b"WINEPREFIX="));
    let result = items
        .next()
        .map(|b| std::str::from_utf8(b).map(Path::new))
        .transpose()?;
    if items.next().is_some() || result.is_some_and(|v| !v.is_absolute()) {
        return Err("Invalid Wine prefix in editor process".into());
    }
    Ok(result)
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Observation {
    birth: u64,
    workflow: u64,
    epic: Option<u64>,
    guest: String,
}
struct Witnesses<'a> {
    uid: u32,
    owner: u32,
    same_network: bool,
    birth: u64,
    latest_birth: u64,
    cmd: &'a [u8],
    tcp: &'a str,
    descriptors: &'a [PathBuf],
    log: &'a crate::Value,
    observed_prefix: &'a Path,
}
impl Witnesses<'_> {
    fn verify(&self, project: &Path, prefix: &Path, log: &Path, epic: bool) -> Result<Observation> {
        if self.owner != self.uid || !self.same_network {
            return Err("Editor must belong to the same user and network namespace".into());
        }
        if self.birth == 0 || self.birth != self.latest_birth {
            return Err("Editor PID changed".into());
        }
        if self.observed_prefix.canonicalize()? != prefix {
            return Err("Selected Wine prefix does not match the editor process".into());
        }
        let guest = project_argument(self.cmd)?;
        if mapped(prefix, guest)? != project {
            return Err("Editor command line does not match the selected project".into());
        }
        let owned = |port| -> Result<u64> {
            let inode = listener(self.tcp, self.uid, port)?;
            if !self
                .descriptors
                .contains(&PathBuf::from(format!("socket:[{inode}]")))
            {
                return Err("Cannot prove editor socket ownership. Check sandbox permissions and Wine socket ownership.".into());
            }
            Ok(inode)
        };
        if !self.descriptors.iter().any(|f| f == log) {
            return Err(
                "Cannot prove the editor owns the selected log. Check sandbox permissions.".into(),
            );
        }
        if self.log["state"] != "opened"
            || mapped(prefix, crate::edit::text(&self.log["project"]))? != project
        {
            return Err("Active editor log does not match the selected project".into());
        }
        Ok(Observation {
            birth: self.birth,
            workflow: owned(1962)?,
            epic: if epic { Some(owned(8000)?) } else { None },
            guest: guest.into(),
        })
    }
}

#[cfg(target_os = "linux")]
mod session;
#[cfg(target_os = "linux")]
pub use session::{workflow, Binding};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn require_explicit_project_and_listener() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("utm-wine-probe-{}", std::process::id()));
        std::fs::create_dir(&dir)?;
        let drive = dir.join("drive_c");
        std::fs::create_dir(&drive)?;
        let selected = drive.join("Island One.uefnproject");
        std::fs::write(&selected, b"{}")?;
        let cmd =
            b"C:\\Editor\\UnrealEditorFortnite-Win64-Shipping.exe\0C:\\Island One.uefnproject\0";
        assert_eq!(
            mapped(&dir, project_argument(cmd)?)?,
            selected.canonicalize()?
        );
        assert!(project_argument(&[cmd.as_slice(), b"C:\\Other.uefnproject\0"].concat()).is_err());
        assert!(project_argument(b"wrong.exe\0C:\\Island One.uefnproject\0").is_err());
        assert!(mapped(&drive, project_argument(cmd)?).is_err());
        std::fs::remove_file(selected)?;
        std::fs::remove_dir(drive)?;
        std::fs::remove_dir(dir)?;
        let row = "0: 0100007F:07AA 00000000:0000 0A 0:0 0:0 0 1000 0 7234";
        assert_eq!(listener(row, 1000, 1962)?, 7234);
        assert!(listener(row, 1001, 1962).is_err());
        assert!(listener(&row.replace("0100007F", "00000000"), 1000, 1962).is_err());
        assert!(listener(&format!("{row}\n{row}"), 1000, 1962).is_err());
        assert_eq!(
            started(&format!("42 (odd ) process) S {}321", "0 ".repeat(18)))?,
            321
        );
        Ok(())
    }

    #[test]
    fn prefix_process_project_log_and_listener_are_joint_requirements() -> Result<()> {
        let root = std::env::temp_dir().join(format!("utm-wine-bind-{}", std::process::id()));
        std::fs::create_dir(&root)?;
        let prefix = root.canonicalize()?;
        let drive = prefix.join("drive_c");
        std::fs::create_dir(&drive)?;
        let target = drive.join("Island.uefnproject");
        let other = drive.join("Foreign.uefnproject");
        let log = drive.join("test.log");
        for path in [&target, &other, &log] {
            std::fs::write(path, b"{}")?
        }
        let env = format!("OTHER=x\0WINEPREFIX={}\0", prefix.display());
        assert_eq!(prefix_argument(env.as_bytes())?, Some(prefix.as_path()));
        assert!(prefix_argument(b"WINEPREFIX=../bad").is_err());
        assert!(prefix_argument(format!("{env}{env}").as_bytes()).is_err());
        let cmd = b"C:\\Editor\\UnrealEditorFortnite-Win64-Shipping.exe\0C:\\Island.uefnproject\0";
        let tcp="0: 0100007F:07AA 00000000:0000 0A 0:0 0:0 0 1000 0 1234\n1: 0100007F:1F40 00000000:0000 0A 0:0 0:0 0 1000 0 5678";
        let paths = [
            log.clone(),
            PathBuf::from("socket:[1234]"),
            PathBuf::from("socket:[5678]"),
        ];
        let state = crate::json!({"project":r"C:\Island.uefnproject","state":"opened"});
        let w = Witnesses {
            uid: 1000,
            owner: 1000,
            same_network: true,
            birth: 41,
            latest_birth: 41,
            cmd,
            tcp,
            descriptors: &paths,
            log: &state,
            observed_prefix: &prefix,
        };
        let verify = |w: Witnesses<'_>| w.verify(&target, &prefix, &log, true);
        assert_eq!(w.verify(&target, &prefix, &log, true)?.epic, Some(5678));
        assert!(w.verify(&other, &prefix, &log, true).is_err());
        assert!(verify(Witnesses {
            same_network: false,
            ..w
        })
        .is_err());
        assert!(verify(Witnesses { owner: 1001, ..w }).is_err());
        assert!(verify(Witnesses {
            observed_prefix: &drive,
            ..w
        })
        .is_err());
        assert!(verify(Witnesses {
            latest_birth: 91,
            ..w
        })
        .is_err());
        assert!(verify(Witnesses {
            descriptors: &paths[1..],
            ..w
        })
        .is_err());
        let missing = Witnesses {
            descriptors: &paths[..2],
            ..w
        };
        assert!(missing.verify(&target, &prefix, &log, false).is_ok());
        assert!(verify(missing).is_err());
        let foreign = crate::json!({"project":r"C:\Foreign.uefnproject","state":"opened"});
        assert!(verify(Witnesses { log: &foreign, ..w }).is_err());
        let stale = crate::json!({"project":r"C:\Island.uefnproject","state":"closed"});
        assert!(verify(Witnesses { log: &stale, ..w }).is_err());
        for path in [target, other, log] {
            std::fs::remove_file(path)?
        }
        std::fs::remove_dir(drive)?;
        std::fs::remove_dir(root)?;
        Ok(())
    }
}
