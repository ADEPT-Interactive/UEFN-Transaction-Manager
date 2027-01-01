//! Single-request Workflow transport. Endpoint ownership must come from the
//! host's process probe, never from CLI or MCP arguments.
use crate::{
    bridge::{Editor, Session, State, Transport},
    catalog::Result,
    workflow,
};
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    time::{Duration, Instant},
};

pub trait WorkflowHost: Transport {
    fn owned_listener(&mut self, editor: &Editor) -> Result<SocketAddr>;
}
pub fn compile(session: &mut Session, host: &mut impl WorkflowHost) -> Result<Value> {
    if session.poll(host, Instant::now()) != State::Connected {
        return Err("editor not ready".into());
    }
    let editor = session.current().ok_or("lost editor")?.clone();
    let endpoint = host.owned_listener(&editor)?;
    if session.poll(host, Instant::now()) != State::Connected || session.current() != Some(&editor)
    {
        return Err("editor changed during discovery".into());
    }
    exchange(endpoint, Duration::from_secs(30))
}
fn exchange(endpoint: SocketAddr, budget: Duration) -> Result<Value> {
    checked_exchange(endpoint, budget, || Ok(()))
}
pub(crate) fn checked_exchange(
    endpoint: SocketAddr,
    budget: Duration,
    confirm: impl FnOnce() -> Result<()>,
) -> Result<Value> {
    if !endpoint.ip().is_loopback() || endpoint.port() == 0 {
        return Err("expected a loopback Workflow endpoint".into());
    }
    let end = Instant::now() + budget;
    let remaining = || {
        end.checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())
            .ok_or("Workflow deadline expired")
    };
    let mut socket =
        TcpStream::connect_timeout(&endpoint, remaining()?.min(Duration::from_secs(3)))?;
    confirm()?;
    let body = json!({"seq":1,"type":1,"command":"compileProject","params":{}}).to_string();
    socket.set_write_timeout(Some(remaining()?))?;
    socket.write_all(format!("Content-Length: {}\r\n\r\n{body}", body.len()).as_bytes())?;
    let mut buf = Vec::new();
    let mut start = 0;
    let mut chunk = [0; 16384];
    let mut frame_end = None;
    loop {
        socket.set_read_timeout(Some(remaining()?))?;
        let n = socket.read(&mut chunk)?;
        if n == 0 {
            return Err("Workflow closed before final response".into());
        }
        if buf.len() + n > 16 * 1024 * 1024 {
            return Err("Workflow response budget exceeded".into());
        }
        buf.extend_from_slice(&chunk[..n]);
        loop {
            if frame_end.is_none() {
                let data = &buf[start..];
                let Some(i) = data.windows(4).take(8192).position(|x| x == b"\r\n\r\n") else {
                    if data.len() >= 8195 {
                        return Err("oversize Workflow header".into());
                    }
                    break;
                };
                let len = workflow::length(&data[..i])?;
                frame_end = Some((start + i + 4, start + i + 4 + len));
            }
            let (begin, finish) = frame_end.unwrap();
            if finish > buf.len() {
                break;
            }
            let msg: Value = serde_json::from_slice(&buf[begin..finish])?;
            if msg["type"] == 2 && msg["command"] == "compileProject" {
                return workflow::report(&buf[..finish]);
            }
            start = finish;
            frame_end = None;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader},
        net::TcpListener,
        thread,
    };
    fn run(payload: Vec<u8>, stall: bool) -> Result<Value> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut input = BufReader::new(&stream);
            let mut line = String::new();
            input.read_line(&mut line).unwrap();
            let size: usize = line
                .trim()
                .strip_prefix("Content-Length: ")
                .unwrap()
                .parse()
                .unwrap();
            line.clear();
            input.read_line(&mut line).unwrap();
            assert_eq!(line, "\r\n");
            let mut body = vec![0; size];
            input.read_exact(&mut body).unwrap();
            assert_eq!(
                serde_json::from_slice::<Value>(&body).unwrap(),
                json!({"seq":1,"command":"compileProject","params":{},"type":1})
            );
            if stall {
                thread::sleep(Duration::from_millis(350));
                return;
            }
            for part in payload.chunks(3) {
                if stream.write_all(part).is_err() {
                    break;
                }
            }
        });
        let result = exchange(
            addr,
            if stall {
                Duration::from_millis(150)
            } else {
                Duration::from_secs(3)
            },
        );
        server.join().unwrap();
        result
    }
    fn frame(v: Value) -> String {
        let s = v.to_string();
        format!("Content-Length: {}\r\n\r\n{s}", s.len())
    }
    #[test]
    fn fragmented() {
        for n in [0, 3] {
            let data = frame(json!({"message":"初期化"}))
                + &frame(
                    json!({"type":2,"command":"compileProject","result":{"numErrors":n,"numWarnings":1}}),
                );
            let report = run(data.into_bytes(), false).unwrap();
            assert_eq!(report["clean"], n == 0);
            assert_eq!(report["notifications"], 1);
        }
    }
    #[test]
    fn failures() {
        for input in [
            "Content-Length: 9\r\n\r\n{}",
            "Content-Length: 2\r\ncontent-length: 2\r\n\r\n{}",
            "Content-Length: 99999999\r\n\r\n",
            "Content-Length: 1\r\n\r\n!",
        ] {
            assert!(run(input.as_bytes().to_vec(), false).is_err());
        }
        assert!(run(vec![], true).is_err());
        assert!(
            exchange("192.0.2.1:1962".parse().unwrap(), Duration::from_secs(1))
                .unwrap_err()
                .to_string()
                .contains("loopback")
        );
    }
}

