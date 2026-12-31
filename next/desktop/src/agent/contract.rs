//! 4.6.1 operation manifests and server-owned authorization. The manifest is a
//! data-only copy of shared/agentWorkflow.ts from 6f5d504d. No TS runtime.
use std::{
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};
use utm::{
    catalog::Result,
    edit::{list, text},
    json, Value,
};

pub const LEASE_SECONDS: u64 = 120;
pub const EDITOR_AGE_SECONDS: u64 = 60;
pub const HEARTBEAT_SECONDS: u64 = 30;

fn manifests() -> &'static Value {
    static OPERATIONS: OnceLock<Value> = OnceLock::new();
    OPERATIONS.get_or_init(|| {
        utm::parse_fields(include_str!("manifests.json")).expect("checked operation definitions")
    })
}
pub fn operation(name: &str) -> Result<&'static Value> {
    list(manifests())
        .find(|v| v["operation"] == name)
        .ok_or_else(|| "UNSUPPORTED_OPERATION_SCOPE".into())
}
pub fn allows(name: &str, domain: &str) -> bool {
    operation(name).is_ok_and(|v| list(&v["mutationDomains"]).any(|x| x == domain))
}
pub fn migration(name: &str) -> bool {
    matches!(
        name,
        "catalog-only-migration" | "full-existing-project-migration"
    )
}
pub fn describe() -> Value {
    json!({
        "productVersion":env!("CARGO_PKG_VERSION"),
        "operations":manifests(),
        "catalogModel":{
           "entitlement":"An owned durable or consumable. Supply the intended title at creation. Renaming preserves the allocated Verse key.",
           "alternateOffer":"Another purchase route for the same entitlement. Use the parent and alternate IDs.",
           "bundle":"A set of entitlement or nested bundle references and quantities.",
           "storefront":"An ordered list of offers for display. Owning one does not grant the rest.",
           "updates":"Read the current snapshot. Send only fields the user wants to change."
        },
        "start":[
            "Select a manifest from the live operations. Begin a read-only activity for discovery.",
            "Call get_project_context and get_catalog_snapshot. Compare all five project identity fields before sending requestedProject to preflight_operation.",
            "For editor operations, inspect the actual Epic schemas and project first. Supply externalReadiness from this connection. UTM also needs a recent, matching editor check in this window."
        ],
        "catalogWrites":[
            "End the discovery activity. For writes, begin a mutating activity using the same operation and its preflightToken. Send heartbeats within 30 seconds.",
            "Pass the current expectedRevision, preflightToken and activityId. Refresh after any conflict. A successful write returns the next shared draft revision.",
            "Use apply_catalog_patch with dryRun true for a field diff. Apply with dryRun false. Inspect utm_changes and validate_catalog.",
            "Request one desktop save approval for this revision, then save_catalog within 25 seconds. Confirm dirty is false and savedRevision equals revision. End the activity even if cancelled."
        ],
        "readiness":[
            "Check an exact descriptor, owned source and texture packages. Texture import and first-file texture validation perform separate editor identity checks.",
            "External capabilities are agent-reported. UTM does not grant authority over Epic MCP, device wiring, gameplay code, publishing, sessions or purchases."
        ],
        "migration":[
            "A full migration cannot downgrade. Partial migration requires an explicit owner decision.",
            "Submit the confirmed parity table and existing-project operations for dry run. Review the exact proposal in UTM before committing. Never repurpose ordinary catalog-edit for migration."
        ],
        "integration":[
            "Read describe_integration_contract for callable Verse helpers and editable arrays. Generating and saving managed Verse never compiles it.",
            "Preview opt-in starter offers with utm_templates. Use utm_lab for local previews, audit and synthetic purchase scenarios. Inspect utm_diagnostics without opening the editor."
        ],
        "timeouts":{"heartbeatMs":HEARTBEAT_SECONDS*1000,"leaseMs":LEASE_SECONDS*1000,"editorCheckMs":EDITOR_AGE_SECONDS*1000,"saveApprovalMs":25000}
    })
}

