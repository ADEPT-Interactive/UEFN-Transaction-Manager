//! Linux process and file observations. Every operation re-proves the same
//! descriptor, prefix, user, network namespace, birth time and owned sockets.
use super::{http, mapped, prefix_argument, started, Observation, Witnesses};
use crate::{catalog::Result, host, json, Value};
use std::{
    fs,
    io::Read,
    net::{Ipv4Addr, SocketAddrV4},
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Clone, Debug)]
pub struct Binding {
    project: PathBuf,
    prefix: PathBuf,
    pid: u32,
    log: PathBuf,
    initial: Observation,
}

fn read_limited(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let mut data = vec![];
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut data)?;
    if data.len() as u64 > limit {
        return Err("Process evidence exceeds safety limits.".into());
    }
    Ok(data)
}
fn observe(project: &Path, prefix: &Path, pid: u32, log: &Path, epic: bool) -> Result<Observation> {
    if std::env::var_os("UEM_TEST_NO_GLOBAL_UEFN_PROBE").is_some() {
        return Err("EDITOR_CONNECTION_REQUIRED: isolated process".into());
    }
    let proc = PathBuf::from(format!("/proc/{pid}"));
    let uid = fs::metadata("/proc/self")?.uid();
    let owner = fs::metadata(&proc)
        .map_err(|_| "Editor PID is unavailable. Check it after restart.")?
        .uid();
    let same_network = fs::read_link(proc.join("ns/net"))? == fs::read_link("/proc/self/ns/net")?;
    if owner != uid || !same_network {
        return Err("Editor must belong to the same user and network namespace".into());
    }
    let birth = started(&fs::read_to_string(proc.join("stat"))?)?;
    // Scope this lookup to the explicitly supplied process. Do not echo,
    // persist or use unrelated environment keys in failure diagnostics.
    let observed_prefix = {
        let bytes = read_limited(&proc.join("environ"), 2 * 1024 * 1024)
            .map_err(|_| "Cannot read the editor Wine prefix. Check process permissions.")?;
        if let Some(path) = prefix_argument(&bytes)? {
            path.to_owned()
        } else {
            let home = bytes
                .split(|b| *b == 0)
                .find_map(|s| s.strip_prefix(b"HOME="))
                .ok_or("Cannot establish the editor Wine prefix")?;
            let root = Path::new(std::str::from_utf8(home)?);
            if !root.is_absolute() {
                return Err("Cannot establish the default Wine prefix".into());
            }
            root.join(".wine")
        }
    };
    let cmd = read_limited(&proc.join("cmdline"), 131072)?;
    let table = read_limited(&proc.join("net/tcp"), 8 * 1024 * 1024)?;
    let mut descriptors = vec![];
    for item in fs::read_dir(proc.join("fd"))? {
        if let Ok(path) = fs::read_link(item?.path()) {
            if path == log || path.as_os_str().as_encoded_bytes().starts_with(b"socket:[") {
                descriptors.push(path)
            }
        }
    }
    if !descriptors.iter().any(|p| p == log) {
        return Err("Cannot prove the editor owns the selected log. Check permissions.".into());
    }
    let current = host::lifecycle(log)?;
    let latest_birth = started(&fs::read_to_string(proc.join("stat"))?)?;
    Witnesses {
        uid,
        owner,
        same_network,
        birth,
        latest_birth,
        cmd: &cmd,
        tcp: std::str::from_utf8(&table)?,
        descriptors: &descriptors,
        log: &current,
        observed_prefix: &observed_prefix,
    }
    .verify(project, prefix, log, epic)
}