#[cfg(any(windows, test))]
fn workflow_identity(
    observation: &Value,
    selected: &std::path::Path,
    log: &Value,
) -> Result<(u64, u64)> {
    let processes = observation
        .as_array()
        .ok_or("Cannot inspect UEFN processes")?;
    let [p] = processes.as_slice() else {
        return Err("Open exactly one UEFN project before checking Workflow".into());
    };
    let pid = p["pid"]
        .as_u64()
        .filter(|n| *n > 0)
        .ok_or("Missing editor PID")?;
    let started = p["started"]
        .as_u64()
        .filter(|n| *n > 0)
        .ok_or("Missing process creation time")?;
    if log["state"] != "opened" {
        return Err("Wait for UEFN to finish opening the selected project".into());
    }
    let selected = selected.canonicalize()?;
    for reported in [&p["project"], &log["project"]] {
        let path = std::path::Path::new(
            reported
                .as_str()
                .ok_or("Project identity unavailable. Open UEFN with the project descriptor.")?,
        );
        if !path.is_absolute() || path.canonicalize()? != selected {
            return Err(
                "The editor process and current log must both match the selected project".into(),
            );
        }
    }
    if p["listener"] != true {
        return Err("Workflow is unavailable on editor-owned 127.0.0.1:1962".into());
    }
    Ok((pid, started))
}

