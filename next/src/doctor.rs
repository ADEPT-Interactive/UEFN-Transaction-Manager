//! Redacted, offline self-diagnosis. Never read a project path, credentials, account or network
//! in response to an agent request. Only allowlisted facts go into the support summary.
use crate::{edit, json, Value};
fn set(k: &str) -> bool {
    std::env::var_os(k).is_some_and(|v| !v.is_empty())
}
fn session(os: &str, env: impl Fn(&str) -> bool) -> Value {
    let (wayland, x11) = (
        os == "linux" && env("WAYLAND_DISPLAY"),
        os == "linux" && env("DISPLAY"),
    );
    let sandbox = if os != "linux" {
        "not-applicable"
    } else if env("FLATPAK_ID") {
        "flatpak"
    } else if env("SNAP") {
        "snap"
    } else {
        "unknown"
    };
    let display = match (os, wayland, x11) {
        ("windows", _, _) => "win32",
        ("linux", true, true) => "wayland+x11",
        ("linux", true, false) => "wayland",
        ("linux", false, true) => "x11",
        _ => "unknown",
    };
    json!({"os":os,"arch":std::env::consts::ARCH,"displayHints":display,"sandboxHint":sandbox,
        "runtime":match os{"windows"=>"WebView2","linux"=>"WebKitGTK 4.1",_=>"unsupported"}})
}
pub fn platform() -> Value {
    session(std::env::consts::OS, set)
}
pub fn report(catalog: Option<&Value>) -> Value {
    let checks=catalog.map(|c|{
        let validation=edit::validate(c);
        json!({"listings":edit::rows(c).len(),"storefronts":1+edit::list(&c["storefrontMembership"]["focused"]).count(),
            "blocking":edit::list(&validation["issues"]).count(),"warnings":edit::list(&validation["warnings"]).count()})
    });
    json!({"format":"utm.doctor.1","version":env!("CARGO_PKG_VERSION"),"host":platform(),"catalog":checks,
        "editorProbed":false,"projectWrites":false,"networkRequests":false,"scope":"Local environment hints and catalog counts only"})
}
pub fn tool() -> Value {
    json!({"name":"utm_diagnostics","description":"Read redacted local platform, runtime requirements and catalog counts. Never probes or launches the editor.","inputSchema":{"type":"object","additionalProperties":false}})
}
/// Do not copy arbitrary system error messages into an export.
pub fn issue(error: &str) -> &'static str {
    let e = error.to_ascii_lowercase();
    let any = |parts: &[&str]| parts.iter().any(|s| e.contains(s));
    if any(&["changed during", "pid changed", "result uncertain"]) {
        "session_changed"
    } else if any(&[
        "must both match",
        "does not match",
        "project identity",
        "wrong project",
        "ambiguous project",
        "foreign mount",
    ]) {
        "project_mismatch"
    } else if any(&[
        "permission",
        "access is denied",
        "sandbox",
        "verify editor and listener ownership",
        "network namespace",
        "same user",
    ]) {
        "access"
    } else if any(&["exactly one", "no editor", "no matching editor"]) {
        "editor_count"
    } else if any(&["finish opening", "not ready", "editor is still starting"]) {
        "initializing"
    } else if any(&[
        "missing log",
        "no such file",
        "cannot find the file",
        "cannot find the path",
        "editor log",
    ]) {
        "log"
    } else if any(&[
        "prefix",
        "wine drive",
        "mapped drive",
        "expected wine",
        "mapping",
    ]) {
        "prefix"
    } else if any(&["timed out", "budget exceeded", "timeout"]) {
        "timeout"
    } else if any(&[
        "listener",
        "socket",
        "connection refused",
        "actively refused",
    ]) {
        "listener"
    } else if any(&[
        "frame",
        "content length",
        "workflow closed",
        "final compileproject",
    ]) {
        "protocol"
    } else {
        "unverified"
    }
}
/// A report from an imported log or framed reply can explain an earlier result but cannot
/// confer current editor access. This schema never carries a project name or message body.
pub fn summary(response: &Value, from_archive: bool) -> Value {
    let (errors, warnings) = (response["errors"].as_u64(), response["warnings"].as_u64());
    let state = match errors {
        Some(0) if warnings == Some(0) => "clean",
        Some(0) if warnings.is_some() => "warnings",
        Some(0) => "no_errors",
        Some(_) => "errors",
        None if response["workflowListener"] == true => "verified",
        None => match response["state"].as_str() {
            Some(s @ ("starting" | "opening" | "opened" | "closed")) => s,
            _ => "unknown",
        },
    };
    json!({"source":if from_archive{"archive"}else{"manual"},"status":state,"errors":errors,
        "warnings":warnings,"notifications":response["notifications"].as_u64()})
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn report_excludes_private_fields() {
        let sensitive = json!({"name":"secret","project":"secret","client":"secret","path":"secret","message":"secret",
            "error":"secret","state":"secret","notifications":"secret","errors":1});
        let text = json!([report(Some(&sensitive)), summary(&sensitive, true)]).to_string();
        assert!(!text.contains("secret"));
        assert_eq!(summary(&json!({"errors":0}), true)["status"], "no_errors");
        assert_eq!(
            summary(&json!({"errors":0,"warnings":0}), false)["status"],
            "clean"
        );
        assert_eq!(
            summary(&json!({"errors":0,"warnings":2}), true)["status"],
            "warnings"
        );
        assert_eq!(
            issue("Active editor log does not match the selected project"),
            "project_mismatch"
        );
        assert_eq!(
            issue("Editor or listener changed during compilation. Result uncertain."),
            "session_changed"
        );
        assert_eq!(
            issue("Cannot prove log and socket. Check sandbox permissions."),
            "access"
        );
    }
    #[test]
    fn display_hints_do_not_claim_runtime() {
        let sys = session("linux", |k| {
            matches!(k, "FLATPAK_ID" | "DISPLAY" | "WAYLAND_DISPLAY")
        });
        assert_eq!(sys["displayHints"], "wayland+x11");
        assert_eq!(sys["sandboxHint"], "flatpak");
        assert_eq!(session("linux", |_| false)["displayHints"], "unknown");
        assert_eq!(session("linux", |v| v == "DISPLAY")["displayHints"], "x11");
        assert_eq!(
            session("linux", |v| v == "WAYLAND_DISPLAY")["displayHints"],
            "wayland"
        );
        assert_eq!(session("windows", |_| true)["displayHints"], "win32");
    }
}
