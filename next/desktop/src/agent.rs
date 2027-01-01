//! Project-scoped Streamable HTTP. One model owner serializes the GUI and agent draft.
mod contract;
mod proposal;
use crate::model::Draft;
use std::{
    collections::HashMap,
    io::Read,
    path::Path,
    sync::mpsc::{self, Receiver, SyncSender},
    time::{Duration, Instant},
};
use tiny_http::{Header, Method, Response, Server};
use utm::{catalog::Result, edit, host, json, Value};
fn secret() -> Result<String> {
    let mut bytes = [0u8; 24];
    getrandom::getrandom(&mut bytes).map_err(|_| "OS randomness unavailable")?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}
struct Lease {
    token: String,
    revision: u64,
    until: Instant,
    operation: String,
}
struct Client {
    seen: Instant,
    inspected: bool,
    lease: Option<Lease>,
    activity: Option<(Value, Instant)>,
}
pub struct Job {
    session: String,
    request: Value,
    deadline: Instant,
    reply: SyncSender<(u16, Value, String)>,
}
pub struct Agent {
    listener: Option<std::sync::Arc<Server>>,
    rx: Receiver<Job>,
    clients: HashMap<String, Client>,
    project: Value,
    epoch: String,
    pub endpoint: String,
    pub active: bool,
    target: String,
    editor_check: Option<Instant>,
    proposal: Option<proposal::Proposal>,
    approval: Option<(String, u64, Instant, std::path::PathBuf)>,
}
impl Drop for Agent {
    fn drop(&mut self) {
        // Closing a project must revoke the endpoint even when no client is polling.
        if let Some(server) = self.listener.take() {
            server.unblock();
        }
    }
}
// A routing guard for fixed-port client configurations. This is public, never a credential.
// The full identity and the opaque lease are checked again at the mutation boundary.
fn scoped_route(project: &Value, target: &str) -> String {
    use sha2::{Digest, Sha256};
    let input = if target == utm::verse::DEFAULT_FILE {
        project.to_string()
    } else {
        json!([project, target]).to_string()
    };
    let fingerprint = format!("{:x}", Sha256::digest(input.as_bytes()));
    format!("/mcp/project/{}", &fingerprint[..24])
}
fn transport(
    server: std::sync::Arc<Server>,
    tx: SyncSender<Job>,
    port: u16,
    path: String,
    wake: impl Fn(),
) {
    for mut req in server.incoming_requests() {
        let headers = |name: &'static str| {
            req.headers()
                .iter()
                .filter(|h| h.field.equiv(name))
                .map(|h| h.value.as_str().to_owned())
                .collect::<Vec<_>>()
        };
        let hosts = headers("Host");
        let origins = headers("Origin");
        let sessions = headers("Mcp-Session-Id");
        let allowed = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
        let reject = if hosts.len() != 1
            || !allowed.contains(&hosts[0])
            || origins.len() > 1
            || origins
                .iter()
                .any(|o| !allowed.iter().any(|h| o == &format!("http://{h}")))
        {
            403
        } else if req.url() != "/mcp" && req.url() != path {
            404
        } else if sessions.len() > 1 {
            400
        } else if req.method() == &Method::Delete {
            0
        } else if req.method() != &Method::Post {
            405
        } else if !matches!(headers("Content-Type").as_slice(),[t] if t.split(';').next().is_some_and(|v|v.trim().eq_ignore_ascii_case("application/json")))
        {
            415
        } else if req.body_length().is_none_or(|n| n > utm::rpc::MAX_REQUEST) {
            413
        } else {
            0
        };
        if reject != 0 {
            let _ = req.respond(Response::empty(reject));
            continue;
        }
        let session = sessions.into_iter().next().unwrap_or_default();
        let mut raw = Vec::new();
        let request = if req.method() == &Method::Delete {
            json!({"method":"internal.close"})
        } else {
            if req.as_reader().take(utm::rpc::MAX_REQUEST as u64 + 1).read_to_end(&mut raw).is_err()
                || raw.len() > utm::rpc::MAX_REQUEST
            {
                let _ = req.respond(Response::empty(400));
                continue;
            }
            match utm::parse_fields(std::str::from_utf8(&raw).unwrap_or("")) {
                Ok(v) if utm::rpc::request(&v) => v,
                _ => {
                    let _ = req.respond(Response::empty(400));
                    continue;
                }
            }
        };
        let (reply, rx) = mpsc::sync_channel(1);
        let deadline = Instant::now() + Duration::from_secs(4);
        if tx
            .try_send(Job {
                session,
                request,
                reply,
                deadline,
            })
            .is_err()
        {
            let _ = req.respond(Response::empty(503));
            continue;
        }
        wake();
        let Ok((status, body, token)) = rx.recv_timeout(Duration::from_secs(50)) else {
            let _ = req.respond(Response::empty(503));
            continue;
        };
        let mut response = Response::from_string(if body.is_null() {
            String::new()
        } else {
            body.to_string()
        })
        .with_status_code(status)
        .with_header(Header::from_bytes("Content-Type", "application/json").unwrap())
        .with_header(Header::from_bytes("Cache-Control", "no-store").unwrap());
        if !token.is_empty() {
            response.add_header(Header::from_bytes("Mcp-Session-Id", token.as_bytes()).unwrap());
        }
        let _ = req.respond(response);
    }
}
fn identity(project: &Path) -> Result<Value> {
    let file = project.canonicalize()?;
    let root = file.parent().ok_or("missing project root")?;
    let report = host::discover(root)?;
    let row = edit::list(&report["projects"])
        .find(|p| p["project"].as_str().is_some_and(|f| Path::new(f) == file))
        .ok_or("unknown project")?;
    let content = Path::new(row["content"].as_str().ok_or("missing Content")?).canonicalize()?;
    if !content.starts_with(root) {
        return Err("external Content".into());
    }
    let clean = |p: &Path| p.to_string_lossy().trim_start_matches(r"\\?\").to_string();
    Ok(
        json!({"projectFile":clean(&file),"projectRoot":clean(root),"projectName":file.file_stem().unwrap_or_default().to_string_lossy(),"assetMount":format!("/{}",edit::text(&row["assetMount"])),"contentRoot":clean(&content)}),
    )
}
impl Agent {
    pub fn start(project: &Path, port: u16, wake: impl Fn() + Send + 'static) -> Result<Self> {
        Self::start_for(project, port, utm::verse::DEFAULT_FILE, wake)
    }
    pub fn start_for(
        project: &Path,
        port: u16,
        target: &str,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Self> {
        let target = utm::verse::validate_filename(target)?;
        let project = identity(project)?;
        let server = Server::http(("127.0.0.1", port)).map_err(|e| e.to_string())?;
        let port = server.server_addr().to_ip().ok_or("no loopback")?.port();
        let (tx, rx) = mpsc::sync_channel(4);
        let epoch = secret()?;
        let server = std::sync::Arc::new(server);
        let listener = Some(std::sync::Arc::clone(&server));
        let path = scoped_route(&project, target);
        std::thread::spawn(move || transport(server, tx, port, path, wake));
        Ok(Self {
            listener,
            rx,
            project,
            clients: HashMap::new(),
            epoch,
            endpoint: format!("http://127.0.0.1:{port}/mcp"),
            active: false,
            target: target.into(),
            editor_check: None,
            proposal: None,
            approval: None,
        })
    }
    /// Only explicit desktop checks can attest to a matching editor. Age
    /// reattachment must never refresh the lifetime of the original check.
    pub fn observe_editor(&mut self, age: Option<Duration>) {
        self.editor_check = age.and_then(|d| Instant::now().checked_sub(d));
    }
    pub fn status(&mut self, d: &Draft) -> Value {
        self.expire();
        let activities = self.clients.values().filter_map(|c| c.activity.as_ref())
            .map(|a| json!({"mode":a.0["mode"],"phase":a.0["phase"],"operation":a.0["operation"],"id":a.0["activityId"],"expiresIn":a.1.saturating_duration_since(Instant::now()).as_secs()})).collect::<Vec<_>>();
        let approved = self
            .approval
            .as_ref()
            .is_some_and(|a| a.1 == d.revision && a.2 > Instant::now());
        let origin = self.endpoint.strip_suffix("/mcp").unwrap_or_default();
        json!({"url":format!("{origin}{}",scoped_route(&self.project,&self.target)),"legacyUrl":self.endpoint,"clients":self.clients.len(),"revision":self.revision(d),"activities":activities,"approved":approved,"proposal":self.proposal.as_ref().and_then(|p|p.status(d))})
    }
    pub fn revision(&self, d: &Draft) -> String {
        format!("{}-{}", &self.epoch[..12], d.revision)
    }
    pub fn approve_save(&mut self, d: &Draft, recovery: std::path::PathBuf) -> Result<()> {
        self.approve_save_for(d, recovery, None)
    }
    pub fn approve_save_for(
        &mut self,
        d: &Draft,
        recovery: std::path::PathBuf,
        reviewed: Option<&str>,
    ) -> Result<()> {
        self.expire();
        if !d.unsynced() || !d.source_current()? {
            return Err("No current unsaved operations".into());
        }
        let activity = self
            .clients
            .values()
            .filter(|c| {
                c.lease.as_ref().is_some_and(|l| {
                    l.revision == d.revision && contract::allows(&l.operation, "save")
                })
            })
            .filter_map(|c| c.activity.as_ref())
            .find(|x| x.0["mode"] == "mutating")
            .ok_or("No current mutating activity")?;
        if reviewed.is_some_and(|key| activity.0["activityId"] != key) {
            return Err(
                "The reviewed agent activity ended. Review the current draft again.".into(),
            );
        }
        self.approval = Some((
            edit::text(&activity.0["activityId"]).to_owned(),
            d.revision,
            Instant::now() + Duration::from_secs(25),
            recovery,
        ));
        Ok(())
    }
    pub fn take_editor_job(&mut self, d: &mut Draft, pending: bool) -> Option<Job> {
        self.expire();
        while let Ok(job) = self.rx.try_recv() {
            let name = edit::text(&job.request["params"]["name"]);
            if !pending
                && job.request["method"] == "tools/call"
                && (name == "adopt_icon"
                    || (d.first_source()
                        && (name.starts_with("create_")
                            || name.starts_with("update_")
                            || name.starts_with("delete_")
                            || matches!(
                                name,
                                "set_storefront_membership"
                                    | "apply_catalog_patch"
                                    | "save_catalog"
                            ))))
            {
                return Some(job);
            }
            self.complete(job, d, pending);
        }
        self.expire();
        None
    }
    pub fn complete(&mut self, job: Job, d: &mut Draft, pending: bool) {
        if Instant::now() < job.deadline {
            let before = d.revision;
            let result = self.dispatch(d, pending, &job.session, &job.request);
            if before != d.revision {
                d.record("agent", edit::text(&job.request["params"]["name"]));
            }
            let _ = job.reply.send(result);
        }
        self.expire()
    }
    pub fn pump(&mut self, d: &mut Draft, pending: bool) {
        while let Ok(job) = self.rx.try_recv() {
            if Instant::now() >= job.deadline {
                continue;
            }
            let before = d.revision;
            let result = self.dispatch(d, pending, &job.session, &job.request);
            if before != d.revision {
                d.record("agent", edit::text(&job.request["params"]["name"]));
            }
            let _ = job.reply.send(result);
        }
        self.expire();
    }
    fn expire(&mut self) {
        let now = Instant::now();
        self.clients
            .retain(|_, c| c.seen.elapsed() < Duration::from_secs(1800));
        for c in self.clients.values_mut() {
            if c.activity.as_ref().is_some_and(|a| a.1 <= now) {
                c.activity = None;
                c.lease = None;
            }
            if c.lease.as_ref().is_some_and(|l| l.until <= now) {
                c.lease = None;
            }
        }
        let current = |id: &str, revision: u64| {
            self.clients.values().any(|c| {
                c.activity
                    .as_ref()
                    .is_some_and(|(a, _)| a["activityId"] == id && a["mode"] == "mutating")
                    && c.lease.as_ref().is_some_and(|l| l.revision == revision)
            })
        };
        if self
            .proposal
            .as_ref()
            .is_some_and(|p| p.until <= now || !current(&p.activity, p.revision))
        {
            self.proposal = None;
        }
        if self
            .approval
            .as_ref()
            .is_some_and(|(id, rev, t, _)| *t <= now || !current(id, *rev))
        {
            self.approval = None;
        }
        self.active = self.clients.values().any(|c| c.activity.is_some());
    }
    fn dispatch(
        &mut self,
        d: &mut Draft,
        pending: bool,
        sid: &str,
        r: &Value,
    ) -> (u16, Value, String) {
        self.expire();
        let method = edit::text(&r["method"]);
        let id = &r["id"];
        let reply = |data: Value| {
            (
                200,
                json!({"jsonrpc":"2.0","id":id,"result":data}),
                String::new(),
            )
        };
        if method == "initialize" && sid.is_empty() && !id.is_null() {
            if self.clients.len() >= 32 {
                return (429, Value::Null, String::new());
            }
            let Ok(key) = secret() else {
                return (503, Value::Null, String::new());
            };
            self.clients.insert(
                key.clone(),
                Client {
                    seen: Instant::now(),
                    inspected: false,
                    lease: None,
                    activity: None,
                },
            );
            let protocol = utm::rpc::protocol(&r["params"]["protocolVersion"]);
            let mut out = reply(
                json!({"protocolVersion":protocol,"capabilities":{"tools":{}},"serverInfo":{"name":"utm-mcp","version":env!("CARGO_PKG_VERSION")}}),
            );
            out.2 = key;
            return out;
        }
        let Some(client) = self.clients.get_mut(sid) else {
            return (404, Value::Null, String::new());
        };
        client.seen = Instant::now();
        if method == "internal.close" {
            self.clients.remove(sid);
            return (200, Value::Null, String::new());
        }
        if id.is_null() {
            return (202, Value::Null, String::new());
        }
        match method {
            "ping" => reply(json!({})),
            "tools/list" => reply(schema()),
            "tools/call" => {
                let params = &r["params"];
                let args = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                let name = edit::text(&params["name"]);
                let res = check_arguments(name, &args)
                    .and_then(|_| self.call(d, pending, sid, name, &args));
                let failed = res.is_err()
                    || name == "preflight_operation"
                        && res.as_ref().is_ok_and(|v| v["ready"] != true)
                    || name == "validate_migration_parity"
                        && res.as_ref().is_ok_and(|v| v["valid"] != true);
                let data=res.unwrap_or_else(|e|json!({"error":{"code":e.to_string(),"message":e.to_string()},"ready":false}));
                reply(
                    json!({"structuredContent":data,"content":[{"type":"text","text":data.to_string()}],"isError":failed}),
                )
            }
            _ => (
                200,
                json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Unknown method"}}),
                String::new(),
            ),
        }
    }
    fn call(
        &mut self,
        d: &mut Draft,
        pending: bool,
        sid: &str,
        name: &str,
        a: &Value,
    ) -> Result<Value> {
        if !a.is_object() {
            return Err("INVALID_ARGUMENTS".into());
        }
        if d.managed_filename() != self.target
            || !d.bound_to(Path::new(edit::text(&self.project["projectFile"])))?
        {
            return Err("PROJECT_DRAFT_MISMATCH".into());
        }
        let revision = self.revision(d);
        let busy = self.clients.iter().any(|(key, c)| {
            key != sid
                && c.activity
                    .as_ref()
                    .is_some_and(|a| a.0["mode"] == "mutating")
        });
        let now = Instant::now();
        let ttl = now + Duration::from_secs(contract::LEASE_SECONDS);
        let editor_ready = self
            .editor_check
            .is_some_and(|t| t.elapsed() < Duration::from_secs(contract::EDITOR_AGE_SECONDS));
        let heartbeat = now + Duration::from_secs(contract::HEARTBEAT_SECONDS);
        let activities: Vec<_> = self
            .clients
            .values()
            .filter_map(|c| c.activity.as_ref().map(|a| a.0.clone()))
            .collect();
        let status = json!({"state":if activities.is_empty(){"idle"}else{"active"},"current":activities.first(),"activities":activities});
        let client = self.clients.get_mut(sid).ok_or("SESSION_REQUIRED")?;
        let lease_ok = client.lease.as_ref().is_some_and(|l| {
            a["preflightToken"] == l.token && l.revision == d.revision && now < l.until
        });
        let project = &self.project;
        let verify = || -> Result<()> {
            let path = Path::new(edit::text(&project["projectFile"]));
            if identity(path)? != *project || !d.source_current()? {
                return Err("PROJECT_OR_SOURCE_CHANGED".into());
            }
            if pending {
                return Err("HUMAN_EDIT_PENDING".into());
            }
            Ok(())
        };
        if name == "apply_catalog_patch" || name.starts_with("delete_") {
            let dry = match a.get("dryRun") {
                None => name == "apply_catalog_patch",
                Some(v) => v.as_bool().ok_or("INVALID_DRY_RUN")?,
            };
            if dry {
                if a["expectedRevision"] != revision {
                    return Err("CATALOG_REVISION_CONFLICT".into());
                }
                if name == "apply_catalog_patch" && a["migration"]["mode"] == "existing-project" {
                    let reviewed =
                        utm::adoption::preview(&d.data, d.store_binding, d.managed_filename(), a)?;
                    let mut queued = false;
                    if a.get("activityId").is_some() || a.get("preflightToken").is_some() {
                        verify()?;
                        let record = &client
                            .activity
                            .as_ref()
                            .filter(|(r, t)| {
                                r["activityId"] == a["activityId"] && *t > Instant::now()
                            })
                            .ok_or("CALLER_ACTIVITY_REQUIRED")?
                            .0;
                        let lease = client
                            .lease
                            .as_ref()
                            .filter(|l| {
                                lease_ok
                                    && contract::migration(&l.operation)
                                    && l.operation == record["operation"]
                                    && l.until > Instant::now()
                            })
                            .ok_or("OPERATION_PREFLIGHT_SCOPE")?;
                        self.proposal = Some(proposal::Proposal::stage(
                            record,
                            d,
                            a,
                            &reviewed,
                            lease.until,
                        )?);
                        queued = true;
                    }
                    return Ok(
                        json!({"dryRun":true,"revision":revision,"proposedRevision":revision,
                         "snapshot":reviewed["catalog"],"validation":reviewed["validation"],"review":reviewed["review"],
                         "identityEvidence":reviewed["identityEvidence"],"parity":reviewed["parity"],
                         "desktopReviewRequested":queued,"commitRequiresDesktopApproval":true}),
                    );
                }
                let ops = translate(&d.data, name, a)?;
                let proposed = edit::patch(d.data.clone(), &ops)?;
                if !proposed["catalog"].is_object() {
                    return Err(proposed["validation"].to_string().into());
                }
                let review = utm::review::catalog(
                    &d.data,
                    d.store_binding,
                    &proposed["catalog"],
                    d.store_binding,
                )?;
                return Ok(
                    json!({"dryRun":true,"revision":revision,"proposedRevision":revision,"snapshot":proposed["catalog"],"validation":proposed["validation"],"review":review}),
                );
            }
        }
        match name {
            "utm_diagnostics" if a.as_object().is_some_and(|v| v.is_empty()) => {
                Ok(utm::doctor::report(Some(&d.data)))
            }
            "utm_changes" => {
                let mut changes = d.review(a["fromOpen"] == true, a["includeVerse"] == true)?;
                changes["revision"] = json!(revision);
                Ok(changes)
            }
            "utm_templates" => {
                let mut result=utm::templates::call(&d.data,d.store_binding,a)?;
                result["revision"]=json!(revision);
                Ok(result)
            }
            "utm_lab" => {
                let mut result = utm::lab::call_with_binding(&d.data, d.store_binding, a)?;
                result["revision"] = json!(revision);
                Ok(result)
            }
            "describe_operation_contract" => Ok(contract::describe()),
            "get_project_context" => {
                client.inspected = true;
                let mut v = project.clone();
                v["catalog"] = json!({"revision":revision,"dirty":d.unsynced()});
                v["agentActivity"] = status;
                v["managedFileOwned"] = json!(d.source_current()?);
                v["managedAssets"] = utm::assets::report(
                    &d.data,
                    Path::new(edit::text(&project["contentRoot"])),
                    edit::text(&project["assetMount"]),
                )?;
                v["editorConnection"] = json!({"editorConnected":editor_ready,"evidence":"desktop-workflow-check","maxAgeSeconds":contract::EDITOR_AGE_SECONDS});
                v["unappliedHumanEdit"] = json!(pending);
                v["targetManagedVerseFile"] = json!(d.managed_filename());
                v["productVersion"] = json!(env!("CARGO_PKG_VERSION"));
                Ok(v)
            }
            "get_activity_status" => Ok(status),
            "get_catalog_snapshot" => {
                let mut v = d.data.clone();
                for group in ["entitlements", "bundles"] {
                    if let Some(arr) = v[group].as_array_mut() {
                        for row in arr {
                            if let Some(o) = row.as_object_mut() {
                                o.remove("iconImageData");
                            }
                            if let Some(offers) =
                                row.get_mut("alternateOffers").and_then(Value::as_array_mut)
                            {
                                for offer in offers {
                                    if let Some(o) = offer.as_object_mut() {
                                        o.remove("iconImageData");
                                    }
                                }
                            }
                        }
                    }
                }
                if let Some(cfg) = v
                    .get_mut("generatedModuleConfiguration")
                    .and_then(Value::as_object_mut)
                {
                    cfg.insert("generateStorefrontBinding".into(), json!(d.store_binding));
                    cfg.insert("targetVerseFileName".into(), json!(d.managed_filename()));
                }
                let offers: Vec<_> = edit::list(&v["entitlements"])
                    .flat_map(|e| {
                        edit::list(&e["alternateOffers"]).map(move |r| {
                            let mut x = r.clone();
                            x["entitlementId"] = e["id"].clone();
                            x
                        })
                    })
                    .collect();
                Ok(
                    json!({"revision":revision,"savedRevision":format!("{}-{}",&self.epoch[..12],d.saved_revision),"dirty":d.unsynced(),"entitlements":v["entitlements"],"alternateOffers":offers,"bundles":v["bundles"],"storefrontMembership":v["storefrontMembership"],"storefronts":v["storefrontMembership"]["focused"],"config":v["generatedModuleConfiguration"],"retiredVerseKeys":v.get("retiredVerseKeys").cloned().unwrap_or(json!([])),"validation":edit::validate(&v),"acknowledgedWarnings":[]}),
                )
            }
            "validate_migration_parity" => {
                let mut report = utm::parity::check(a);
                report["revision"] = json!(revision);
                Ok(report)
            }
            "describe_integration_contract" => {
                utm::verse::integration_for(&d.data, d.store_binding, d.managed_filename())
            }
            "validate_catalog" => Ok(edit::validate(&d.data)),
            "preflight_operation" => {
                if client
                    .activity
                    .as_ref()
                    .is_some_and(|a| a.0["mode"] == "mutating")
                {
                    return Err("END_MUTATING_ACTIVITY_FIRST".into());
                }
                client.lease = None;
                if !client.inspected {
                    return Err("PROJECT_CONTEXT_REQUIRED".into());
                }
                let mut report = contract::evaluate(
                    a,
                    contract::Facts {
                        project,
                        revision: &revision,
                        current: identity(Path::new(edit::text(&project["projectFile"])))?
                            == *project
                            && d.source_current()?,
                        pending,
                        valid: edit::validate(&d.data)["draftValid"] == true,
                        editor: editor_ready,
                        icons: cfg!(windows),
                    },
                )?;
                if report["ready"] == true && report["requiresUtmMutation"] == true {
                    let token = secret()?;
                    let operation = edit::text(&a["operation"]).to_string();
                    report["lease"] = json!({"issuedAt":report["generatedAt"],"expiresAt":report["expiresAt"],
                        "ttlMs":contract::LEASE_SECONDS*1000,"mutationDomains":contract::operation(&operation)?["mutationDomains"]});
                    report["preflightToken"] = json!(token);
                    client.lease = Some(Lease {
                        token,
                        revision: d.revision,
                        until: ttl,
                        operation,
                    });
                }
                Ok(report)
            }
            "begin_activity" => {
                if client.activity.is_some() {
                    return Err("ACTIVITY_ALREADY_ACTIVE".into());
                }
                if a["mode"] == "mutating" {
                    if busy
                        || !lease_ok
                        || !client
                            .lease
                            .as_ref()
                            .is_some_and(|l| a["operation"] == l.operation)
                    {
                        return Err("OPERATION_PREFLIGHT_REQUIRED".into());
                    }
                    verify()?;
                } else if a["mode"] != "read-only"
                    || contract::operation(edit::text(&a["operation"])).is_err()
                {
                    return Err("INVALID_ACTIVITY".into());
                }
                let key = secret()?;
                let record = json!({"activityId":key,"mode":a["mode"],"operation":a["operation"],"status":"active","phase":edit::text(&a["phase"]).chars().take(100).collect::<String>()});
                client.activity = Some((record.clone(), heartbeat));
                Ok(json!({"activityId":key,"activity":record}))
            }
            _ => {
                let (activity, until) = client
                    .activity
                    .as_mut()
                    .filter(|x| x.0["activityId"] == a["activityId"])
                    .ok_or("CALLER_ACTIVITY_REQUIRED")?;
                match name {
                    "end_activity" => {
                        if !matches!(edit::text(&a["status"]), "success" | "failed" | "cancelled") {
                            return Err("INVALID_STATUS".into());
                        }
                        let mut record = activity.clone();
                        record["status"] = a["status"].clone();
                        if record["mode"] == "mutating" {
                            client.lease = None;
                        }
                        client.activity = None;
                        return Ok(json!({"activity":record}));
                    }
                    "heartbeat_activity" | "update_activity_phase" => {
                        if name == "update_activity_phase" {
                            activity["phase"] = json!(edit::text(&a["phase"])
                                .chars()
                                .take(100)
                                .collect::<String>());
                        }
                        *until = heartbeat;
                        return Ok(json!({"activity":activity}));
                    }
                    _ => (),
                }
                if activity["mode"] != "mutating" || !lease_ok {
                    return Err("OPERATION_PREFLIGHT_STALE".into());
                }
                if a["expectedRevision"] != revision {
                    return Err("CATALOG_REVISION_CONFLICT".into());
                }
                let operation = edit::text(&activity["operation"]);
                let domain = match name {
                    "save_catalog" => "save",
                    "adopt_icon" => "icon",
                    _ => "catalog",
                };
                if !contract::allows(operation, domain)
                    || !client
                        .lease
                        .as_ref()
                        .is_some_and(|l| l.operation == operation)
                    || (contract::migration(operation)
                        && domain == "catalog"
                        && !(name == "apply_catalog_patch"
                            && a["migration"]["mode"] == "existing-project"))
                    || (a["migration"]["mode"] == "existing-project"
                        && !contract::migration(operation))
                {
                    return Err("OPERATION_PREFLIGHT_SCOPE".into());
                }
                if contract::operation(operation)?["requiresEditorReady"] == true && !editor_ready {
                    return Err("EDITOR_CHECK_REQUIRED".into());
                }
                verify()?;
                if name == "save_catalog" {
                    use sha2::{Digest, Sha256};
                    let approval = self
                        .approval
                        .take()
                        .filter(|(id, rev, end, _)| {
                            *id == a["activityId"] && *rev == d.revision && *end > Instant::now()
                        })
                        .ok_or("HUMAN_SAVE_APPROVAL_REQUIRED")?;
                    let path = d.managed_path().ok_or("No managed file")?.to_owned();
                    if !d.unsynced() {
                        return Err("NO_DRAFT".into());
                    }
                    std::fs::create_dir_all(approval.3.parent().ok_or("No recovery location")?)?;
                    d.sync_to(&approval.3)?;
                    let hash = format!("{:x}", Sha256::digest(utm::catalog::read(&path)?));
                    client.lease.as_mut().unwrap().revision = d.revision;
                    client.lease.as_mut().unwrap().until =
                        Instant::now() + Duration::from_secs(contract::LEASE_SECONDS);
                    *until = heartbeat;
                    let snapshot = self.call(d, false, sid, "get_catalog_snapshot", &json!({}))?;
                    return Ok(
                        json!({"success":true,"fileName":d.managed_filename(),"contentHash":hash,"snapshot":snapshot,"revision":self.revision(d),"dirty":false}),
                    );
                }
                let file = Path::new(edit::text(&project["projectFile"]));
                let content = Path::new(edit::text(&project["contentRoot"]));
                let mut adoption = None;
                let migrating =
                    name == "apply_catalog_patch" && a["migration"]["mode"] == "existing-project";
                let ops = if migrating {
                    self.proposal
                        .as_ref()
                        .ok_or("MIGRATION_REVIEW_REQUIRED")?
                        .verify(d, activity, a)?;
                    Value::Null
                } else if name == "adopt_icon" {
                    let (ops, expr) = adoption_patch(&d.data, &a["target"])?;
                    adoption = Some(expr);
                    ops
                } else {
                    translate(&d.data, name, a)?
                };
                let proposed = if migrating {
                    utm::adoption::preview(&d.data, d.store_binding, d.managed_filename(), a)?
                } else {
                    edit::patch(d.data.clone(), &ops)?
                };
                if !proposed["catalog"].is_object() {
                    return Err(crate::report::summary(&proposed["validation"]).into());
                }
                if let Some(expr) = adoption.as_deref() {
                    d.editor.editor_check(
                        file,
                        content,
                        &d.data,
                        Some((edit::text(&a["sourceAssetPath"]), expr)),
                    )?;
                    utm::assets::require(
                        &proposed["catalog"],
                        content,
                        edit::text(&project["assetMount"]),
                        false,
                    )?;
                } else if d.first_source() {
                    d.editor
                        .require_project(&proposed["catalog"], content, file)?;
                } else {
                    utm::assets::require(
                        &proposed["catalog"],
                        content,
                        edit::text(&project["assetMount"]),
                        false,
                    )?;
                }
                verify()?;
                if Instant::now() >= *until
                    || Instant::now() >= client.lease.as_ref().unwrap().until
                {
                    return Err("OPERATION_PREFLIGHT_STALE".into());
                }
                if migrating {
                    self.proposal
                        .take()
                        .ok_or("MIGRATION_REVIEW_REQUIRED")?
                        .verify(d, activity, a)?;
                    d.apply_adoption(a, &proposed["catalog"])?;
                } else {
                    d.transact(ops)?;
                }
                client.lease.as_mut().unwrap().revision = d.revision;
                client.lease.as_mut().unwrap().until =
                    Instant::now() + Duration::from_secs(contract::LEASE_SECONDS);
                *until = heartbeat;
                let snapshot = self.call(d, false, sid, "get_catalog_snapshot", &json!({}))?;
                Ok(
                    json!({"revision":self.revision(d),"dirty":d.unsynced(),"validation":edit::validate(&d.data),"snapshot":snapshot,"verseAssetPath":adoption,"identityEvidence":proposed["identityEvidence"],"review":proposed["review"]}),
                )
            }
        }
    }
}
// The MCP SDK checks the envelope. Enforce the published tool shapes here as well,
// including on raw HTTP requests that never went through a client SDK.
fn check_arguments(name: &str, args: &Value) -> Result<()> {
    static TOOLS: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    let tools = TOOLS.get_or_init(schema);
    let tool = edit::list(&tools["tools"])
        .find(|t| t["name"] == name)
        .ok_or("UNKNOWN_TOOL")?;
    let schema = &tool["inputSchema"];
    let args = args.as_object().ok_or("INVALID_ARGUMENTS")?;
    if edit::list(&schema["required"]).any(|k| !args.contains_key(edit::text(k))) {
        return Err("MISSING_ARGUMENT".into());
    }
    for (key, v) in args {
        let allowed = match edit::text(&schema["properties"][key]["type"]) {
            "object" => v.is_object(),
            "string" => v.is_string(),
            "array" => v.is_array(),
            "boolean" => v.is_boolean(),
            "integer" => v.as_i64().is_some_and(|n| {
                let rule = &schema["properties"][key];
                rule["minimum"].as_i64().is_none_or(|min| n >= min)
                    && rule["maximum"].as_i64().is_none_or(|max| n <= max)
                    && rule["multipleOf"].as_i64().is_none_or(|step| step > 0 && n % step == 0)
            }),
            _ => false,
        };
        if !allowed {
            return Err(format!("INVALID_ARGUMENT {key}").into());
        }
    }
    Ok(())
}
fn schema() -> Value {
    let mut tools = Vec::new();
    for (name, required, optional) in [
        ("describe_operation_contract", "", ""),
        ("get_project_context", "", ""),
        (
            "adopt_icon",
            "expectedRevision activityId preflightToken target sourceAssetPath",
            "",
        ),
        ("get_catalog_snapshot", "", ""),
        ("get_activity_status", "", ""),
        ("validate_catalog", "", ""),
        ("describe_integration_contract", "", ""),
        (
            "save_catalog",
            "expectedRevision activityId preflightToken",
            "",
        ),
        (
            "preflight_operation",
            "operation",
            "requestedProject mode requestedScope externalReadiness approval",
        ),
        (
            "begin_activity",
            "operation mode",
            "phase description scope preflightToken",
        ),
        ("heartbeat_activity", "activityId", ""),
        ("update_activity_phase", "activityId phase", "description"),
        ("end_activity", "activityId status", "outcome"),
        (
            "update_entitlement",
            "expectedRevision activityId preflightToken entitlementId data",
            "",
        ),
        (
            "update_alternate_offer",
            "expectedRevision activityId preflightToken entitlementId alternateOfferId data",
            "",
        ),
        (
            "update_bundle",
            "expectedRevision activityId preflightToken bundleId data",
            "",
        ),
        (
            "update_storefront",
            "expectedRevision activityId preflightToken storefrontId data",
            "",
        ),
    ] {
        let mut fields = json!({});
        for field in required
            .split_whitespace()
            .chain(optional.split_whitespace())
        {
            fields[field] = json!({"type":if matches!(field,"target"|"data"|"requestedProject"|"requestedScope"|"scope"|"externalReadiness"|"approval"){"object"}else{"string"}});
        }
        tools.push(json!({"name":name,"description":name.replace('_'," "),"inputSchema":{"type":"object","properties":fields,"required":required.split_whitespace().collect::<Vec<_>>(),"additionalProperties":false}}));
    }
    for (kind, id) in [
        ("entitlement", "entitlementId"),
        ("alternate_offer", "alternateOfferId"),
        ("bundle", "bundleId"),
        ("storefront", "storefrontId"),
    ] {
        for action in ["create", "delete"] {
            let mut required = vec!["expectedRevision"];
            let mut props = json!({"expectedRevision":{"type":"string"},"preflightToken":{"type":"string"},"activityId":{"type":"string"}});
            if action == "create" {
                required.extend(["data", "activityId", "preflightToken"]);
                props["data"] = json!({"type":"object"})
            } else {
                required.push(id);
                props[id] = json!({"type":"string"});
                props["dryRun"] = json!({"type":"boolean","default":false})
            }
            if kind == "alternate_offer" {
                required.push("entitlementId");
                props["entitlementId"] = json!({"type":"string"})
            }
            tools.push(json!({"name":format!("{action}_{kind}"),"description":"Create a record or remove an unreferenced record. Identity is allocated by the server.","inputSchema":{"type":"object","properties":props,"required":required,"additionalProperties":false}}));
        }
    }
    tools.push(json!({"name":"apply_catalog_patch","description":"Atomic draft edits, dry run by default. Existing-project requests need confirmed parity, the matching migration activity and desktop review. Preview with the caller context to request review. Authorize each deletion.","inputSchema":{"type":"object","properties":{"expectedRevision":{"type":"string"},"operations":{"type":"array","items":{"type":"object"}},"preflightToken":{"type":"string"},"activityId":{"type":"string"},"dryRun":{"type":"boolean","default":true},"migration":{"type":"object"}},"required":["expectedRevision","operations"],"additionalProperties":false}}));
    tools.push(json!({"name":"set_storefront_membership","description":"Replace storefront membership in this shared draft.","inputSchema":{"type":"object","properties":{"expectedRevision":{"type":"string"},"entries":{"type":"array","items":{"type":"object"}},"storefrontId":{"type":"string"},"preflightToken":{"type":"string"},"activityId":{"type":"string"}},"required":["expectedRevision","entries","preflightToken","activityId"],"additionalProperties":false}}));
    tools.push(json!({"name":"validate_migration_parity","description":"Check legacy/proposed semantic pairs, public identity and runtime propagation. Read-only. Never authorizes migration.","inputSchema":{"type":"object","properties":{"entries":{"type":"array","items":{"type":"object"}},"operations":{"type":"array","items":{"type":"object"}}},"required":["entries"],"additionalProperties":false}}));
    tools.push(utm::lab::tool());
    tools.push(utm::templates::tool());
    tools.push(utm::doctor::tool());
    tools.push(json!({"name":"utm_changes","description":"Read field-level draft changes and recent operations against saved or opening state. Optional folded Verse diff. No writes.","inputSchema":{"type":"object","properties":{"fromOpen":{"type":"boolean"},"includeVerse":{"type":"boolean"}},"additionalProperties":false}}));
    for t in &mut tools {
        let name = edit::text(&t["name"]).to_owned();
        let read = matches!(
            name.as_str(),
            "describe_operation_contract"
                | "get_project_context"
                | "get_activity_status"
                | "get_catalog_snapshot"
                | "describe_integration_contract"
                | "validate_catalog"
                | "validate_migration_parity"
                | "utm_lab"
                | "utm_templates"
                | "utm_diagnostics"
                | "utm_changes"
        );
        t["annotations"] = json!({"readOnlyHint":read,"destructiveHint":name.starts_with("delete_")||matches!(name.as_str(),"apply_catalog_patch"|"save_catalog"),"idempotentHint":read,"openWorldHint":name=="adopt_icon"});
        match name.as_str(){
            "preflight_operation"|"begin_activity"=>{
                let ops=contract::describe()["operations"].as_array().unwrap().iter().map(|m|m["operation"].clone()).collect::<Vec<_>>();
                t["inputSchema"]["properties"]["operation"]["enum"]=json!(ops);
                t["inputSchema"]["properties"]["mode"]["enum"]=if name=="begin_activity"{json!(["read-only","mutating"])}else{json!(["full","catalog-only"])};
            },
            "describe_operation_contract"=>t["description"]=json!("Start here for operation requirements, shared draft rules, leases and supported migration steps."),
            "get_project_context"=>t["description"]=json!("Inspect the canonical project, current draft, editor evidence and package checks before preflight."),
            "adopt_icon"=>t["description"]=json!("Import a verified Texture2D under a new key. Requires native-icon-adoption or full migration with live evidence."),
            "save_catalog"=>t["description"]=json!("Save the current revision after one explicit desktop approval. Never compiles."),
            _=>()
        }
    }
    json!({"tools":tools})
}

fn translate(data: &Value, name: &str, args: &Value) -> Result<Value> {
    utm::mutation::translate(data, name, args, secret)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_template_price_obeys_the_advertised_schema() -> Result<()> {
        for price in [50,250,5000] {
            check_arguments("utm_templates", &json!({"template":"access","name":"Peak","priceVBucks":price}))?;
        }
        for price in [json!(true),json!(null),json!("250"),json!(250.5),json!(0),json!(-50),json!(175),json!(5050)] {
            assert!(check_arguments("utm_templates", &json!({"template":"access","name":"Peak","priceVBucks":price})).is_err());
        }
        Ok(())
    }
    #[test]
    fn operations() -> Result<()> {
        let d = Draft::sample();
        let ops = json!({"operations":[{"type":"update_entitlement","entitlementId":"pass","data":{"name":"Test"}},{"type":"create_entitlement","data":{"name":"Northern lights","description":"Enter the sky","shortDescription":"Access","priceVBucks":100,"iconTexture":"Icons.Light"}}]});
        let patch = translate(&d.data, "apply_catalog_patch", &ops)?;
        let draft = edit::patch(d.data.clone(), &patch)?;
        assert_eq!(draft["catalog"]["entitlements"][0]["name"], "Test");
        assert_eq!(
            draft["catalog"]["entitlements"][2]["verseKey"],
            "northern_lights"
        );
        let mut bad = ops.clone();
        bad["migration"] = json!({"mode":"existing-project"});
        assert!(translate(&d.data, "apply_catalog_patch", &bad).is_err());
        assert!(translate(
            &d.data,
            "apply_catalog_patch",
            &json!({"operations":[{"type":"delete_entitlement","entitlementId":"pass"}]})
        )
        .is_err());
        let mut bad = ops;
        bad["operations"][1]["data"]["publicIdentity"] = json!({});
        assert!(translate(&d.data, "apply_catalog_patch", &bad).is_err());
        Ok(())
    }
    #[test]
    fn timeout_and_revision() -> Result<()> {
        let root = std::env::temp_dir().join(format!("utm-lease-{}", std::process::id()));
        std::fs::create_dir(&root)?;
        let content = root.join("Content");
        std::fs::create_dir(&content)?;
        let project = root.join("Demo.uefnproject");
        std::fs::write(&project, "{}")?;
        let path = content.join("managed_transactions.verse");
        std::fs::write(&path, include_bytes!("../../tests/static.fixture"))?;
        let mut d = Draft::open(&project)?;
        let mut agent = Agent {
            listener: None,
            rx: mpsc::sync_channel(1).1,
            clients: HashMap::new(),
            project: identity(&project)?,
            epoch: secret()?,
            endpoint: String::new(),
            active: false,
            target: utm::verse::DEFAULT_FILE.into(),
            editor_check: None,
            proposal: None,
            approval: None,
        };
        let id = agent
            .dispatch(&mut d, false, "", &json!({"id":1,"method":"initialize"}))
            .2;
        agent.call(&mut d, false, &id, "get_project_context", &json!({}))?;
        let mut unbound = Draft::open(&path)?;
        assert_eq!(
            agent
                .call(&mut unbound, false, &id, "get_catalog_snapshot", &json!({}))
                .unwrap_err()
                .to_string(),
            "PROJECT_DRAFT_MISMATCH"
        );
        let other = root.join("Other.uefnproject");
        std::fs::write(&other, "{}")?;
        let mut foreign = Draft::open(&other)?;
        assert_eq!(
            agent
                .call(&mut foreign, false, &id, "get_project_context", &json!({}))
                .unwrap_err()
                .to_string(),
            "PROJECT_DRAFT_MISMATCH"
        );
        std::fs::remove_file(other)?;
        let pre = json!({"operation":"catalog-edit"});
        let denied = agent.call(&mut d, true, &id, "preflight_operation", &pre)?;
        assert_eq!(denied["error"]["code"], "HUMAN_EDIT_PENDING");
        assert!(denied.get("preflightToken").is_none());
        let token =
            agent.call(&mut d, false, &id, "preflight_operation", &pre)?["preflightToken"].clone();
        let begin = json!({"mode":"mutating","preflightToken":token,"operation":"catalog-edit"});
        agent
            .clients
            .get_mut(&id)
            .unwrap()
            .lease
            .as_mut()
            .unwrap()
            .until = Instant::now();
        assert!(agent
            .call(&mut d, false, &id, "begin_activity", &begin)
            .is_err());
        let token =
            agent.call(&mut d, false, &id, "preflight_operation", &pre)?["preflightToken"].clone();
        let begin = json!({"mode":"mutating","preflightToken":token,"operation":"catalog-edit"});
        let activity = agent.call(&mut d, false, &id, "begin_activity", &begin)?;
        let rev = agent.revision(&d);
        let op = json!({"activityId":activity["activityId"],"preflightToken":token,"expectedRevision":rev,"entitlementId":d.data["entitlements"][0]["id"],"data":{"name":"Remote"}});
        d.selection = edit::text(&d.data["entitlements"][0]["id"]).into();
        d.apply("Local", "500", "Brief", "Local change")?;
        assert!(agent
            .call(&mut d, false, &id, "update_entitlement", &op)
            .is_err());
        assert_eq!(d.selected().unwrap().0["name"], "Local");
        agent
            .clients
            .get_mut(&id)
            .unwrap()
            .activity
            .as_mut()
            .unwrap()
            .1 = Instant::now();
        agent.expire();
        assert!(!agent.active && agent.clients[&id].lease.is_none());
        std::fs::remove_dir_all(root)?;
        Ok(())
    }
}

pub fn adoption_patch(data: &Value, t: &Value) -> Result<(Value, String)> {
    let (group, rows) = match edit::text(&t["kind"]) {
        "primary" | "entitlement" => ("entitlements", &data["entitlements"]),
        "bundle" => ("bundles", &data["bundles"]),
        "alternate" | "alternate_offer" => (
            "alternateOffers",
            &edit::list(&data["entitlements"])
                .find(|e| e["id"] == t["parentId"])
                .ok_or("UNKNOWN_PARENT")?["alternateOffers"],
        ),
        _ => return Err("INVALID_ICON_TARGET".into()),
    };
    let row = edit::list(rows)
        .find(|e| e["id"] == t["id"])
        .ok_or("UNKNOWN_ICON_TARGET")?;
    let expr = format!(
        "{}.{}_Icon",
        edit::text(&data["generatedModuleConfiguration"]["assetFolderName"]),
        edit::text(&row["verseKey"])
    );
    Ok((
        json!([{"op":"update","group":group,"id":row["id"],"parentId":t["parentId"],"value":{"iconTexture":expr}}]),
        expr,
    ))
}