#[cfg(windows)]
fn windows_observation(project: &std::path::Path) -> Result<(u64, u64)> {
    use std::{os::windows::process::CommandExt, path::PathBuf, process::Command};
    if std::env::var_os("UEM_TEST_NO_GLOBAL_UEFN_PROBE").is_some() {
        return Err("EDITOR_CONNECTION_REQUIRED: local editor checks are disabled for this isolated process.".into());
    }
    let system = PathBuf::from(std::env::var_os("SystemRoot").ok_or("Missing Windows directory")?);
    let shell = system.join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let result=Command::new(shell).creation_flags(0x08000000).args(["-NoProfile","-NonInteractive","-Command",r#"
$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
$rows=@(foreach($editor in Get-CimInstance Win32_Process -OperationTimeoutSec 4 -Filter "Name='UnrealEditorFortnite-Win64-Shipping.exe'"){
$paths=[regex]::Matches($editor.CommandLine,'(?i)(?:^|\s)(?:"([^"]+\.uefnproject)"|([^\s"]+\.uefnproject))(?=\s|$)')
$project=$null
if($paths.Count -eq 1){$project=$paths[0].Groups[1].Value+$paths[0].Groups[2].Value}
$listener=@(Get-NetTCPConnection -State Listen -LocalPort 1962 -LocalAddress 127.0.0.1 -OwningProcess $editor.ProcessId -ErrorAction SilentlyContinue)
[pscustomobject]@{pid=$editor.ProcessId;started=$editor.CreationDate.ToFileTimeUtc();project=$project;listener=($listener.Count -eq 1)}
})
ConvertTo-Json -InputObject $rows -Compress
"#]).output()?;
    if !result.status.success() {
        return Err("Windows could not verify editor and listener ownership".into());
    }
    let observations: Value = serde_json::from_slice(&result.stdout)?;
    let log =
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("Missing local application data")?)
            .join(r"UnrealEditorFortnite\Saved\Logs\UnrealEditorFortnite.log");
    if observations.as_array().is_some_and(Vec::is_empty) {
        return Err("UEFN is not running. Open the selected project in UEFN.".into());
    }
    if !observations.as_array().is_some_and(|v| v.len() == 1) {
        return Err("Open exactly one UEFN project before checking Workflow".into());
    }
    let state = crate::host::lifecycle(&log).map_err(|_| {
        "Cannot read the current editor log. Check permissions and the selected account."
    })?;
    workflow_identity(&observations, project, &state)
}

#[cfg(windows)]
pub fn windows_workflow(project: &std::path::Path, build: bool) -> Result<Value> {
    windows_workflow_for(project, build, None)
}

#[cfg(any(test, windows))]
fn require_pid(pid: u64, expected: Option<u32>) -> Result<()> {
    if expected.is_some_and(|id| u64::from(id) != pid) {
        return Err(
            "The selected UEFN process differs from --process-id. Check the open project.".into(),
        );
    }
    Ok(())
}

#[cfg(windows)]
pub fn windows_workflow_for(
    project: &std::path::Path,
    build: bool,
    expected_pid: Option<u32>,
) -> Result<Value> {
    if !project
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("uefnproject"))
        || !project.is_file()
    {
        return Err("Open the .uefnproject descriptor first".into());
    }
    let identity = windows_observation(project)?;
    require_pid(identity.0, expected_pid)?;
    if !build {
        return Ok(
            json!({"workflowListener":true,"pid":identity.0,"processStart":identity.1.to_string(),"identityVerified":true,"bridgeAuthenticated":false,"projectWrites":false}),
        );
    }
    let mut report = checked_exchange("127.0.0.1:1962".parse()?, Duration::from_secs(40), || {
        if windows_observation(project)? != identity {
            return Err("Editor changed during connection".into());
        }
        Ok(())
    })?;
    if windows_observation(project).ok() != Some(identity) {
        return Err("Editor changed during compilation. Result uncertain. Check the build log before retrying.".into());
    }
    report["pid"] = json!(identity.0);
    report["processStart"] = json!(identity.1.to_string());
    report["identityVerified"] = json!(true);
    report["workflowListener"] = json!(true);
    Ok(report)
}
#[cfg(test)]
#[test]
fn require_listener_and_two_project_witnesses() {
    let path = std::env::current_exe().unwrap();
    let log = json!({"state":"opened","project":path});
    let p = json!({"project":path,"pid":2,"started":88,"listener":true});
    assert!(require_pid(2, None).is_ok() && require_pid(2, Some(2)).is_ok());
    assert!(require_pid(2, Some(7)).is_err());
    assert_eq!(
        workflow_identity(&json!([p]), &path, &log).unwrap(),
        (2, 88)
    );
    assert!(workflow_identity(&json!([p, p]), &path, &log).is_err());
    assert!(workflow_identity(&json!([p]), &path, &json!({"state":"closed"})).is_err());
    for key in ["pid", "listener", "started", "project"] {
        let mut bad = p.clone();
        bad[key] = Value::Null;
        assert!(workflow_identity(&json!([bad]), &path, &log).is_err());
    }
}

#[cfg(windows)]
pub(crate) fn textures(project: &std::path::Path, mut job: Value) -> Result<()> {
    use std::{
        os::windows::process::CommandExt,
        path::PathBuf,
        process::{Command, Stdio},
    };
    let (pid, birth) = windows_observation(project)?;
    job["pid"] = json!(pid);
    job["project"] = json!(project.canonicalize()?);
    let script = format!(
        "import json\njob=json.loads({})\n{}",
        json!(job.to_string()),
        include_str!("texture.py")
    );
    let shell = PathBuf::from(std::env::var_os("SystemRoot").ok_or("Missing Windows directory")?)
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let mut p = Command::new(shell)
        .creation_flags(0x08000000)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("texture.ps1"),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    p.stdin.take().unwrap().write_all(
        json!({"script":script,"pid":pid,"birth":birth.to_string()})
            .to_string()
            .as_bytes(),
    )?;
    let r = p.wait_with_output()?;
    if !r.status.success() {
        return Err("EDITOR_CONNECTION_REQUIRED: verify the editor-owned Epic MCP listener and project. Check Content before retrying.".into());
    }
    if windows_observation(project).ok() != Some((pid, birth)) {
        return Err("Editor changed during the request. Check Content before retrying.".into());
    }
    texture_result(&job, std::str::from_utf8(&r.stdout)?)
}
pub(crate) fn texture_result(job: &Value, code: &str) -> Result<()> {
    let code = code.trim();
    match code {
        "VERIFIED" if job.get("source").is_none() && job.get("png").is_none() => Ok(()),
        "IMPORTED" if job.get("source").is_some() || job.get("png").is_some() => Ok(()),
        _ if !code.is_empty()
            && code.len() < 64
            && code
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_') =>
        {
            Err(code.to_owned().into())
        }
        _ => Err("UNCONFIRMED_EDITOR_RESULT".into()),
    }
}