impl Binding {
    pub fn connect(project: &Path, prefix: &Path, pid: u32, log: &Path) -> Result<Self> {
        if pid == 0
            || !project.is_absolute()
            || !log.is_absolute()
            || !prefix.is_absolute()
            || !project.is_file()
            || !project
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("uefnproject"))
        {
            return Err(
                "Select an absolute Wine prefix, descriptor, current editor PID and log".into(),
            );
        }
        let project = project.canonicalize()?;
        let prefix = prefix.canonicalize()?;
        if !prefix.is_dir() {
            return Err("The Wine prefix must be a directory".into());
        }
        let log = log.canonicalize()?;
        let initial = observe(&project, &prefix, pid, &log, false)?;
        Ok(Self {
            project,
            prefix,
            pid,
            log,
            initial,
        })
    }
    fn witness(&self, project: &Path, epic: bool) -> Result<Observation> {
        if project.canonicalize()? != self.project {
            return Err("EDITOR_PROJECT_MISMATCH".into());
        }
        let current = observe(&self.project, &self.prefix, self.pid, &self.log, epic)?;
        if current.birth != self.initial.birth
            || current.workflow != self.initial.workflow
            || current.guest != self.initial.guest
        {
            return Err("Editor changed during the session. Recheck the Wine connection.".into());
        }
        Ok(current)
    }
    pub fn verify(&self, project: &Path) -> Result<()> {
        self.witness(project, false).map(|_| ())
    }
    pub fn status(&self) -> Value {
        json!({"host":"wine","workflowListener":true,"pid":self.pid,"processStart":self.initial.birth.to_string(),"bridgeAuthenticated":false,"projectWrites":false,"identityVerified":true})
    }
    pub fn compile(&self) -> Result<Value> {
        self.verify(&self.project)?;
        let mut report = crate::native::checked_exchange(
            "127.0.0.1:1962".parse()?,
            Duration::from_secs(40),
            || self.verify(&self.project),
        )?;
        self.verify(&self.project)
            .map_err(|_| "Editor or listener changed during compilation. Result uncertain.")?;
        report["pid"] = json!(self.pid);
        report["processStart"] = json!(self.initial.birth.to_string());
        report["host"] = json!("wine");
        report["workflowListener"] = json!(true);
        report["identityVerified"] = json!(true);
        Ok(report)
    }
    pub(crate) fn textures(&self, project: &Path, mut job: Value) -> Result<()> {
        let initial = self.witness(project, true)?;
        job["project"] = json!(initial.guest);
        let local = job["png"].as_str().map(PathBuf::from);
        if let Some(png) = &local {
            job["png"] = json!(self.guest_path(png)?)
        }
        http::exchange(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 8000), job, || {
            if self.witness(project, true)? != initial {
                return Err("Editor or listener changed during the texture operation".into());
            }
            Ok(())
        })
    }

    /// Only return a path already mapped by the selected prefix. Never create
    /// drives, change Wine or relax a sandbox to transfer an image.
    fn guest_path(&self, host: &Path) -> Result<String> {
        let file = host.canonicalize()?;
        let mut choices = vec![];
        for drive in 'a'..='z' {
            let mapped_drive = self.prefix.join("dosdevices").join(format!("{drive}:"));
            let root = if drive == 'c' && !mapped_drive.try_exists()? {
                self.prefix.join("drive_c")
            } else {
                mapped_drive
            };
            let Ok(root) = root.canonicalize() else {
                continue;
            };
            let Ok(rel) = file.strip_prefix(&root) else {
                continue;
            };
            let Some(rel) = rel.to_str().filter(|p| !p.contains(['\\', ':'])) else {
                continue;
            };
            let guest = format!(
                "{}:\\{}",
                drive.to_ascii_uppercase(),
                rel.replace('/', "\\")
            );
            if mapped(&self.prefix, &guest).is_ok_and(|path| path == file) {
                choices.push((root.components().count(), guest))
            }
        }
        choices.into_iter().max_by_key(|(n,_)|*n).map(|(_,p)|p).ok_or_else(||
            "The preview folder has no existing Wine drive mapping. Export the PNG, import it through the editor, then adopt its project texture.".into())
    }
}

pub fn workflow(
    project: &Path,
    prefix: &Path,
    pid: u32,
    log: &Path,
    compile: bool,
) -> Result<Value> {
    let binding = Binding::connect(project, prefix, pid, log)?;
    if compile {
        binding.compile()
    } else {
        Ok(binding.status())
    }
}