// RFC 3339 UTC is display metadata only. All deadlines use monotonic Instant.
fn utc(ms: u64) -> String {
    let mut day = ms / 86_400_000;
    let t = ms % 86_400_000;
    let leap = |year: u32| {
        year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
    };
    let mut year = 1970u32;
    while year < 9999 {
        let days = 365 + u64::from(leap(year));
        if day < days {
            break;
        }
        day -= days;
        year += 1;
    }
    let mut month = 1;
    for days in [
        31,
        28 + u64::from(leap(year)),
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
        if day < days {
            break;
        }
        day -= days;
        month += 1;
    }
    format!(
        "{year:04}-{month:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        day + 1,
        t / 3_600_000,
        t / 60_000 % 60,
        t / 1000 % 60,
        t % 1000
    )
}
fn complete(p: &Value) -> bool {
    FIELDS.iter().all(|&f| !text(&p[f]).trim().is_empty())
}
const FIELDS: [&str; 5] = [
    "projectFile",
    "projectRoot",
    "contentRoot",
    "assetMount",
    "projectName",
];
fn normalize(field: &str, s: &str) -> String {
    // Linux filesystems are case-sensitive. Require host paths in the exact
    // form returned by get_project_context, including when the editor uses Wine.
    if cfg!(windows) && matches!(field, "projectFile" | "projectRoot" | "contentRoot") {
        s.replace('\\', "/")
            .trim_end_matches('/')
            .to_ascii_lowercase()
    } else {
        s.to_string()
    }
}
fn references(p: &Value) -> Value {
    let mut x = json!({});
    for f in FIELDS {
        x[f] = json!(text(&p[f]));
    }
    x
}
pub struct Facts<'a> {
    pub project: &'a Value,
    pub revision: &'a str,
    pub current: bool,
    pub pending: bool,
    pub valid: bool,
    pub editor: bool,
    pub icons: bool,
}
pub fn evaluate(args: &Value, facts: Facts<'_>) -> Result<Value> {
    let name = text(&args["operation"]);
    let manifest = operation(name)?;
    let mode = args.get("mode").unwrap_or(&manifest["defaultMode"]);
    let mut blockers = Vec::new();
    let mut warnings = Vec::new();
    let mut block = |code: &str, owner: &str, message: &str, capability: &str| {
        let mut b = json!({"code":code,"owner":owner,"message":message});
        if !capability.is_empty() {
            b["capability"] = json!(capability)
        }
        blockers.push(b)
    };
    let external = &args["externalReadiness"];
    let requires = manifest["requiresExternalProject"] == true;
    let writes = manifest["requiresUtmMutation"] == true;
    let mut mutation = writes;
    if mode != &manifest["defaultMode"] {
        block(
            match name {
                "full-existing-project-migration" => "FULL_MIGRATION_CANNOT_DOWNGRADE",
                "catalog-only-migration" => "CATALOG_ONLY_MODE_REQUIRED",
                _ => "CATALOG_ONLY_MODE_UNSUPPORTED",
            },
            "request",
            "Use the requested operation's declared mode.",
            "",
        );
    }
    if name == "catalog-only-migration" {
        if args["approval"]["approved"] != true
            || text(&args["approval"]["confirmation"]).trim().is_empty()
        {
            block(
                "CATALOG_ONLY_APPROVAL_REQUIRED",
                "request",
                "Partial migration requires explicit owner approval.",
                "",
            )
        } else {
            warnings.push("Partial migration leaves assets, wiring, external Verse, compile and live checks open.");
        }
    } else if args.get("approval").is_some() {
        block(
            "UNSUPPORTED_APPROVAL",
            "request",
            "Partial approval is valid only for catalog-only-migration.",
            "",
        )
    }
    // A narrower scope must never be reported as enforced when the runtime
    // cannot enforce its individual resources.
    if args
        .get("requestedScope")
        .is_some_and(|s| !s.as_object().is_some_and(|o| o.is_empty()))
    {
        block(
            "UNSUPPORTED_OPERATION_SCOPE",
            "request",
            "Per-record authorization is unavailable. No lease issued.",
            "",
        )
    }
    let mut differences = Vec::<Value>::new();
    let mut project = json!({"utm":facts.project,"matches":null});
    for (key, p) in [
        ("requested", &args["requestedProject"]),
        ("unreal", &external["project"]),
    ] {
        if p.is_null() && !(requires && key == "unreal") {
            continue;
        }
        if !complete(p) {
            block(
                if key == "unreal" {
                    "UNREAL_PROJECT_IDENTITY_UNVERIFIED"
                } else {
                    "REQUESTED_PROJECT_IDENTITY_INCOMPLETE"
                },
                "project",
                "All five identity fields must be present.",
                "",
            );
            continue;
        }
        project[key] = references(p);
        for field in FIELDS {
            let expected = text(&facts.project[field]);
            let actual = text(&p[field]);
            if normalize(field, expected) != normalize(field, actual) {
                let diff = json!({"field":field,"expected":expected,"actual":actual});
                if !differences.contains(&diff) {
                    differences.push(diff);
                }
            }
        }
    }
    if !differences.is_empty() {
        block(
            "PROJECT_IDENTITY_MISMATCH",
            "project",
            "The selected project differs from the requested or Epic project.",
            "",
        )
    }
    if (!requires || complete(&external["project"]))
        && (project.get("requested").is_some() || project.get("unreal").is_some())
    {
        project["matches"] = json!(differences.is_empty());
    }
    project["differences"] = json!(differences);
    if !facts.current {
        block(
            "PROJECT_OR_SOURCE_CHANGED",
            "utm",
            "Reload the project before a new preflight.",
            "",
        )
    }
    if writes && facts.pending {
        block(
            "HUMAN_EDIT_PENDING",
            "utm",
            "Apply or reset changes in the open editor first.",
            "",
        )
    }
    if writes && !facts.valid {
        block(
            "CATALOG_INVALID",
            "utm",
            "Resolve current catalog errors first.",
            "",
        )
    }
    if requires {
        if external["server"]["available"] != true {
            block(
                "UNREAL_MCP_UNAVAILABLE",
                "unreal",
                "Connect to Epic MCP for this operation.",
                "",
            )
        } else if external["server"]["schemaInspected"] != true {
            block(
                "UNREAL_MCP_SCHEMA_UNINSPECTED",
                "unreal",
                "Inspect live Epic MCP schemas first.",
                "",
            )
        }
        if external["editorReady"] != true {
            block(
                "UNREAL_EDITOR_NOT_READY",
                "unreal",
                "An open matching editor was not confirmed.",
                "",
            )
        }
        if !facts.editor {
            block(
                "EDITOR_CHECK_REQUIRED",
                "utm",
                "Check the editor connection in this UTM project within the last 60 seconds.",
                "",
            )
        }
    }
    let mut checks = Vec::new();
    let mut required = Vec::new();
    let mut satisfied = Vec::new();
    for cap in list(&manifest["utmCapabilities"]).chain(list(&manifest["externalCapabilities"])) {
        let c = text(cap);
        required.push(c);
        let local = c.starts_with("utm.");
        let (available, inspected) = if local {
            (
                match c {
                    "utm.icon.adoption" => facts.icons && facts.editor,
                    "utm.editor.readiness" => facts.editor,
                    "utm.catalog.write" | "utm.generate.verse" | "utm.catalog.save" => {
                        facts.current && facts.valid && !facts.pending
                    }
                    "utm.integration.contract" => facts.valid,
                    "utm.catalog.read" | "utm.project.identity" => facts.current,
                    _ => false,
                },
                true,
            )
        } else {
            let v = &external["capabilities"][c];
            mutation |= matches!(
                c,
                "unreal.device.placement" | "unreal.device.assignment" | "unreal.verse.write"
            );
            (v["available"] == true, v["schemaInspected"] == true)
        };
        checks.push(json!({"capability":c,"owner":if local{"utm"}else{"unreal"},"required":true,"available":available,"schemaInspected":inspected}));
        if !available {
            block(
                if local {
                    "UTM_CAPABILITY_UNAVAILABLE"
                } else {
                    "UNREAL_CAPABILITY_UNAVAILABLE"
                },
                if local { "utm" } else { "unreal" },
                "Required capability is unavailable.",
                c,
            )
        } else if !inspected {
            block(
                "UNREAL_SCHEMA_UNINSPECTED",
                "unreal",
                "Live capability schema was not inspected.",
                c,
            )
        } else {
            satisfied.push(c);
        }
    }
    let now = u64::try_from(SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis())?;
    let ready = blockers.is_empty();
    let mut report = json!({
        "operation":name,"mode":mode,"mutationRequired":mutation,"requiresUtmMutation":writes,"ready":ready,
        "safeToMutate":ready&&mutation,"generatedAt":utc(now),"expiresAt":utc(now+LEASE_SECONDS*1000),
        "revision":facts.revision,"project":project,"requiredCapabilities":required,"satisfiedCapabilities":satisfied,
        "capabilities":checks,"blockers":blockers,"warnings":warnings,
        "externalEvidence":if requires{"agent-reported"}else{"not-required"}
    });
    if args.get("requestedScope").is_some() {
        report["requestedScope"] = json!({});
    }
    if !ready {
        report["error"] = report["blockers"][0].clone();
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn identity() -> Value {
        json!({"projectFile":"/sandbox/Island/Island.uefnproject","projectRoot":"/sandbox/Island","contentRoot":"/sandbox/Island/Content","projectName":"Island","assetMount":"/Island"})
    }
    fn positive(m: &Value) -> Value {
        let mut request = json!({"operation":m["operation"],"mode":m["defaultMode"],"requestedProject":identity()});
        if m["requiresExternalProject"] == true {
            let mut evidence = json!({"server":{"available":true,"schemaInspected":true},"editorReady":true,"project":identity(),"capabilities":{}});
            for key in list(&m["externalCapabilities"]) {
                evidence["capabilities"][text(key)] =
                    json!({"available":true,"schemaInspected":true});
            }
            request["externalReadiness"] = evidence;
        }
        if m["operation"] == "catalog-only-migration" {
            request["approval"] =
                json!({"approved":true,"confirmation":"Fixture, partial scope only"});
        }
        request
    }
    fn report(request: &Value, editor: bool) -> Result<Value> {
        evaluate(
            request,
            Facts {
                project: &identity(),
                revision: "test",
                current: true,
                pending: false,
                valid: true,
                editor,
                icons: true,
            },
        )
    }
    #[test]
    fn evidence_is_distinct_per_operation_and_project() -> Result<()> {
        assert_eq!(list(manifests()).count(), 9);
        for m in list(manifests()) {
            let request = positive(m);
            let r = report(&request, true)?;
            assert_eq!(r["ready"], true, "{r}");
            assert_eq!(r["requiredCapabilities"], r["satisfiedCapabilities"]);
            assert_eq!(r["project"]["matches"], true);
            assert_eq!(r["requiresUtmMutation"], m["requiresUtmMutation"]);
            for field in FIELDS {
                let mut bad = request.clone();
                bad["requestedProject"][field] = json!("Wrong project");
                let r = report(&bad, true)?;
                assert_eq!(r["ready"], false);
                assert_eq!(r["project"]["matches"], false);
                assert_eq!(r["safeToMutate"], false);
            }
            if m["requiresExternalProject"] == true {
                assert_eq!(report(&request, false)?["ready"], false);
                for key in list(&m["externalCapabilities"]) {
                    for field in ["available", "schemaInspected"] {
                        let mut bad = request.clone();
                        bad["externalReadiness"]["capabilities"][text(key)][field] = json!(false);
                        assert_eq!(report(&bad, true)?["ready"], false);
                    }
                }
                for field in FIELDS {
                    let mut bad = request.clone();
                    bad["externalReadiness"]["project"][field] = json!("wrong");
                    assert_eq!(report(&bad, true)?["ready"], false);
                }
                let mut bad = request.clone();
                bad["externalReadiness"]["server"]["schemaInspected"] = json!(false);
                assert_eq!(report(&bad, true)?["ready"], false);
            }
        }
        Ok(())
    }
    #[test]
    fn activity_domains_and_migration_modes() -> Result<()> {
        assert!(!allows("catalog-edit", "icon"));
        assert!(!allows("native-icon-adoption", "catalog"));
        assert!(!allows("catalog-only-migration", "icon"));
        assert!(allows("full-existing-project-migration", "icon"));
        assert!(!allows("live-session-inspection", "save"));
        let mut a = positive(operation("full-existing-project-migration")?);
        a["mode"] = json!("catalog-only");
        assert_eq!(
            report(&a, true)?["error"]["code"],
            "FULL_MIGRATION_CANNOT_DOWNGRADE"
        );
        let mut b = positive(operation("catalog-only-migration")?);
        b["approval"]["confirmation"] = json!("  ");
        assert_eq!(
            report(&b, true)?["error"]["code"],
            "CATALOG_ONLY_APPROVAL_REQUIRED"
        );
        let mut c = positive(operation("catalog-edit")?);
        c["requestedScope"] = json!({"singleId":"not-enforced"});
        assert_eq!(
            report(&c, true)?["error"]["code"],
            "UNSUPPORTED_OPERATION_SCOPE"
        );
        Ok(())
    }
    #[test]
    fn time_metadata_handles_rollovers() {
        assert_eq!(utc(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(utc(951782400008), "2000-02-29T00:00:00.008Z");
        assert_eq!(utc(4107542400000), "2100-03-01T00:00:00.000Z");
    }
}
