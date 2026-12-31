//! The tagged verse-compile command with explicit project binding. No endpoint
//! discovery by trial connections. Never send a compile as a health check.
use std::{
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use utm::{
    catalog::Result,
    edit::{list, text},
    json, Value,
};

#[derive(Default)]
struct Options {
    compile: bool,
    project: PathBuf,
    pid: Option<u32>,
    prefix: Option<PathBuf>,
    log: Option<PathBuf>,
    json: bool,
}
fn parse(args: &[String]) -> Result<Options> {
    let mut input = args.iter().map(String::as_str).peekable();
    let mut o = Options::default();
    if input.peek().is_some_and(|k| !k.starts_with("--")) {
        match input.next() {
            Some("compile") => o.compile = true,
            Some("discover" | "status") => (),
            _ => return Err("Use verse-compile discover, status or compile.".into()),
        }
    }
    while let Some(k) = input.next() {
        if k == "--json" && !o.json {
            o.json = true;
            continue;
        }
        let v = input
            .next()
            .filter(|s| !s.trim().is_empty() && !s.starts_with("--"))
            .ok_or("Expected an argument value.")?;
        match k {
            "--project" if o.project.as_os_str().is_empty() => o.project = v.into(),
            "--process-id" if o.pid.is_none() => {
                o.pid = Some(
                    v.parse::<u32>()
                        .ok()
                        .filter(|n| *n != 0)
                        .ok_or("Expected a positive UEFN process ID.")?,
                );
            }
            "--wine-prefix" if o.prefix.is_none() => o.prefix = Some(v.into()),
            "--log" if o.log.is_none() => o.log = Some(v.into()),
            _ => return Err("Unknown or repeated verse-compile argument.".into()),
        }
    }
    if !o
        .project
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("uefnproject"))
    {
        return Err("Use --project with the intended .uefnproject descriptor. UTM 5 never guesses the target.".into());
    }
    if !o.project.symlink_metadata()?.is_file() {
        return Err("Select a regular project descriptor.".into());
    }
    o.project = o.project.canonicalize()?;
    Ok(o)
}
fn invoke(o: &Options) -> Result<Value> {
    if [
        "UEM_VERSE_COMPILER_ENDPOINT",
        "UEM_VERSE_WORKFLOW_HOST",
        "UEM_VERSE_WORKFLOW_PORT",
    ]
    .iter()
    .any(|name| std::env::var_os(name).is_some())
    {
        return Err("Remove legacy endpoint overrides. UTM 5 uses the selected editor's verified Workflow listener.".into());
    }
    if std::env::var_os("UEM_TEST_NO_GLOBAL_UEFN_PROBE").is_some() {
        return Err("The isolated profile has disabled live editor checks.".into());
    }
    #[cfg(windows)]
    {
        if o.log.is_some() || o.prefix.is_some() {
            return Err("Use --wine-prefix and --log only on Linux.".into());
        }
        utm::native::windows_workflow_for(&o.project, o.compile, o.pid)
    }
    #[cfg(target_os = "linux")]
    {
        let (Some(prefix), Some(pid), Some(log)) = (&o.prefix, o.pid, &o.log) else {
            return Err(
                "Wine needs --wine-prefix, --process-id and --log for the selected project.".into(),
            );
        };
        utm::wine::workflow(&o.project, prefix, pid, log, o.compile)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = o;
        Err("No supported editor adapter on this platform.".into())
    }
}
fn failure(compile: bool, error: &str) -> Value {
    let status = if error.starts_with("UEFN is not running") {
        "uefn-not-running"
    } else if error.contains("exactly one UEFN") {
        "multiple-sessions-ambiguous"
    } else if [
        "must both match",
        "differs from --process-id",
        "PROJECT_MISMATCH",
        "project mismatch",
    ]
    .iter()
    .any(|k| error.contains(k))
    {
        "project-mismatch"
    } else if error.contains("finish opening") || error.contains("Project identity unavailable") {
        "project-not-loaded"
    } else if compile && !error.contains("Workflow is unavailable") {
        "compile-request-failed"
    } else {
        "compiler-not-initialized"
    };
    if compile {
        json!({"success":false,"connected":false,"status":status,"error":error})
    } else {
        json!({"status":status,"sessions":[],"processes":[],"error":error})
    }
}
// Discovery receipts use the same UTC date format as the existing CLI.
// Only current positive Unix-system time is formatted, never a parsed timestamp.
fn iso_utc(since_epoch: Duration) -> Result<String> {
    let s = since_epoch.as_secs();
    let mut days = s / 86400;
    let leap = |y| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let mut y = 1970;
    while y < 10000 {
        let n = if leap(y) { 366 } else { 365 };
        if days < n {
            break;
        }
        days -= n;
        y += 1;
    }
    if y == 10000 {
        return Err("System clock is outside compiler receipt range.".into());
    }
    let mut m = 1;
    for n in [
        31,
        if leap(y) { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ] {
        if days < n {
            break;
        }
        days -= n;
        m += 1;
    }
    Ok(format!(
        "{y:04}-{m:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        days + 1,
        s / 3600 % 24,
        s / 60 % 60,
        s % 60,
        since_epoch.subsec_millis()
    ))
}
fn convert(o: &Options, report: &Value, now: Duration) -> Result<Value> {
    let pid = report["pid"]
        .as_u64()
        .filter(|p| *p > 0)
        .ok_or("Missing verified process ID.")?;
    if report["identityVerified"] != true
        || report["workflowListener"] != true
        || o.pid.is_some_and(|n| u64::from(n) != pid)
    {
        return Err("The Workflow report did not match the selected process.".into());
    }
    let file = o
        .project
        .to_str()
        .ok_or("The project name is not valid Unicode.")?;
    let session = json!({"processId":pid,"projectFile":file,"source":"process-listener","host":"127.0.0.1","port":1962,
        "transport":"tcp-content-length-json","discoveredAt":iso_utc(now)?});
    if !o.compile {
        // Legacy status describes candidate discovery, never a successful build.
        return Ok(
            json!({"status":"compiler-not-initialized","sessions":[session],
            "processes":[{"processId":pid,"projectFile":file}],"activeProjectFile":file}),
        );
    }
    let errors = report["errors"]
        .as_u64()
        .ok_or("The compiler did not return an error count.")?;
    if report["clean"] != (errors == 0) {
        return Err("Inconsistent compiler counts.".into());
    }
    let mut result = json!({"status":"compiled","connected":true,"success":errors==0,"numErrors":errors,"session":session});
    if let Some(w) = report["warnings"].as_u64() {
        result["numWarnings"] = json!(w);
    }
    let diagnostics = list(&report["diagnostics"])
        .map(|d| {
            let mut item = d.clone();
            if let Some(level) = d["severity"].as_str() {
                item["severity"] = json!(level.to_ascii_lowercase());
            }
            item
        })
        .collect::<Vec<_>>();
    result["diagnostics"] = json!(diagnostics);
    if errors > 0 {
        result["error"] = json!(format!("Verse compilation reported {errors} error(s)."));
    }
    Ok(result)
}
fn output(o: &Options, value: &Value) -> String {
    if o.json {
        return value.to_string();
    }
    // Terminal output stays one line per diagnostic even for editor messages
    // containing control characters. JSON always retains the original message.
    let plain = |s: &str| {
        s.chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect::<String>()
    };
    let status = text(&value["status"]);
    if !o.compile {
        let mut rows = vec![status.to_owned()];
        if let Some(name) = value["activeProjectFile"].as_str() {
            rows.push(format!("project={}", plain(name)))
        }
        for s in list(&value["sessions"]) {
            rows.push(format!(
                "candidate={}:{} pid={} source={}",
                text(&s["host"]),
                s["port"],
                s["processId"],
                text(&s["source"])
            ));
        }
        if let Some(e) = value["error"].as_str() {
            rows.push(plain(e))
        }
        return rows.join("\n");
    }
    let reason = if value["success"] == true {
        "success"
    } else {
        value["error"].as_str().unwrap_or("failed")
    };
    let mut rows = vec![format!("{status}: {}", plain(reason))];
    if let Some(count) = value["numErrors"].as_u64() {
        rows.push(format!(
            "errors={count} warnings={}",
            value["numWarnings"].as_u64().unwrap_or(0)
        ));
    }
    for d in list(&value["diagnostics"]) {
        let mut location = plain(text(&d["file"]));
        for k in ["line", "column"] {
            if let Some(n) = d[k].as_u64() {
                location += &format!(":{n}");
            } else {
                break;
            }
        }
        rows.push(format!(
            "{}: {location} {}",
            plain(d["severity"].as_str().unwrap_or("message")),
            plain(text(&d["message"]))
        ));
    }
    rows.join("\n")
}

pub fn run(args: &[String]) -> Result<()> {
    let options = parse(args)?;
    let result = invoke(&options)
        .and_then(|v| convert(&options, &v, SystemTime::now().duration_since(UNIX_EPOCH)?))
        .unwrap_or_else(|e| failure(options.compile, &e.to_string()));
    let ok = if options.compile {
        result["success"] == true
    } else {
        list(&result["sessions"]).next().is_some()
    };
    println!("{}", output(&options, &result));
    if !ok {
        std::process::exit(1)
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn opts() -> Options {
        Options {
            project: "Mock/Island.uefnproject".into(),
            pid: Some(5),
            ..Default::default()
        }
    }
    #[test]
    fn discovery_never_asserts_a_clean_compile() {
        let mut observed = json!({"workflowListener":true,"identityVerified":true,"pid":5});
        let o = opts();
        let result = convert(&o, &observed, Duration::from_millis(1709164800123)).unwrap();
        assert_eq!(
            result["sessions"][0]["discoveredAt"],
            "2024-02-29T00:00:00.123Z"
        );
        assert_eq!(result["status"], "compiler-not-initialized");
        assert!(!result["success"].is_boolean());
        assert!(
            output(&o, &result).contains("candidate=127.0.0.1:1962 pid=5 source=process-listener")
        );
        for k in ["pid", "workflowListener", "identityVerified"] {
            let old = observed[k].take();
            assert!(convert(&o, &observed, Duration::ZERO).is_err());
            observed[k] = old;
        }
        observed["pid"] = json!(6);
        assert!(convert(&o, &observed, Duration::ZERO).is_err());
        assert_eq!(
            iso_utc(Duration::from_secs(4107542400)).unwrap(),
            "2100-03-01T00:00:00.000Z"
        );
    }
    #[test]
    fn workflow_replay_maps_counts_location_and_refusals() {
        let o = Options {
            compile: true,
            ..opts()
        };
        for count in [0_u64, 1] {
            let frame=json!({"type":2,"command":"compileProject","result":{"numErrors":count,"numWarnings":1,
                "diagnostics":[{"file":"test.verse","line":4,"column":9,"severity":"Warning","message":"one\nline"}]}}).to_string();
            let encoded = format!("Content-Length: {}\r\n\r\n{frame}", frame.len());
            let mut report = utm::workflow::report(encoded.as_bytes()).unwrap();
            report["identityVerified"] = json!(true);
            report["workflowListener"] = json!(true);
            report["pid"] = json!(5);
            let result = convert(&o, &report, Duration::ZERO).unwrap();
            assert_eq!(result["success"], count == 0);
            assert_eq!(result["connected"], true);
            assert_eq!(result["numErrors"], count);
            assert_eq!(result["numWarnings"], 1);
            assert_eq!(result["status"], "compiled");
            assert!(output(&o, &result).contains("warning: test.verse:4:9 one line"));
            assert_eq!(result["diagnostics"][0]["message"], "one\nline");
            report["clean"] = json!(count > 0);
            assert!(convert(&o, &report, Duration::ZERO).is_err());
        }
        for (msg, status) in [
            ("UEFN is not running.", "uefn-not-running"),
            (
                "Open exactly one UEFN project",
                "multiple-sessions-ambiguous",
            ),
            ("EDITOR_PROJECT_MISMATCH", "project-mismatch"),
            ("Wait to finish opening", "project-not-loaded"),
            ("Timeout", "compile-request-failed"),
        ] {
            assert_eq!(failure(true, msg)["status"], status);
            assert_eq!(failure(true, msg)["success"], false);
            assert_eq!(failure(false, msg)["sessions"], json!([]));
        }
    }
}
