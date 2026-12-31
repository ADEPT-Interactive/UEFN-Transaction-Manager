//! One serialized owner for local edits, MCP jobs, project identity and recovery.
use crate::catalog;
use std::{fs, io::Write, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};
use utm_desktop::{agent::Agent, model::Draft, utm::{self, catalog::Result, edit::{self,list,text}, json,Value}};

pub fn private_root() -> Result<PathBuf> {
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from)
        .or_else(||std::env::var_os("HOME").map(|p|PathBuf::from(p).join(".local/state")));
    let root=base.filter(|p|p.is_absolute()).ok_or("A user data directory is required")?.join("UTM-Studio");
    ensure_private(&root)?;
    Ok(root)
}
fn ensure_private(root:&Path)->Result<()> {
    let mut options = fs::DirBuilder::new();
    #[cfg(unix)] {
        use std::os::unix::fs::DirBuilderExt;
        options.mode(0o700);
    }
    options.recursive(true).create(root)?;
    if !root.symlink_metadata()?.is_dir(){return Err("Select a private local directory.".into());}
    Ok(())
}
fn now() -> u128 {SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis()}
fn display(p:&Path)->String {p.to_string_lossy().trim_start_matches(r"\\?\").to_string()}
fn reveal_guide(client:&str,review:&str)->Result<()> {
    // The IPC message cannot supply a path or a program to launch.
    let target=utm::packages::skills::location(client,review)?;
    #[cfg(windows)]
    let host=PathBuf::from(std::env::var_os("SystemRoot").ok_or("Windows directory is unavailable.")?).join("explorer.exe");
    #[cfg(not(windows))]
    let host=PathBuf::from("/usr/bin/xdg-open");
    if !host.is_absolute()||!host.is_file(){return Err("A file browser is unavailable. Copy the folder path instead.".into())}
    let mut child=std::process::Command::new(host).arg(target)
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn()?;
    std::thread::spawn(move||{let _=child.wait();});
    Ok(())
}
fn export_verse(d:&Draft,p:&Path)->Result<()> {
    if !p.extension().is_some_and(|e|e.eq_ignore_ascii_case("verse")) ||
        p.parent().ok_or("Missing parent")?.canonicalize()?.ancestors().any(|dir|dir.file_name().is_some_and(|f|f.eq_ignore_ascii_case("Content"))) {
        return Err("Choose a new .verse file outside Content. Use Sync to change the managed file.".into());
    }
    let verse=d.preview()?;
    let mut file=fs::OpenOptions::new().create_new(true).write(true).open(p)?;
    file.write_all(verse.as_bytes())?;
    file.sync_all()?;
    Ok(())
}

fn default_appearance()->Value{json!({"zoom":100,"density":"regular","motion":"system"})}
fn preferences(v:&Value)->Result<Value>{
    if !matches!(v["zoom"].as_u64(),Some(90|100|110|125|150))
        || !matches!(text(&v["density"]),"regular"|"compact")
        || !matches!(text(&v["motion"]),"system"|"reduced"){
        return Err("Choose a supported view size, spacing and motion preference.".into())
    }
    Ok(json!({"zoom":v["zoom"],"density":v["density"],"motion":v["motion"]}))
}

// IPC may deliver two different dry runs without changing the draft revision.
// A confirmation names exactly one preview across both forms of import.
enum ProposedEdit {
    Batch(Value),
    Preset { catalog:Value, binding:bool },
}

struct Proposal {
    revision:String,
    edit:ProposedEdit,
    checks:Option<String>,
}

#[derive(Default)]
pub struct Workspace {
    pub d: Draft,
    images:crate::media::Gallery,
    bench:crate::bench::Bench,
    root:PathBuf,
    options:crate::project_options::Options,
    copies:crate::work_copies::Copies,
    source:Option<PathBuf>,
    mode:String,
    epoch:u64,
    pending:bool,
    agent:Option<Agent>,
    recent:Vec<PathBuf>,
    projects:Vec<PathBuf>,
    targets:Vec<(PathBuf,String)>,
    editor:Value,
    monitor:crate::monitor::Monitor,
    checked:Option<std::time::Instant>,
    theme:String,
    appearance:Value,
    update:Option<(PathBuf,String,String)>,
    staged:Option<String>,
    migration:String,
    transfer:Value,
    reported:bool,
    exported:Option<u64>,
    serial:u64,
    proposal:Option<Proposal>,
    restore:Option<crate::recovery::Review>,
    suggestion:Option<PathBuf>,
}
impl Workspace {
    pub fn new(root:PathBuf)->Self {
        let config = fs::read_to_string(root.join("studio.json")).ok().filter(|s|s.len()<128*1024)
            .and_then(|s|utm::parse_fields(&s).ok()).unwrap_or(Value::Null);
        let mut s=Self{root,appearance:preferences(&config["appearance"]).unwrap_or_else(|_|default_appearance()),theme:match text(&config["theme"]){"light"=>"light","system"=>"system",_=>"dark"}.into(),
            targets:list(&config["targets"]).filter_map(|r|{
                let path=PathBuf::from(r[0].as_str()?);
                let name=utm::verse::validate_filename(r[1].as_str()?).ok()?;
                path.is_absolute().then(||(path,name.to_owned()))
            }).take(10).collect(),
            recent:list(&config["recent"]).filter_map(|r|r.as_str().map(PathBuf::from)).filter(|p|p.is_absolute()).take(10).collect(),..Self::default()};
        s.replace(Draft::empty("Untitled catalog".into()),None,"home");
        s
    }
    fn persist(&self)->Result<()> {
        let tmp=self.root.join(format!("settings-{}-{}.tmp",std::process::id(),now()));
        let mut file=fs::OpenOptions::new().create_new(true).write(true).open(&tmp)?;
        let bytes=json!({"version":1,"recent":self.recent,"theme":self.theme,"targets":self.targets,"appearance":self.appearance}).to_string();
        let written=file.write_all(bytes.as_bytes()).and_then(|_|file.sync_all());
        drop(file);
        if let Err(err)=written.and_then(|_|fs::rename(&tmp,self.root.join("studio.json"))){
            let _=fs::remove_file(&tmp);
            return Err(err.into())
        }
        Ok(())
    }
    pub fn initialize(&mut self,args:&[String],wake:impl Fn()+Send+'static)->Result<()> {
        let Some(file)=args.first() else {return Ok(())};
        let mode=args.get(1).map(String::as_str).unwrap_or("");
        if file=="--example" && mode.is_empty() {
            self.replace(catalog::example(),None,"example");
            return Ok(())
        }
        let path=Path::new(file);
        match mode {
            "--review-handoff" => {
                let d=Draft::open(path)?;
                d.review_proof(&std::env::var("UTM_HANDOFF_NONCE")?)?;
                self.replace(d,Some(path.into()),"snapshot");
                self.begin_transfer("review");
            }
            "--resume-handoff" => {
                let d=Draft::resume(path,Path::new(args.get(2).ok_or("Missing snapshot")?),&std::env::var("UTM_REVIEWED_SNAPSHOT")?)?;
                let p=path.canonicalize()?;
                let target=d.managed_filename().to_owned();
                self.replace(d,Some(p.clone()),"project");
                self.options.save()?;
                self.begin_transfer("resumed");
                self.track(p,"project",&target)?;
            }
            "" | "--agent-port" | "--target" => {
                let mut flags=args[1..].iter();
                let mut port=None;
                let mut target=None;
                while let Some(option)=flags.next(){
                    match option.as_str(){
                        "--agent-port" if port.is_none()=>port=Some(flags.next().ok_or("Missing port")?.parse()?),
                        "--target" if target.is_none()=>target=Some(utm::verse::validate_filename(flags.next().ok_or("Missing target filename")?)?),
                        _=>return Err("Unknown or repeated project option.".into())
                    }
                }
                if let Some(name)=target{self.open_target(path,Some(name))?}else{self.open(path)?;}
                if let Some(port)=port{self.enable(port,wake)?;}
            }
            _ => return Err("Unknown start option".into())
        }
        Ok(())
    }
    fn replace(&mut self,mut d:Draft,source:Option<PathBuf>,mode:&str) {
        self.agent=None;
        if d.selected().is_none(){d.selection=d.rows("").first().map(|r|r.0.clone()).unwrap_or_default();}
        self.epoch+=1;
        self.d=d;
        self.copies=crate::work_copies::Copies::open(&self.root,source.as_deref().filter(|_|mode=="project"),&self.d);
        self.options=crate::project_options::Options::open(&self.root,source.as_deref().filter(|_|mode=="project"),&self.d);
        self.mode=mode.into();
        self.bench=crate::bench::Bench::open(&self.root,source.as_deref(),self.d.managed_filename(),mode);
        self.images=crate::media::Gallery::open(&self.root,source.as_deref().filter(|_|mode!="snapshot"),&self.d);
        self.source=source;
        self.editor=Value::Null;
        self.checked=None;
        self.monitor.clear();
        self.pending=false;
        self.exported=None;
        self.proposal=None;
        self.restore=None;
        self.suggestion=None;
        self.update=None;self.staged=None;
        self.migration.clear();
        self.transfer=Value::Null;
        self.reported=false;
    }
    fn open(&mut self,path:&Path)->Result<()> {
        self.open_target(path,None)
    }
    fn open_target(&mut self,path:&Path,requested:Option<&str>)->Result<()>{
        let is_project=path.extension().is_some_and(|s|s.eq_ignore_ascii_case("uefnproject"));
        if requested.is_some()&&!is_project{return Err("Choose a project descriptor to select its Verse target.".into())}
        let p=path.canonicalize()?;
        let target=requested.or_else(||self.targets.iter().find(|(x,_)|x==&p).map(|(_,s)|s.as_str())).unwrap_or(utm::verse::DEFAULT_FILE).to_owned();
        let d=Draft::open_target(path,&target)?;
        let mode=if d.bound_to(path)?{"project"}else if d.managed_path().is_some(){"verse"}else if d.preferences.is_object(){"snapshot"}else{"catalog"};
        self.replace(d,Some(p.clone()),mode);
        self.track(p,mode,&target)
    }
    fn track(&mut self,p:PathBuf,mode:&str,target:&str)->Result<()>{
        if mode=="project"{
            self.targets.retain(|(x,_)|x!=&p);
            if target!=utm::verse::DEFAULT_FILE{self.targets.insert(0,(p.clone(),target.to_owned()));}
        }
        if mode!="snapshot"{
            self.recent.retain(|r|r!=&p);
            self.recent.insert(0,p);
            self.recent.truncate(10);
            self.targets.retain(|(p,_)|self.recent.contains(p));
            if self.migration.is_empty(){let _=self.persist();}else{self.persist()?;}
        }
        Ok(())
    }
    fn project(&self)->Result<&Path> {
        let p=self.source.as_deref().ok_or("Open a project descriptor first.")?;
        if self.mode!="project" || !self.d.bound_to(p)? {return Err("Select a .uefnproject descriptor.".into());}
        if !self.d.source_current()? {return Err("Project or source changed. Export your draft before reloading.".into());}
        Ok(p)
    }
    fn enable(&mut self,port:u16,wake:impl Fn()+Send+'static)->Result<()> {
        if self.agent.is_some(){return Err("Stop the current endpoint before starting another.".into())}
        self.agent=Some(Agent::start_for(self.project()?,port,self.d.managed_filename(),wake)?);
        Ok(())
    }
    pub fn pump(&mut self)->bool {
        let before=self.d.revision;
        if let Some(agent)=&mut self.agent {
            let age=self.checked.filter(|_|self.editor["ok"]==true&&self.editor["report"]["workflowListener"]==true).map(|t|t.elapsed());
            agent.observe_editor(age);
            agent.pump(&mut self.d,self.pending);
        }
        if before!=self.d.revision{self.copies.after_revision(&self.d,self.options.keep_draft);}
        before!=self.d.revision
    }
    pub fn status(&mut self)->Value {
        self.agent.as_mut().map(|a|a.status(&self.d)).unwrap_or(Value::Null)
    }
    fn preview_edit(&mut self,reply:&mut Value,edit:ProposedEdit,checks:Option<String>)->Result<()> {
        self.serial=self.serial.checked_add(1).ok_or("Reopen this window to review more edits.")?;
        let revision=self.revision();
        reply["revision"]=json!(revision);
        reply["proposal"]=json!(self.serial.to_string());
        self.proposal=Some(Proposal{revision,edit,checks});
        Ok(())
    }
    fn apply_edit(&mut self,op:&str,msg:&Value)->Result<()> {
        let Proposal{revision,edit,checks}=self.proposal.take().ok_or("Review the proposed changes first.")?;
        if revision!=self.revision() || msg["reviewed"]!=revision || msg["proposal"]!=self.serial.to_string() {
            return Err("The draft or proposal changed. Review the changes again.".into());
        }
        self.bench.require_current(checks.as_deref())?;
        match (op,edit) {
            ("applyBatch",ProposedEdit::Batch(operations))=>{self.d.transact(operations)?;},
            ("applyPreset",ProposedEdit::Preset{catalog,binding})=>{self.d.replace_catalog(catalog,binding)?;},
            _=>return Err("This confirmation belongs to a different edit. Review it again.".into())
        }
        Ok(())
    }
    pub fn revision(&self)->String {format!("{}-{}",self.epoch,self.d.revision)}
    pub fn view(&mut self)->Value {
        let status=self.status();
        let mut validation=edit::validate(&self.d.data);
        self.options.annotate(&self.d,&mut validation);
        let recent:Vec<_>=self.recent.iter().map(|p|display(p)).collect();
        let changed=self.d.dirty && self.exported!=Some(self.d.revision);
        let gallery=self.images.flush(&self.d);
        json!({"artwork":gallery,"label":self.d.label,"catalog":self.d.data,"selection":self.d.selection,"dirty":self.d.dirty,
            "changed":changed,"canUndo":self.d.can_undo(),"canRedo":self.d.can_redo(),"revision":self.revision(),"edit":self.d.revision,
            "mode":self.mode,"binding":self.d.store_binding,"unsynced":self.d.unsynced(),
            "managed":self.d.managed_path().map(display),"targetFile":self.d.managed_filename(),"first":self.d.first_source(),
            "source":self.source.as_deref().map(display),"recent":recent,"theme":self.theme,"appearance":self.appearance,
            "agent":status,"validation":validation,"editor":self.editor,"monitor":self.monitor.view(std::time::Instant::now()),"platforms":edit::PLATFORMS,"countries":edit::COUNTRIES,
            "os":std::env::consts::OS,"platform":utm::doctor::platform(),"migration":self.migration,"transfer":self.transfer,
            "localDrafts":self.copies.view(self.d.revision),"projectOptions":self.options.view(),"preferences":self.d.preferences.as_object().map_or(0,|o|o.len()),
            "version":env!("CARGO_PKG_VERSION")})
    }
    // Freeze the initial comparison. Subsequent draft changes cannot rewrite what
    // was transferred. Never send the snapshot, a nonce or raw preferences to UI.
    fn begin_transfer(&mut self,kind:&str) {
        let draft=&self.d;
        let catalog=&draft.data;
        let modules=&catalog["generatedModuleConfiguration"];
        let cfg=&draft.preferences["config"];
        let offers=list(&catalog["entitlements"]);
        let count=offers.map(|offer|1+list(&offer["alternateOffers"]).count()).sum::<usize>();
        let names=["infoModuleName","entitlementsModuleName","offersModuleName","pricesModuleName"].map(|key|text(&modules[key]));
        self.transfer=json!({
            "target":draft.managed_filename(),"device":text(&modules["deviceClassName"]),
            "modules":names,
            "offers":count,"bundles":list(&catalog["bundles"]).count(),
            "stores":1+list(&catalog["storefrontMembership"]["focused"]).count(),
            "retired":list(&catalog["retiredVerseKeys"]).count(),
            "groups":draft.preferences.as_object().map_or(0,|o|o.len()),
            "savedBinding":draft.store_binding,"displayedBinding":cfg["generateStorefrontBinding"].as_bool(),
            "backup":cfg["autoBackup"].as_bool(),"workflow":cfg["enableVerseWorkflowServer"].as_bool(),
            "effectiveWorkflow":self.options.can_compile()
        });
        self.migration=kind.into();
    }
    fn handoff(&mut self,previewed:bool,cancelled:bool)->Result<()> {
        if self.reported || self.migration.is_empty(){return Ok(())}
        let nonce=std::env::var("UTM_HANDOFF_NONCE")?;
        if nonce.len()!=64 || !nonce.bytes().all(|b|b.is_ascii_hexdigit()){return Err("Invalid review challenge".into())}
        let proof=match self.migration.as_str() {
            "review" if cancelled => json!({"pid":std::process::id(),"challenge":nonce,"cancelled":true}),
            "review" if previewed => self.d.review_proof(&nonce)?,
            "resumed" if !previewed =>json!({"pid":std::process::id(),"challenge":nonce,"loaded":true}),
            _=>return Ok(()),
        };
        let mut pipe=std::io::stdout().lock();
        writeln!(pipe,"{proof}")?;
        pipe.flush()?;
        self.reported=true;
        Ok(())
    }
    fn recovery(&self)->Result<PathBuf> {
        let parent=self.root.join("Recovery");
        ensure_private(&parent)?;
        Ok(parent.join(format!("{}-{}",now(),std::process::id())))
    }
    fn recovery_rows(&self)->Result<Vec<crate::recovery::Row>>{
        crate::recovery::history(&self.root,self.source.as_deref().filter(|_|self.mode=="project"),&self.d)
    }
    fn history(&self)->Result<Value>{
        Ok(Value::Array(self.recovery_rows()?.into_iter().map(|r|r.meta).collect()))
    }
    // The log only suggests a path. Do not read the suggested project
    // until the person accepts it and the latest event still names it.
    fn logged_project(&self)->Result<PathBuf> {
        let log=self.root.parent().ok_or("Missing user data root")?.join("UnrealEditorFortnite/Saved/Logs/UnrealEditorFortnite.log");
        let report=utm::host::lifecycle(&log).map_err(|_|"No readable editor log. Use Open project to browse.")?;
        if report["state"]!="opened"{return Err("No open project in the latest log. Use Open project to browse.".into())}
        let p=PathBuf::from(text(&report["project"]));
        #[cfg(windows)]
        if !matches!(p.components().next(),Some(std::path::Component::Prefix(v)) if matches!(v.kind(),std::path::Prefix::Disk(_))) {
            return Err("Select a local project descriptor.".into())
        }
        if !p.is_absolute() || p.components().any(|v|matches!(v,std::path::Component::ParentDir)) || !p.extension().is_some_and(|e|e.eq_ignore_ascii_case("uefnproject")){
            return Err("Choose the descriptor manually.".into())
        }
        Ok(p)
    }
    fn discover(&mut self,root:&Path)->Result<Value> {
        let mut folders=vec![root.to_owned()];
        for child in fs::read_dir(root)?.take(2000).flatten(){
            if child.file_type()?.is_dir(){folders.push(child.path());}
        }
        let mut items=vec![];
        self.projects.clear();
        for dir in folders {
            if let Ok(report)=utm::host::discover(&dir) {
                for row in list(&report["projects"]) {
                    let p=PathBuf::from(text(&row["project"]));
                    items.push(json!({"path":display(&p),"managed":row["managed"].is_string(),"mount":row["assetMount"]}));
                    self.projects.push(p);
                }
            }
        }
        Ok(Value::Array(items))
    }
    fn editor_command(&mut self, args:&Value,compile:bool)->Result<Value>{
        let path=self.project()?.to_path_buf();
        if compile && !self.options.can_compile(){return Err("Compile is off for this catalog. Enable it in Settings before using Workflow.".into())}
        if compile && (self.d.first_source()||self.d.unsynced()){
            return Err("Sync the draft before compiling. UEFN only sees the saved file.".into())
        }
        #[cfg(target_os="linux")]self.d.editor.invalidate();
        let (link,report)=crate::monitor::check(&path,args,compile)?;
        self.d.editor=link;
        Ok(report)
    }
    pub fn begin_observation(&mut self,msg:&Value)->Option<crate::monitor::Probe>{
        if msg["revision"]!=self.revision()||self.pending||!self.migration.is_empty(){return None}
        let Ok(path)=self.project().map(Path::to_path_buf) else{
            self.monitor.clear();self.editor=Value::Null;self.checked=None;
            return None
        };
        self.monitor.take(std::time::Instant::now(),&path,self.revision())
    }
    pub fn observe(&mut self,done:crate::monitor::Completion)->bool{
        let current=done.revision==self.revision()&&self.project().is_ok_and(|p|p==done.project);
        if !self.monitor.finish(&done,std::time::Instant::now(),current){return false}
        // Do not extend a manual editor approval by checking in the background.
        self.editor=match done.result {
            Ok((link,report))=>{
                if self.editor["report"]["pid"]!=report["pid"]||self.editor["report"]["processStart"]!=report["processStart"]{
                    self.checked=None;
                }
                self.d.editor=link;
                json!({"at":now(),"action":"observe","ok":true,"report":report})
            }
            Err(error)=>{
                #[cfg(target_os="linux")]self.d.editor.invalidate();
                self.checked=None;
                json!({"at":now(),"action":"observe","ok":false,"error":error,"reason":utm::doctor::issue(&error)})
            }
        };
        true
    }
    pub fn observation(&self,changed:bool)->Value{
        json!({"op":"observation","revision":self.revision(),"changed":changed,"editor":self.editor,"monitor":self.monitor.view(std::time::Instant::now())})
    }
    pub fn command(&mut self, msg:&Value, file:Option<PathBuf>,wake:impl Fn()+Send+'static)->Result<Value> {
        let op=text(&msg["op"]);
        if op=="ready" {return Ok(json!({}));}
        if op=="forgetEvidence"{
            self.monitor.clear();self.editor=Value::Null;self.checked=None;
            #[cfg(target_os="linux")]self.d.editor.invalidate();
            return Ok(Value::Null)
        }
        if op=="iconDiscard"{self.images.discard();return Ok(Value::Null)}
        if op=="benchDismiss"{self.bench.dismiss_matrix(text(&msg["review"]));return Ok(Value::Null)}
        if op=="pending" {
            self.pending=msg["value"]==true;
            return Ok(Value::Null)
        }
        if op=="presented" {
            self.handoff(msg["verse"]==true,false)?;
            return Ok(Value::Null)
        }
        if msg["revision"]!=self.revision() {
            return Err("The draft changed. Your input is still here. Review the current revision before trying again.".into())
        }
        if self.migration=="review" && !matches!(op,"changes"|"preview"|"status"|"inspect"|"lab"|"close") {
            return Err("This snapshot is open for read-only migration review.".into())
        }
        if op=="lint" {
            return edit::lint(self.d.data.clone(),text(&msg["id"]),&msg["fields"])
        }
        // Keep an unapplied inspector intact until a replacement really opens.
        // Cancellation, a failed parse or a stale revision cannot clear it.
        let approved_switch=msg["replaceAfterOpen"]==true && matches!(op,"open"|"recent"|"project"|"reload"|"new"|"home"|"example"|"useDetected");
        if self.pending && !approved_switch && !matches!(op,"appearance"|"apply"|"store"|"create"|"discard"|"import"|"status"|"close") {
            return Err("Apply or discard the changes in the inspector first.".into())
        }
        let file_opt=file;
        let file=||file_opt.as_deref().ok_or("Choose a file.");
        let selected=text(&msg["id"]);
        if !selected.is_empty() && matches!(op,"apply"|"remove"|"create"|"import"){
            if !edit::rows(&self.d.data).iter().any(|(r,_)|r["id"]==selected){return Err("Select a current offer first.".into())}
            self.d.selection=selected.to_owned();
        }
        let mut reply=Value::Null;
        let was=(self.epoch,self.d.revision);
        match op {
            "reviewWarning"|"workflowSetting"|"retainDraft"=>{
                self.options.update(&self.d,msg)?;
                if op=="retainDraft"&&self.options.keep_draft{self.copies.automatic(&self.d);}
            }
            "localSave"=>{
                self.project()?;
                self.copies.write(&self.d,false)?;
                self.copies.refresh(&self.d)?;
            }
            "localReview"=>{
                self.project()?;
                reply=self.copies.review(&self.d,text(&msg["key"]),self.revision())?;
            }
            "localRestore"|"localOpen"|"localRemove"=>{
                self.project()?;
                let revision=self.revision();
                if let Some(copy)=self.copies.decide(&mut self.d,msg,&revision)?{
                    self.replace(copy,None,"scratch");
                }
            }
            "discard"=>self.pending=false,
            "home"|"new"=>self.replace(Draft::empty("Untitled catalog".into()),None,if op=="home"{"home"}else{"scratch"}),
            "example"=>self.replace(catalog::example(),None,"example"),
            "open"=>self.open(file()?)?,
            "reload"|"recent"|"project"=>{
                let i=msg["index"].as_u64().unwrap_or_default() as usize;
                let p=match op {
                    "reload"=>self.source.as_ref(),
                    "recent"=>self.recent.get(i),
                    _=>self.projects.get(i)
                }.ok_or("Choose a project.")?.clone();
                self.open(&p)?;
            }
            "targetFile"=>{
                if self.mode!="project" || self.d.unsynced()||self.agent.is_some(){
                    return Err("Sync or undo draft changes and stop agent access before switching files.".into());
                }
                let p=self.source.as_ref().ok_or("Select the project.")?.clone();
                let target=utm::verse::validate_filename(text(&msg["target"]))?;
                self.open_target(&p,Some(target))?;
            }
            "forget"=>{
                self.recent.clear();self.targets.clear();
                self.persist()?;
            }
            "detect"=>{
                self.suggestion=None;
                let p=self.logged_project()?;
                reply=json!({"path":display(&p)});
                self.suggestion=Some(p);
            }
            "useDetected"=>{
                let p=self.suggestion.take().ok_or("Search for the project again.")?;
                if self.logged_project().as_ref().ok()!=Some(&p) {
                    return Err("The editor project changed or closed during review. Find the project again or browse to its descriptor.".into());
                }
                if !p.symlink_metadata().is_ok_and(|m|m.is_file()) {
                    return Err("The suggested descriptor is missing or linked. Choose a local project manually.".into());
                }
                self.open(&p)?;
            }
            "discover"=>{
                let root=Path::new(text(&msg["root"]));
                if !root.is_absolute(){return Err("Enter the full path to a projects directory.".into())}
                reply=self.discover(root)?;
            }
            "theme"=>{
                let mode=text(&msg["value"]);
                if !matches!(mode,"system"|"light"|"dark"){return Err("Unknown theme".into())}
                let previous=std::mem::replace(&mut self.theme,mode.to_owned());
                if let Err(e)=self.persist(){self.theme=previous;return Err(e)}
            }
            "appearance"=>{
                let previous=std::mem::replace(&mut self.appearance,preferences(&msg["appearance"])?);
                if let Err(e)=self.persist(){self.appearance=previous;return Err(e)}
            }
            "packageInspect"=>{
                self.update=None;
                self.staged=None;
                let pin=text(&msg["pin"]);
                reply=utm::packages::inspect(file()?,pin)?;
                self.update=Some((file()?.to_path_buf(),pin.to_owned(),self.revision()));
            }
            "packageStatus"=>reply=utm::packages::status(&self.root.join("Packages"))?,
            "packageStage"=>{
                let (source,pin,rev)=self.update.as_ref().ok_or("Choose a native manifest to review first.")?;
                if rev!=&self.revision()||*pin!=msg["pin"]||msg["confirmed"]!=true{
                    return Err("Your review is out of date. Select the manifest again.".into())
                }
                let dir=self.root.join("Packages");
                let verified=utm::packages::stage(source,pin,&dir)?;
                self.staged=Some(pin.clone());
                self.update=None;
                reply=json!({"package":verified,"status":utm::packages::status(&dir)?});
            }
            "packageSelect"=>{
                let pin=text(&msg["pin"]);
                if self.staged.as_deref()!=Some(pin)||msg["confirmed"]!=true{return Err("Stage a verified copy before selecting it.".into())}
                reply=utm::packages::select(&self.root.join("Packages"),pin,text(&msg["head"]))?;
                self.staged=None;
            }
            "packageRollback"=>{
                if msg["confirmed"]!=true{return Err("Review the previous version first.".into())}
                reply=utm::packages::rollback(&self.root.join("Packages"),text(&msg["pin"]),text(&msg["head"]))?;
                self.update=None;
                self.staged=None;
            }
            "create"=>catalog::create(&mut self.d,msg)?,
            "apply"=>catalog::apply(&mut self.d,msg)?,
            "store"=>catalog::store(&mut self.d,msg)?,
            "remove"=>self.d.remove()?,
            "binding"=>self.d.toggle_binding()?,
            "undo"=>{if !self.d.revert()? {return Err("No earlier draft.".into());}},
            "redo"=>{if !self.d.redo(){return Err("No edit to redo.".into());}},
            "changes"=>{
                reply=self.d.review(msg["fromOpen"]==true,msg["includeVerse"]==true)?;
                if self.migration!="review"{self.bench.annotate(&mut reply,&self.d.data,None);}
            }
            "pricePlan"|"patchPlan"=>{
                self.proposal=None;
                self.restore=None;
                let ops=if op=="pricePlan"{
                    utm::review::price_patch(&self.d.data,&msg["plan"])?
                }else{
                    let path=file()?;
                    if !path.extension().is_some_and(|v|v.eq_ignore_ascii_case("json")){return Err("Choose a JSON operations file.".into());}
                    let bytes=utm::catalog::read(path)?;
                    utm::review::operations(&bytes)?
                };
                let (plan,next)=utm::review::preview_with_catalog(&self.d.data,self.d.store_binding,&ops)?;
                reply=plan;
                if list(&reply["changes"]).next().is_none(){return Err("No changes to apply.".into());}
                let checked=self.bench.annotate(&mut reply,&self.d.data,Some(&next));
                self.preview_edit(&mut reply,ProposedEdit::Batch(ops),checked)?;
            }
            "preset"=>{
                self.proposal=None;
                let path=file()?;
                if !path.extension().is_some_and(|v|v.eq_ignore_ascii_case("json")) {return Err("Choose a JSON preset.".into());}
                let bytes=utm::catalog::read(path)?;
                let (data,binding)=utm::preset::decode(&bytes,&self.d.data["generatedModuleConfiguration"])?;
                let next=utm::preset::replacement(&self.d.data,data)?;
                let count=|v:&Value|edit::rows(v).len();
                let removed=edit::rows(&self.d.data).into_iter().filter(|(r,_)|!edit::rows(&next).iter().any(|(x,_)|x["id"]==r["id"])).count();
                reply=json!({"file":display(path),"before":count(&self.d.data),"after":count(&next),"removed":removed,"storefronts":list(&next["storefrontMembership"]["focused"]).count(),"binding":binding});
                if self.d.managed_path().is_some()&&!self.d.first_source()&&next["generatedModuleConfiguration"]!=self.d.data["generatedModuleConfiguration"]{
                    return Err("Existing projects retain published module names.".into());
                }
                reply["diff"]=utm::review::catalog(&self.d.data,self.d.store_binding,&next,binding)?;
                reply["settings"]=utm::preset::options(&utm::catalog::parse(&bytes)?)["config"].clone();
                let checked=self.bench.annotate(&mut reply,&self.d.data,Some(&next));
                self.preview_edit(&mut reply,ProposedEdit::Preset{catalog:next,binding},checked)?;
            }
            "applyPreset"|"applyBatch"=>self.apply_edit(op,msg)?,
            "modules"=>self.d.set_modules(&msg["fields"])?,
            "export"=>{
                self.options.export(&mut self.d);
                self.d.preset_export(file()?)?;
                if self.d.managed_path().is_none() {self.exported=Some(self.d.revision);}
            }
            "exportVerse"=>export_verse(&self.d,file()?)?,
            "preview"=>reply=json!({"verse":self.d.preview()?,"contract":utm::verse::integration_for(&self.d.data,self.d.store_binding,self.d.managed_filename()).ok()}),
            "inspect"=>{
                let p=self.d.managed_path().and_then(Path::parent).ok_or("Open a managed source or project to check local icon files.")?;
                reply=utm::assets::report(&self.d.data,p,"")?;
            }
            "benchList"|"benchOpen"|"benchExport"|"benchMatrix"|"benchChange"=>{
                let revision=self.revision();
                reply=self.bench.command(&self.d.data,&revision,msg,file_opt.as_deref())?;
            }
            "lab"=>{
                let action=text(&msg["action"]);
                reply=utm::lab::run(action,&self.d.data,&msg["scenario"])?;
                if action=="audit" {
                    if let Some(dir)=self.d.managed_path().and_then(Path::parent){
                        match utm::assets::report(&self.d.data,dir,""){
                            Ok(assets)=>reply["assets"]=assets,
                            Err(e)=>reply["assetError"]=json!(e.to_string())
                        }
                    }
                }
            }
            "history"=>{
                if let Err(e)=self.copies.refresh(&self.d){self.copies.error=Some(e.to_string());}
                reply=self.history()?;
            }
            "recoveryReview"|"restoreFile"=>{
                self.restore=None;
                let path=if op=="restoreFile"{file()?.to_owned()}else{
                    self.recovery_rows()?.into_iter().find(|r|r.meta["id"]==msg["record"]).ok_or("Select a backup for this source.")?.path
                };
                let (record,info)=crate::recovery::Review::prepare(&self.d,self.revision(),&path,op=="restoreFile")?;
                self.restore=Some(record);
                reply=info;
            }
            "restore"|"recoverDraft"=>{
                let r=self.restore.take().ok_or("Compare a recovery entry first.")?;
                let version=self.revision();
                if msg["reviewed"]!=version{return Err("The current revision changed. Review the backup again.".into())}
                r.apply(&mut self.d,&version,text(&msg["hash"]),op=="recoverDraft")?;
                self.editor=Value::Null;
            }
            "sync"=>{
                let recovery=self.recovery()?;
                self.d.sync_to(&recovery)?;
                self.editor=Value::Null;
                reply=json!({"recovery":display(&recovery)});
            }
            "agent"=>{
                if msg["enable"]==true {
                    self.enable(u16::try_from(msg["port"].as_u64().ok_or("Enter a port between 0 and 65535.")?)?,wake)?;
                } else {self.agent=None;}
            }
            "migrationReview"|"migrationDecision"=>{
                let agent=self.agent.as_mut().ok_or("No connected agent.")?;
                if agent.revision(&self.d)!=msg["agentRevision"]{return Err("The shared revision changed. Review it again.".into())}
                let decision=if op=="migrationReview"{None}else{Some(msg["approve"].as_bool().ok_or("Choose whether to approve this migration.")?)};
                reply=agent.proposal(&self.d,text(&msg["proposal"]),decision)?;
            }
            "authorize"=>{
                let p=self.recovery()?;
                let agent=self.agent.as_mut().ok_or("Enable project access first.")?;
                if agent.revision(&self.d)!=msg["agentRevision"]{return Err("Review the current agent revision first.".into())}
                agent.approve_save_for(&self.d,p,Some(text(&msg["activity"])))?;
            }
            "status"=>return Ok(self.status()),
            "guideStatus"=>reply=utm::packages::skills::status(text(&msg["client"]))?,
            "guideRead"=>reply=utm::packages::skills::read(text(&msg["document"]))?,
            "guideChange"=>reply=utm::packages::skills::apply(text(&msg["client"]),text(&msg["action"]),text(&msg["review"]))?,
            "guideReveal"=>reveal_guide(text(&msg["client"]),text(&msg["review"]))?,
            "doctor"=>reply=utm::doctor::report(Some(&self.d.data)),
            "inspectLog"|"inspectReply"=>{
                reply=if op=="inspectLog"{utm::host::lifecycle(file()?)?}else{utm::workflow::report(&utm::catalog::read(file()?)?)?};
                reply["summary"]=utm::doctor::summary(&reply,true);
            }
            "monitor"=>{
                if msg["active"]==true {
                    self.project()?;
                    if !self.migration.is_empty(){return Err("Finish the migration before enabling automatic checks.".into())}
                }
                self.monitor.configure(msg,std::time::Instant::now())?;
            }
            "verifyAssets"=>{
                let file=self.project()?;
                let content=self.d.managed_path().and_then(Path::parent).ok_or("Open a project first.")?;
                let inventory=utm::assets::report(&self.d.data,content,"")?;
                self.d.editor.editor_check(file,content,&self.d.data,None)?;
                reply=json!({"projectMatched":true,"epicMcpVerified":true,"textureCount":list(&inventory["references"]).count(),"at":now()});
            }
            "connect"|"compile"=>{
                let result=self.editor_command(msg,op=="compile");
                self.monitor.manual(std::time::Instant::now(),result.as_ref().err().map(|e|utm::doctor::issue(&e.to_string())));
                self.checked=result.as_ref().ok().map(|_|std::time::Instant::now());
                self.editor=match &result {
                    Ok(report)=>json!({"at":now(),"action":op,"ok":true,"report":report}),
                    Err(error)=>json!({"at":now(),"action":op,"ok":false,"error":error.to_string(),"reason":utm::doctor::issue(&error.to_string())})
                };
                reply=result?;
            }
            "iconPick"|"placeholder"=>reply=self.images.stage(&self.d,selected,self.revision(),file_opt.as_deref(),op=="placeholder")?,
            "projectPreviews"=>{
                let path=self.project()?.to_path_buf();
                self.images.reload_previews(&path,&self.d,selected)?;
            }
            "iconKeep"=>self.images.keep(&self.d,selected,&self.revision())?,
            "iconClear"=>self.images.clear(&self.d,selected)?,
            "iconExport"=>self.images.export(&self.d,selected,&self.revision(),file()?)?,
            "iconImport"=>{
               let version=self.revision();let descriptor=self.project()?.to_path_buf();
               reply=self.images.import(&self.root,&descriptor,&mut self.d,selected,&version)?;
            }
            "import"=>self.d.import_settings(json!({}),text(&msg["asset"]))?,
            "close"=>{
                // A normal return from the review has an explicit, non-authorizing
                // receipt. Startup failures and broken pipes must stay failures.
                if self.migration=="review"{let _=self.handoff(false,true);}
                return Ok(json!({"close":true}));
            }
            _=>return Err("Unknown Studio action.".into())
        }
        if self.epoch==was.0&&self.d.revision!=was.1{
            self.d.record("desktop",op);
            self.copies.after_revision(&self.d,self.options.keep_draft);
            self.proposal=None;
            self.restore=None;
        }
        self.pending=false;
        if self.d.selected().is_none() && !(op=="create" && msg["kind"]=="focused") {
            self.d.selection=self.d.rows("").first().map(|r|r.0.clone()).unwrap_or_default();
        }
        Ok(reply)
    }
}

#[cfg(test)]
mod review_tests{
    use super::*;
    struct Scratch(PathBuf);
    impl Drop for Scratch {fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    fn fixture(name:&str)->Result<(Workspace,Scratch)>{
        let path=std::env::temp_dir().join(format!("utm-draft-test-{}-{name}-{}",std::process::id(),now()));
        fs::create_dir(&path)?;
        let mut model=Workspace::new(path.clone());model.initialize(&["--example".into()],||{})?;
        Ok((model,Scratch(path)))
    }
    fn do_op(w:&mut Workspace,mut op:Value,path:Option<PathBuf>)->Result<Value>{
        op["revision"]=json!(w.revision());
        w.command(&op,path,||{})
    }
    #[test]
    fn settings_keep_the_last_choice_and_remove_owned_temporary_data_on_failure()->Result<()>{
        let (mut w,root)=fixture("prefs")?;
        let target=root.0.join("studio.json");
        fs::create_dir(&target)?;
        let old=w.theme.clone();
        let set=json!({"op":"theme","value":"light"});
        assert!(do_op(&mut w,set.clone(),None).is_err());
        assert_eq!(w.theme,old);
        assert!(target.is_dir());
        assert!(!fs::read_dir(&root.0)?.flatten().any(|e|e.file_name().to_string_lossy().starts_with("settings-")));
        fs::remove_dir(&target)?;
        do_op(&mut w,set,None)?;
        assert_eq!(Workspace::new(root.0.clone()).theme,"light");
        Ok(())
    }
    #[test]
    fn batch_review_runs_private_checks_and_expires_after_another_window_edits_them()->Result<()>{
        let (mut w,dir)=fixture("saved-impact")?;
        let mut other=Workspace::new(dir.0.clone());
        other.initialize(&["--example".into()],||{})?;
        let before=w.d.data.clone();
        let cmd=json!({"op":"pricePlan","plan":{"ids":["expedition_pass"],"action":"set","amount":700}});
        let plan=do_op(&mut w,cmd.clone(),None)?;
        assert!(plan.get("checkImpact").is_none());
        let book=do_op(&mut other,json!({"op":"benchList"}),None)?;
        let saved=do_op(&mut other,json!({"op":"benchChange","change":"add","head":book["head"],
            "label":"First purchase","scenario":{"offerId":"expedition_pass","age":22,"delivery":"direct"}}),None)?;
        let apply=json!({"op":"applyBatch","reviewed":plan["revision"],"proposal":plan["proposal"]});
        assert!(do_op(&mut w,apply.clone(),None).is_err());
        assert_eq!(w.d.data,before);
        let plan=do_op(&mut w,cmd.clone(),None)?;
        let impact=&plan["checkImpact"];
        let apply=json!({"op":"applyBatch","reviewed":plan["revision"],"proposal":plan["proposal"]});
        assert_eq!(impact["projection"]["newlyAffected"],1);
        assert_eq!(impact["examples"][0]["price"],json!([750,700]));
        assert_eq!(impact["examples"][0]["fields"],json!(["price","simulatedVBucks"]));
        assert!(!impact.to_string().contains("age")&&!impact.to_string().contains("scenario"));
        assert_eq!(w.d.data,before);
        do_op(&mut other,json!({"op":"benchChange","change":"remove","index":0,"head":saved["head"]}),None)?;
        assert!(do_op(&mut w,apply,None).is_err());
        assert_eq!(w.d.data,before);
        Ok(())
    }
    #[test]
    fn portable_legacy_draft_roundtrips_no_path_authority()->Result<()>{
        let (mut w,dir)=fixture("portable")?;
        let path=dir.0.join("legacy.json");
        let mut old=w.d.data.clone();
        let mut config=old.as_object_mut().unwrap().remove("generatedModuleConfiguration").unwrap();
        config["autoBackup"]=json!(false);
        config["enableVerseWorkflowServer"]=json!(false);
        config["contentFolderPath"]=json!("../wrong");
        config["targetVerseFileName"]=json!("Shop_Extended.verse");
        old["config"]=config;
        // cleanManagedData in 4.6.1 exports schemaVersion 4 even before first Verse sync.
        assert_eq!(old["schemaVersion"],4);
        fs::write(&path,old.to_string())?;
        w.open(&path)?;
        assert_eq!(w.mode,"catalog");
        assert!(w.d.managed_path().is_none());
        assert_eq!(w.d.managed_filename(),"Shop_Extended.verse");
        assert!(w.d.preview()?.starts_with("# Shop_Extended.verse\n"));
        assert!(!w.options.can_compile());
        assert_eq!(w.options.view()["legacy"]["automaticBackup"],false);
        let saved=dir.0.join("re-export.json");
        do_op(&mut w,json!({"op":"export"}),Some(saved.clone()))?;
        let round=utm::catalog::read(&saved)?;
        let config=&utm::catalog::parse(&round)?["config"];
        assert_eq!(config["autoBackup"],false);
        assert_eq!(config["enableVerseWorkflowServer"],false);
        assert_eq!(config["targetVerseFileName"],"Shop_Extended.verse");
        assert!(config.get("contentFolderPath").is_none());
        assert_eq!(Draft::open(&saved)?.data,w.d.data);
        assert!(do_op(&mut w,json!({"op":"workflowSetting","enabled":true}),None).is_err());
        Ok(())
    }
    #[test]
    fn project_review_is_advisory_input_and_file_specific()->Result<()>{
        let (mut w,dir)=fixture("project-options")?;
        let project=dir.0.join("Ridge.uefnproject");
        let content=dir.0.join("Content");
        fs::create_dir_all(&content)?;
        fs::write(&project,b"{}")?;
        let target=content.join("managed_transactions.verse");
        let original=include_bytes!("../../tests/static.fixture");
        fs::write(&target,original)?;
        w.open(&project)?;
        do_op(&mut w,json!({"op":"workflowSetting","enabled":false}),None)?;
        let failure=w.editor_command(&json!({}),true).unwrap_err().to_string();
        assert!(failure.starts_with("Compile is off"));
        w.d.data["entitlements"][0]["description"]=json!("Spin at the casino.");
        let warn=|w:&mut Workspace|w.view()["validation"]["warnings"].as_array().unwrap().iter().find(|i|i["rule"]=="moderation_gambling").unwrap().clone();
        let a=warn(&mut w);
        do_op(&mut w,json!({"op":"reviewWarning","key":a["reviewKey"],"enabled":true}),None)?;
        assert_eq!(warn(&mut w)["reviewed"],true);
        assert!(do_op(&mut w,json!({"op":"reviewWarning","key":"price_bounds_and_step","enabled":true}),None).is_err());
        w.d.data["entitlements"][0]["description"]=json!("Another casino.");
        assert_eq!(warn(&mut w)["reviewed"],false);
        assert!(do_op(&mut w,json!({"op":"reviewWarning","key":a["reviewKey"],"enabled":true}),None).is_err());
        let mut reopened=Workspace::new(dir.0.clone());
        reopened.open(&project)?;
        assert!(!reopened.options.can_compile());
        reopened.d.data["entitlements"][0]["description"]=json!("Spin at the casino.");
        assert_eq!(warn(&mut reopened)["reviewed"],true);
        do_op(&mut reopened,json!({"op":"reviewWarning","key":a["reviewKey"],"enabled":false}),None)?;
        assert_eq!(warn(&mut reopened)["reviewed"],false);
        fs::write(content.join("Chapter2.verse"),std::str::from_utf8(original)?.replacen(utm::verse::DEFAULT_FILE,"Chapter2.verse",1))?;
        reopened.open_target(&project,Some("Chapter2.verse"))?;
        assert!(reopened.options.can_compile());
        assert_eq!(fs::read(&target)?,original);
        Ok(())
    }
    #[test]
    fn replaced_review_on_same_revision_cannot_apply_a_different_edit()->Result<()>{
        let (mut w,root)=fixture("superseded")?;
        let original=w.d.data.clone();
        let price=|n:u32|json!({"op":"pricePlan","plan":{"ids":["weekend"],"action":"set","amount":n}});
        let apply=|plan:&Value|json!({"op":"applyBatch","reviewed":plan["revision"],"proposal":plan["proposal"]});
        let first=do_op(&mut w,price(700),None)?;
        let other=do_op(&mut w,price(800),None)?;
        assert_eq!(first["revision"],other["revision"]);
        assert!(do_op(&mut w,apply(&first),None).is_err(),"An old confirmation applied a replacement preview");
        assert_eq!(w.d.data,original);
        assert!(!w.d.can_undo());
        let prospect=do_op(&mut w,price(800),None)?;
        assert_ne!(prospect["proposal"],other["proposal"]);
        assert!(do_op(&mut w,json!({"op":"applyBatch","reviewed":prospect["revision"]}),None).is_err());
        let file=root.0.join("import.json");
        do_op(&mut w,json!({"op":"export"}),Some(file.clone()))?;
        let mut input=utm::parse_fields(&fs::read_to_string(&file)?)?;
        input["entitlements"][0]["name"]=json!("Edited");
        fs::write(&file,input.to_string())?;
        let old=do_op(&mut w,price(850),None)?;
        let import=do_op(&mut w,json!({"op":"preset"}),Some(file.clone()))?;
        assert!(do_op(&mut w,apply(&old),None).is_err());
        let another=do_op(&mut w,json!({"op":"preset"}),Some(file))?;
        assert_ne!(another["proposal"],import["proposal"]);
        assert!(do_op(&mut w,json!({"op":"applyPreset","reviewed":import["revision"],"proposal":import["proposal"]}),None).is_err());
        assert_eq!(w.d.data,original);
        let plan=do_op(&mut w,price(750),None)?;
        do_op(&mut w,apply(&plan),None)?;
        assert_ne!(w.d.data,original);
        assert!(do_op(&mut w,apply(&plan),None).is_err());
        do_op(&mut w,json!({"op":"undo"}),None)?;
        assert_eq!(w.d.data,original);
        Ok(())
    }
    #[test]
    fn stale_dry_run_replay_and_new_branch() -> Result<()>{
        let(mut w,_root)=fixture("redo")?;
        let before=w.d.data.clone();
        let preview=json!({"op":"pricePlan","plan":{"ids":["expedition_pass","weekend"],"action":"adjust","amount":50}});
        let plan=do_op(&mut w,preview.clone(),None)?;
        assert_eq!(plan["modified"],2);
        assert_eq!(w.d.data,before);
        let apply=json!({"op":"applyBatch","reviewed":plan["revision"],"proposal":plan["proposal"]});
        w.d.transact(json!([{"op":"update","group":"entitlements","id":"expedition_pass","value":{"name":"New name"}}]))?;
        assert!(do_op(&mut w,apply,None).is_err());
        assert_eq!(w.d.data["entitlements"][0]["name"],"New name");
        let v=do_op(&mut w,preview.clone(),None)?;
        let apply=json!({"op":"applyBatch","reviewed":v["revision"],"proposal":v["proposal"]});
        do_op(&mut w,apply.clone(),None)?;
        assert!(do_op(&mut w,apply,None).is_err());
        let after=w.d.data.clone();
        do_op(&mut w,json!({"op":"undo"}),None)?;
        assert!(w.d.can_redo());
        do_op(&mut w,json!({"op":"redo"}),None)?;
        assert_eq!(w.d.data,after);
        do_op(&mut w,json!({"op":"undo"}),None)?;
        do_op(&mut w,json!({"op":"binding"}),None)?;
        assert!(!w.d.can_redo());
        Ok(())
    }
    #[test]
    fn recheck_the_last_editor_event_before_consuming_a_suggestion()->Result<()>{
        let(mut w,dir)=fixture("suggestion")?;
        w.root=dir.0.join("Local");
        fs::create_dir(&w.root)?;
        let log=dir.0.join("UnrealEditorFortnite/Saved/Logs/UnrealEditorFortnite.log");
        fs::create_dir_all(log.parent().unwrap())?;
        let first=dir.0.join("First.uefnproject");
        let second=dir.0.join("Second.uefnproject");
        let event=|p:&Path|format!("LogValkyrie: Successfully opened project: '{}'\n",display(p));
        do_op(&mut w,json!({"op":"binding"}),None)?;
        let rev=w.revision();
        let data=w.d.data.clone();
        for change in [event(&second),"LogValkyrie: Closing project".into(),"LogInit: Running DelayedAutoRegister Phase StartOfEnginePreInit".into()]{
            fs::write(&log,event(&first))?;
            do_op(&mut w,json!({"op":"detect"}),None)?;
            assert_eq!(w.suggestion.as_deref(),Some(first.as_path()));
            fs::write(&log,event(&first)+&change)?;
            let failure=do_op(&mut w,json!({"op":"useDetected","replaceAfterOpen":true}),None).unwrap_err().to_string();
            assert!(failure.contains("changed or closed"),"{failure}");
            assert!(w.suggestion.is_none());
            assert_eq!(w.revision(),rev);
            assert_eq!(w.d.data,data);
            assert!(w.d.can_undo());
        }
        fs::write(&log,event(&first))?;
        fs::write(&first,br#"{"title":"First","plugins":[{"name":"First","bIsRoot":true}]}"#)?;
        fs::create_dir(dir.0.join("Content"))?;
        do_op(&mut w,json!({"op":"detect"}),None)?;
        fs::write(&log,event(&first)+"LogTemp: Unrelated resource loaded.")?;
        do_op(&mut w,json!({"op":"useDetected","replaceAfterOpen":true}),None)?;
        assert!(w.d.bound_to(&first)?);
        assert_eq!(w.mode,"project");
        assert!(w.agent.is_none()&&w.checked.is_none());
        Ok(())
    }
    #[test]
    fn transfer_summary_is_a_frozen_projection_without_legacy_paths()->Result<()>{
        let(mut w,_dir)=fixture("carry")?;
        w.d.preferences=json!({"config":{"contentFolderPath":"private-original-home","generateStorefrontBinding":false,"autoBackup":false}});
        w.d.store_binding=true;
        w.begin_transfer("resumed");
        let view=w.view();
        let facts=&view["transfer"];
        assert_eq!(facts["displayedBinding"],false);
        assert_eq!(facts["savedBinding"],true);
        assert_eq!(facts["backup"],false);
        assert!(facts["offers"].as_u64().unwrap()>0);
        assert!(!view.to_string().contains("private-original-home"));
        w.d.store_binding=false;
        assert_eq!(&w.view()["transfer"],facts);
        w.replace(Draft::empty("Blank".into()),None,"catalog");
        assert!(w.view()["transfer"].is_null());
        Ok(())
    }
    #[test]
    fn failed_open_keeps_the_current_project_and_unexported_changes()->Result<()>{
        let(mut w,root)=fixture("broken-catalog")?;
        do_op(&mut w,json!({"op":"binding"}),None)?;
        let rev=w.revision();
        let copy=w.d.data.clone();
        let label=w.d.label.clone();
        let mut broken=copy.clone();
        broken["bundles"][0]["items"][0]=Value::Null;
        let path=root.0.join("broken.json");
        fs::write(&path,broken.to_string())?;
        let msg=do_op(&mut w,json!({"op":"open"}),Some(path)).unwrap_err().to_string();
        assert!(msg.contains("catalog.bundles[0].items[0]"),"{msg}");
        assert_eq!(w.d.data,copy);
        assert_eq!(w.d.label,label);
        assert_eq!(w.revision(),rev);
        assert!(w.d.can_undo());
        Ok(())
    }
    #[test]
    fn json_preset_and_patch_require_preview_and_preserve_target()->Result<()>{
        let(mut w,root)=fixture("patch")?;
        let catalog=root.0.join("catalog.json");
        let ops=root.0.join("operations.json");
        let before=w.d.data.clone();
        do_op(&mut w,json!({"op":"export"}),Some(catalog.clone()))?;
        assert!(do_op(&mut w,json!({"op":"export"}),Some(catalog.clone())).is_err());
        let mut input=utm::parse_fields(&fs::read_to_string(&catalog)?)?;
        input["entitlements"][0]["name"]=json!("Changed");
        input["config"]["targetVerseFileName"]=json!("../../Unrelated.verse");
        fs::write(&catalog,input.to_string())?;
        let result=do_op(&mut w,json!({"op":"preset"}),Some(catalog.clone()))?;
        assert_eq!(result["diff"]["modified"],1);
        assert_eq!(w.d.data,before);
        do_op(&mut w,json!({"op":"applyPreset","reviewed":result["revision"],"proposal":result["proposal"]}),None)?;
        assert_eq!(w.d.data["entitlements"][0]["name"],"Changed");
        assert!(w.d.managed_path().is_none());
        assert!(do_op(&mut w,json!({"op":"applyPreset","reviewed":result["revision"],"proposal":result["proposal"]}),None).is_err());
        do_op(&mut w,json!({"op":"undo"}),None)?;
        assert_eq!(w.d.data,before);
        let patch=json!([{"op":"update","id":"weekend","parentId":"expedition_pass","group":"alternateOffers","value":{"priceVBucks":650}}]);
        fs::write(&ops,patch.to_string())?;
        let plan=do_op(&mut w,json!({"op":"patchPlan"}),Some(ops.clone()))?;
        assert_eq!(plan["modified"],1);
        fs::write(&ops,"[]")?;
        assert_eq!(w.d.data,before);
        do_op(&mut w,json!({"op":"applyBatch","reviewed":plan["revision"],"proposal":plan["proposal"]}),None)?;
        assert_eq!(w.d.data["entitlements"][0]["alternateOffers"][0]["priceVBucks"],650);
        assert_eq!(w.d.data["entitlements"][0]["verseKey"],"expedition_pass");
        Ok(())
    }
    #[test]
    fn local_copies_survive_restart_are_reversible_and_isolated()->Result<()>{
        let(mut w,root)=fixture("local")?;
        let project=root.0.join("Offline.uefnproject");
        let content=root.0.join("Content");
        fs::create_dir_all(&content)?;
        fs::write(&project,b"{}")?;
        let managed=content.join("managed_transactions.verse");
        let original=include_bytes!("../../tests/static.fixture");
        fs::write(&managed,original)?;
        w.open(&project)?;
        assert!(do_op(&mut w,json!({"op":"localSave"}),None).is_err());
        let start=w.d.data.clone();
        let v=do_op(&mut w,json!({"op":"pricePlan","plan":{"ids":["kit","alt"],"action":"set","amount":700}}),None)?;
        do_op(&mut w,json!({"op":"applyBatch","reviewed":v["revision"],"proposal":v["proposal"]}),None)?;
        let modified=w.d.data.clone();
        assert!(!root.0.join("Drafts").exists());
        do_op(&mut w,json!({"op":"localSave"}),None)?;
        let first=w.copies.rows[0]["id"].clone();
        do_op(&mut w,json!({"op":"retainDraft","enabled":true}),None)?;
        do_op(&mut w,json!({"op":"binding"}),None)?;
        assert_eq!(w.view()["localDrafts"]["count"],2);
        assert_eq!(w.view()["localDrafts"]["saved"],true);
        drop(w);
        let mut next=Workspace::new(root.0.clone());
        next.open(&project)?;
        assert!(next.options.keep_draft&&!next.d.unsynced());
        let suggestion=next.view()["localDrafts"]["suggested"].clone();
        assert!(suggestion["id"].is_string()&&suggestion["time"].is_u64());
        assert_eq!(next.d.data,start);
        do_op(&mut next,json!({"op":"history"}),None)?;
        assert_eq!(next.copies.rows.len(),2);
        let before=next.revision();
        let proposal=do_op(&mut next,json!({"op":"localReview","key":first}),None)?;
        assert_eq!(proposal["canApply"],true);
        let request=json!({"op":"localRestore","key":first,"reviewed":before});
        assert_eq!(next.d.data,start);
        do_op(&mut next,request.clone(),None)?;
        assert_eq!(next.d.data,modified);
        assert!(next.view()["localDrafts"]["suggested"].is_null());
        assert!(do_op(&mut next,request.clone(),None).is_err());
        assert_eq!(next.view()["localDrafts"]["count"],3);
        do_op(&mut next,json!({"op":"undo"}),None)?;
        assert_eq!(next.d.data,start);
        assert_eq!(fs::read(&managed)?,original);
        do_op(&mut next,json!({"op":"localReview","key":first}),None)?;
        let rev=next.revision();
        fs::write(&managed,include_bytes!("../../tests/dynamic.fixture"))?;
        assert!(do_op(&mut next,json!({"op":"localRestore","key":first,"reviewed":rev}),None).is_err());
        next.open(&project)?;
        assert!(next.view()["localDrafts"]["suggested"].is_null());
        let v=do_op(&mut next,json!({"op":"localReview","key":first}),None)?;
        assert_eq!(v["canApply"],false);
        do_op(&mut next,json!({"op":"localOpen","key":first,"reviewed":v["revision"]}),None)?;
        assert!(next.d.managed_path().is_none()&&!next.d.unsynced());
        assert_eq!(next.d.data,modified);
        assert!(next.project().is_err());
        assert_eq!(fs::read(&managed)?,include_bytes!("../../tests/dynamic.fixture"));
        Ok(())
    }
    #[test]
    fn local_review_refuses_corruption_and_foreign_scope()->Result<()>{
        let(mut w,root)=fixture("draft-integrity")?;
        let project=root.0.join("Studio.uefnproject");
        let content=root.0.join("Content");
        fs::create_dir_all(&content)?;
        fs::write(&project,b"{}")?;
        let managed=content.join("managed_transactions.verse");
        fs::write(&managed,include_bytes!("../../tests/static.fixture"))?;
        w.open(&project)?;
        do_op(&mut w,json!({"op":"binding"}),None)?;
        do_op(&mut w,json!({"op":"localSave"}),None)?;
        let id=w.copies.rows[0]["id"].clone();
        let v=do_op(&mut w,json!({"op":"localReview","key":id}),None)?;
        let slot=fs::read_dir(root.0.join("Drafts"))?.next().unwrap()?.path();
        let file=fs::read_dir(&slot)?.next().unwrap()?.path();
        let old=fs::read(&file)?;
        fs::write(&file,b"{}")?;
        assert!(do_op(&mut w,json!({"op":"localRemove","key":id,"reviewed":v["revision"]}),None).is_err());
        assert_eq!(fs::read(&file)?,b"{}");
        do_op(&mut w,json!({"op":"localSave"}),None)?;
        assert_eq!(w.view()["localDrafts"]["unavailable"],1);
        assert_eq!(w.copies.rows.len(),1);
        assert!(do_op(&mut w,json!({"op":"localReview","key":"../Content"}),None).is_err());
        fs::write(&file,old)?;
        let v=do_op(&mut w,json!({"op":"localReview","key":id}),None)?;
        do_op(&mut w,json!({"op":"localRemove","key":id,"reviewed":v["revision"]}),None)?;
        assert!(!file.exists());
        let other=root.0.join("second");
        fs::create_dir_all(other.join("Content"))?;
        fs::copy(&managed,other.join("Content/managed_transactions.verse"))?;
        fs::copy(&project,other.join("Studio.uefnproject"))?;
        w.open(&other.join("Studio.uefnproject"))?;
        assert_eq!(w.view()["localDrafts"]["count"],0);
        Ok(())
    }
    #[test]
    fn source_diff_and_undo_redo_sync_journal()->Result<()>{
        let(mut w,root)=fixture("journal")?;
        let project=root.0.join("Private.uefnproject");
        let content=root.0.join("Content");
        fs::create_dir_all(content.join("Icons"))?;
        fs::write(&project,b"{}")?;
        let managed=content.join("managed_transactions.verse");
        let original=include_bytes!("../../tests/static.fixture");
        fs::write(&managed,original)?;
        fs::write(content.join("Icons/Pass.uasset"),b"disposable presence only")?;
        w.open(&project)?;
        let v=do_op(&mut w,json!({"op":"pricePlan","plan":{"ids":["kit","alt"],"action":"set","amount":700}}),None)?;
        do_op(&mut w,json!({"op":"applyBatch","reviewed":v["revision"],"proposal":v["proposal"]}),None)?;
        assert_eq!(fs::read(&managed)?,original);
        do_op(&mut w,json!({"op":"undo"}),None)?;
        assert!(!w.d.unsynced());
        do_op(&mut w,json!({"op":"redo"}),None)?;
        assert!(w.d.unsynced());
        let diff=w.d.review(false,true)?;
        assert_eq!(diff["modified"],2);
        assert_eq!(diff["actualFile"],true);
        do_op(&mut w,json!({"op":"retainDraft","enabled":true}),None)?;
        do_op(&mut w,json!({"op":"history"}),None)?;
        let before_sync=w.copies.rows[0]["id"].clone();
        do_op(&mut w,json!({"op":"sync"}),None)?;
        assert_eq!(w.copies.rows[0]["matches"],false);
        assert!(!w.d.can_redo());
        do_op(&mut w,json!({"op":"binding"}),None)?;
        assert_eq!(w.view()["localDrafts"]["saved"],true);
        do_op(&mut w,json!({"op":"localSave"}),None)?;
        assert_eq!(w.copies.rows.len(),3);
        let old=w.copies.rows.iter().find(|r|r["id"]==before_sync).unwrap();
        assert_eq!(old["matches"],false);
        assert_eq!(w.copies.rows.iter().filter(|r|r["matches"]==true).count(),2);
        do_op(&mut w,json!({"op":"undo"}),None)?;
        assert!(!w.d.unsynced());
        assert_eq!(w.d.review(false,true)?["modified"],0);
        assert_eq!(w.d.review(true,true)?["modified"],2);
        assert!(w.d.can_redo());
        let history=w.history()?;
        assert_eq!(history.as_array().unwrap().len(),1);
        let proof=do_op(&mut w,json!({"op":"recoveryReview","record":history[0]["id"]}),None)?;
        do_op(&mut w,json!({"op":"restore","reviewed":proof["revision"],"hash":proof["hash"]}),None)?;
        assert_eq!(fs::read(&managed)?,original);
        assert!(w.copies.rows.iter().any(|r|r["id"]==before_sync&&r["matches"]==true));
        do_op(&mut w,json!({"op":"binding"}),None)?;
        assert_eq!(w.view()["localDrafts"]["count"],4);
        assert_eq!(w.view()["localDrafts"]["saved"],true);
        do_op(&mut w,json!({"op":"undo"}),None)?;
        assert_eq!(fs::read(&managed)?,original);
        Ok(())
    }
    #[test]
    fn custom_target_reopen_and_recovery_refuse_tampering()->Result<()>{
        let (mut w,dir)=fixture("custom")?;
        let project=dir.0.join("Harbor.uefnproject");
        let content=dir.0.join("Plugins/Harbor/Content");
        fs::create_dir_all(content.join("Icons"))?;
        fs::write(&project,b"{}")?;
        fs::write(content.join("Icons/Pass.uasset"),b"fixture")?;
        let target=content.join("Crew_Store.verse");
        let original=include_str!("../../tests/static.fixture").replacen("# managed_transactions.verse","# Crew_Store.verse",1);
        fs::write(&target,original.as_bytes())?;
        w.open(&project)?;
        let version=w.revision();
        for name in ["../Other.verse","A.txt","CON.verse","Bad.verse.old"]{
            assert!(do_op(&mut w,json!({"op":"targetFile","target":name}),None).is_err());
            assert_eq!(w.revision(),version);
        }
        do_op(&mut w,json!({"op":"targetFile","target":"Crew_Store.verse"}),None)?;
        assert_eq!(w.d.preview()?,original);
        let mut w=Workspace::new(dir.0.clone());
        w.open(&project)?;
        assert_eq!(w.d.managed_filename(),"Crew_Store.verse");
        assert!(!w.d.first_source());
        let v=do_op(&mut w,json!({"op":"pricePlan","plan":{"ids":["pass"],"action":"set","amount":700}}),None)?;
        do_op(&mut w,json!({"op":"applyBatch","reviewed":v["revision"],"proposal":v["proposal"]}),None)?;
        assert!(do_op(&mut w,json!({"op":"targetFile","target":"Other.verse"}),None).is_err());
        do_op(&mut w,json!({"op":"sync"}),None)?;
        assert!(!content.join("managed_transactions.verse").exists());
        let synced=fs::read(&target)?;
        assert_ne!(synced,original.as_bytes());
        assert_eq!(w.d.preview()?.as_bytes(),&synced);
        let hist=w.history()?;
        let proof=do_op(&mut w,json!({"op":"recoveryReview","record":hist[0]["id"]}),None)?;
        assert_eq!(proof["exact"],true);
        let journal=dir.0.join("Recovery").join(text(&hist[0]["id"])).join("operations.json");
        let saved=fs::read(&journal)?;
        fs::write(&journal,b"{}")?;
        assert!(do_op(&mut w,json!({"op":"restore","reviewed":proof["revision"],"hash":proof["hash"]}),None).is_err());
        assert_eq!(fs::read(&target)?,synced);
        fs::write(journal,saved)?;
        let proof=do_op(&mut w,json!({"op":"recoveryReview","record":hist[0]["id"]}),None)?;
        do_op(&mut w,json!({"op":"restore","reviewed":proof["revision"],"hash":proof["hash"]}),None)?;
        assert_eq!(fs::read(&target)?,original.as_bytes());
        assert_eq!(w.d.managed_filename(),"Crew_Store.verse");
        Ok(())
    }
    #[test]
    fn legacy_file_review_rejects_changed_archive_and_revives_as_draft_only()->Result<()>{
        let (mut w,dir)=fixture("archive")?;
        let project=dir.0.join("Harbor.uefnproject");
        let content=dir.0.join("Content");
        fs::create_dir_all(&content)?;
        fs::write(&project,b"{}")?;
        let original=include_bytes!("../../tests/static.fixture");
        let target=content.join("managed_transactions.verse");
        fs::write(&target,original)?;
        w.open(&project)?;
        let value=do_op(&mut w,json!({"op":"pricePlan","plan":{"ids":["pass"],"action":"set","amount":350}}),None)?;
        do_op(&mut w,json!({"op":"applyBatch","reviewed":value["revision"],"proposal":value["proposal"]}),None)?;
        let earlier=w.d.data.clone();
        let file=dir.0.join("managed_transactions.verse.2026-12-29T01-23-45-000Z.123.0123abcd.bak");
        fs::write(&file,original)?;
        let compare=|w:&mut Workspace|do_op(w,json!({"op":"restoreFile"}),Some(file.clone()));
        let apply=|w:&mut Workspace,r:&Value,op:&str|do_op(w,json!({"op":op,"hash":r["hash"],"reviewed":r["revision"]}),None);
        let r=compare(&mut w)?;
        assert_eq!(r["exact"],false);
        assert_eq!(r["legacy"],true);
        assert!(apply(&mut w,&r,"restore").is_err());
        let r=compare(&mut w)?;
        fs::write(&file,b"changed")?;
        assert!(apply(&mut w,&r,"recoverDraft").is_err());
        assert_eq!(w.d.data,earlier);
        fs::write(&file,original)?;
        let r=compare(&mut w)?;
        apply(&mut w,&r,"recoverDraft")?;
        assert_ne!(w.d.data,earlier);
        assert!(apply(&mut w,&r,"recoverDraft").is_err());
        do_op(&mut w,json!({"op":"undo"}),None)?;
        assert_eq!(w.d.data,earlier);
        assert_eq!(fs::read(&file)?,original);
        assert_eq!(fs::read(&target)?,original);
        Ok(())
    }

}

