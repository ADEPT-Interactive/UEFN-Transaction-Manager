#![cfg_attr(windows, windows_subsystem = "windows")]
mod catalog;
mod bench;
mod monitor;
#[cfg(all(target_os="linux",feature="acceptance"))]
mod capture;
mod dialogs;
mod incoming;
mod media;
mod workspace;
mod recovery;
mod project_options;
mod work_copies;
#[cfg(windows)]
mod startup;

use std::{path::PathBuf,sync::mpsc};
use tao::{
    dpi::LogicalSize,
    event::{Event,WindowEvent},
    event_loop::{ControlFlow,EventLoopBuilder,EventLoopProxy},
    window::{Theme,WindowBuilder}
};
use utm_desktop::utm::{self,catalog::Result,edit::text,json,Value};
use workspace::Workspace;
use wry::{WebContext,WebViewBuilder};

enum Ui {
    Input(String),Output(Value),Exit,
    Drag(bool),Dropped(Vec<PathBuf>),
    #[cfg(feature="acceptance")]
    Captured(String,bool),
}
enum Job {Request(Value,Option<PathBuf>),Agent,Observed(monitor::Completion)}

fn worker(root:PathBuf,inbox:mpsc::Receiver<Job>,jobs:mpsc::Sender<Job>,ui:EventLoopProxy<Ui>) {
    let mut model=Workspace::new(root);
    let wake=||{let tx=jobs.clone();move ||{let _=tx.send(Job::Agent);}};
    let args=std::env::args().skip(1).collect::<Vec<_>>();
    let initial=model.initialize(&args,wake()).err().map(|e|e.to_string());
    if initial.is_some() && matches!(args.get(1).map(String::as_str),Some("--review-handoff"|"--resume-handoff")){
        let _=ui.send_event(Ui::Exit);return
    }
    let mut observing=false;
    while let Ok(job)=inbox.recv(){
        let payload=match job {
            Job::Observed(done)=>{
                observing=false;
                let changed=model.observe(done);
                model.observation(changed)
            }
            Job::Request(msg,_) if msg["op"]=="watchTick"=>{
                if !observing {
                    if let Some(probe)=model.begin_observation(&msg){
                        let tx=jobs.clone();
                        observing=true;
                        std::thread::spawn(move||{let _=tx.send(Job::Observed(probe.run()));});
                    }
                }
                model.observation(false)
            }
            Job::Agent=>{
                if model.pump(){json!({"op":"agentChange","state":model.view()})}
                else {json!({"op":"status","value":model.status()})}
            }
            Job::Request(msg,file)=>{
                let op=text(&msg["op"]);
                let result=model.command(&msg,file,wake());
                if op=="close" && result.is_ok(){let _=ui.send_event(Ui::Exit);return}
                if matches!(op,"pending"|"presented"|"iconDiscard"|"benchDismiss"|"forgetEvidence")&&result.is_ok(){continue}
                let mut data=json!({"op":op,"seq":msg["seq"]});
                if !matches!(op,"status"|"presented"|"pending"|"lint"){
                    data["state"]=model.view();
                }
                match result{
                    Ok(value)=>data["value"]=value,
                    Err(e)=>data["error"]=json!(e.to_string()),
                }
                if op=="ready"{
                    data["opening"]=msg["opening"].clone();
                    if let Some(e)=initial.as_ref(){data["error"]=json!(e);}
                }
                data
            }
        };
        if ui.send_event(Ui::Output(payload)).is_err(){break;}
    }
}
fn document()->String {
    use base64::{engine::general_purpose::STANDARD,Engine};
    let mut doc = include_str!("index.html").replace("/*STYLES*/",include_str!("style.css"))
        .replace("/*DESIGN*/",concat!(include_str!("design.css"),"\n",include_str!("checks.css"),"\n",include_str!("regions.css")))
        .replace("/*LAB_STYLE*/",concat!(include_str!("lab.css"),"\n",include_str!("saved.css"),"\n",include_str!("matrix.css")))
        .replace("/*REVIEW_STYLE*/",include_str!("review.css"))
        .replace("/*REVIEW*/",include_str!("review.js"))
        .replace("/*DEV_STYLE*/",concat!(include_str!("development.css"),"\n",include_str!("guides.css")))
        .replace("/*ARTWORK*/",include_str!("artwork.js"))
        .replace("/*ARTWORK_STYLE*/",include_str!("artwork.css"))
        .replace("/*DEV*/",concat!(include_str!("development.js"),"\n",include_str!("recovery.js"),"\n",include_str!("guides.js")))
        .replace("/*LAB*/",concat!(include_str!("lab.js"),"\n",include_str!("saved.js"),"\n",include_str!("matrix.js")))
        .replace("/*ART*/",include_str!("art.js"))
        .replace("/*UTM_MARK*/",&STANDARD.encode(include_bytes!("../../brand/utm-mark.svg")))
        .replace("/*APP*/",include_str!("app.js"))
        .replace("/*PREFS*/",include_str!("preferences.js"))
        .replace("/*PREFS_STYLE*/",include_str!("preferences.css"))
        .replace("/*NAV*/",include_str!("navigation.js"))
        .replace("/*NAV_STYLE*/",include_str!("navigation.css"))
        .replace("/*INSPECTOR*/",concat!(include_str!("inspector.js"),"\n",include_str!("regions.js"),"\n",include_str!("composer.js")))
        .replace("/*OFFER_TEMPLATES*/[]",utm::templates::DEFINITIONS)
        .replace("/*COMPOSER_STYLE*/",include_str!("composer.css"))
        .replace("/*PAGES*/",concat!(include_str!("pages.js"),"\n",include_str!("checks.js")))
        .replace("/*REFERENCE*/",include_str!("reference.js"));
    #[cfg(feature="acceptance")]{
        doc=doc.replace("/*TEST*/",include_str!("acceptance.js"));
    }
    doc.push('\n');
    doc
}
fn main() {
    if let Err(error)=run() {startup_failure(&error.to_string())}
}
fn startup_failure(error:&str)->!{
        let message=format!("UEFN Transaction Manager could not start.\n\n{error}\n\nCheck that your system WebView runtime and user data directory are available.");
        #[cfg(windows)] {
            use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW,MB_ICONERROR,MB_OK};
            let wide=message.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
            unsafe {MessageBoxW(std::ptr::null_mut(),wide.as_ptr(),windows_sys::w!("UEFN Transaction Manager"),MB_OK|MB_ICONERROR);}
        }
        eprintln!("{message}");
        std::process::exit(1);
}
fn run()->Result<()> {
    let root=workspace::private_root()?;
    let events=EventLoopBuilder::<Ui>::with_user_event().build();
    let p=events.create_proxy();
    let (tx,rx)=mpsc::channel();
    let sender=tx.clone();
    let state_root=root.clone();
    std::thread::Builder::new().name("utm-workspace".into()).spawn(move||worker(state_root,rx,sender,p))?;
    let monitor=events.primary_monitor();
    let size=monitor.map(|m|m.size().to_logical::<f64>(m.scale_factor())).unwrap_or(LogicalSize::new(1460.,960.));
    let width=(size.width-80.).clamp(680.,1456.);
    let height=(size.height-106.).clamp(510.,924.);
    #[cfg(feature="acceptance")]
    let (width,height)=match std::env::var("UTM_STUDIO_TEST").as_deref(){
        Ok(t) if t.ends_with("compact")=>(708.,609.),
        Ok(t) if t.ends_with("medium")=>(1092.,729.),
        _=>(width,height)
    };
    let win=WindowBuilder::new()
        .with_title("UEFN Transaction Manager")
        .with_inner_size(LogicalSize::new(width,height))
        .with_min_inner_size(LogicalSize::new(620.,480.))
        .with_visible(false)
        .with_background_color((8,18,30,255)).with_theme(Some(Theme::Dark))
        .build(&events)?;
    #[cfg(windows)]{
        use tao::{platform::windows::{IconExtWindows,WindowExtWindows},window::Icon};
        win.set_window_icon(Icon::from_resource(101,None).ok());
        win.set_taskbar_icon(Icon::from_resource(101,Some(tao::dpi::PhysicalSize::new(48,48))).ok());
    }
    #[cfg(target_os="linux")]
    win.set_window_icon(Some(media::app_icon()?));
    let drag=events.create_proxy();
    let input=events.create_proxy();
    let mut context=WebContext::new(Some(root.join("Runtime")));
    #[cfg(feature="acceptance")] let testlog=root.join("trace.txt");
    let html=document();
    #[cfg(all(windows,feature="acceptance"))]
    let html=match std::env::var("UTM_STUDIO_TEST").as_deref(){
        Ok("startupblank"|"startupdead")=>"<html><body></body></html>".into(),
        _=>html,
    };
    #[cfg(windows)]
    let navigation=startup::Navigation::default();
    #[cfg(windows)]
    let loading={navigation.expect(&html);navigation.clone()};
    #[cfg(not(windows))]
    let loading=std::cell::Cell::new(true);
    let builder=WebViewBuilder::new_with_web_context(&mut context)
        .with_html(html)
        .with_devtools(false).with_general_autofill_enabled(false)
        .with_background_color((8,18,30,255))
        .with_ipc_handler(move|request| {
            let body=request.into_body();
            if body.len()<=8*1024*1024{let _=input.send_event(Ui::Input(body));}
        })
        .with_navigation_handler(move|url|{
            #[cfg(feature="acceptance")] {
               use std::io::Write;
               if let Ok(mut f)=std::fs::OpenOptions::new().create(true).append(true).open(&testlog){let _=writeln!(f,"nav {}",url.chars().take(38).collect::<String>());}
            }
            #[cfg(windows)]
            {loading.allows(&url)}
            #[cfg(not(windows))]
            {url=="about:blank" || (loading.replace(false) && url.starts_with("data:text/html;charset=utf-8;base64,"))}
        })
        .with_new_window_req_handler(|_,_|wry::NewWindowResponse::Deny)
        .with_download_started_handler(|_,_|false)
        .with_drag_drop_handler(move|event|{
            use wry::DragDropEvent::*;
            let action=match event{
                Enter{..}=>Ui::Drag(true),
                Leave=>Ui::Drag(false),
                Drop{paths,..}=>Ui::Dropped(paths),
                _=>return true
            };
            let _=drag.send_event(action);
            true
        });
    #[cfg(feature="acceptance")]
    let builder=acceptance_view(builder).with_initialization_script(r#"window.addEventListener('error',e=>window.ipc.postMessage(JSON.stringify({op:"error "+e.message+" @ "+e.lineno})));window.addEventListener('DOMContentLoaded',()=>window.ipc.postMessage(JSON.stringify({op:"dom "+document.title})));window.addEventListener('securitypolicyviolation',e=>window.ipc.postMessage(JSON.stringify({op:"csp "+e.violatedDirective})))"#);
    #[cfg(windows)]
    let view={
        use wry::WebViewBuilderExtWindows;
        builder.with_browser_accelerator_keys(false).with_default_context_menus(false).build(&win)?
    };
    #[cfg(target_os="linux")]
    let view={
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        builder.build_gtk(win.default_vbox().ok_or("Missing GTK container")?)?
    };
    #[cfg(feature="acceptance")]
    let tests=std::env::var("UTM_STUDIO_TEST").ok();
    #[cfg(feature="acceptance")]
    let trace={let root=root.clone();let tests=tests.clone();move|s:&str|{
        if tests.is_some(){
            use std::io::Write;
            if let Ok(mut file)=std::fs::OpenOptions::new().append(true).create(true).open(root.join("trace.txt")) {
                let _=writeln!(file,"{s}");
            }
        }
    }};
    #[cfg(feature="acceptance")] trace("built");
    #[cfg(feature="acceptance")]
    let capture_proxy=events.create_proxy();
    #[cfg(target_os="linux")]
    let platform={
        use gtk::prelude::ObjectExt;
        let display=gtk::gdk::Display::default().map(|d|d.type_().name().to_string()).unwrap_or_default();
        json!({"backend":display,"gtk":format!("{}.{}.{}",gtk::major_version(),gtk::minor_version(),gtk::micro_version()),"engine":wry::webview_version().ok()})
    };
    #[cfg(windows)]
    let platform=json!({"backend":"win32","engine":wry::webview_version().ok()});
    let mut visible=false;
    let mut current_revision=String::new();
    let mut reviewing=false;
    let mut incoming=incoming::Incoming::default();
    #[cfg(feature="acceptance")]
    let injected=events.create_proxy();
    let mut title=String::new();
    let mut theme=String::new();
    let mut zoom=0u64;
    #[cfg(windows)]
    let mut startup=startup::Deadlines::new(std::time::Instant::now());
    #[cfg(all(windows,feature="acceptance"))]
    let mut injected_drop=false;
    events.run(move|event,_,flow|{
        *flow=ControlFlow::Wait;
        #[cfg(windows)]
        if !visible {
            if let Some(step)=startup.poll(std::time::Instant::now()){
                #[cfg(feature="acceptance")] trace(&format!("startup {step:?}"));
                match step{
                    startup::Step::Ping=>{
                        let _=view.evaluate_script("if (typeof announceStudio === 'function') announceStudio()");
                    }
                    startup::Step::Reload=>{
                        let html=document().replace("/*OPENING*/0","1");
                        #[cfg(feature="acceptance")]
                        let html=if tests.as_deref()==Some("startupdead"){"<html></html>".into()}else{html};
                        navigation.expect(&html);
                        let _=view.load_html(&html);
                    }
                    startup::Step::Explain=>{
                        startup_failure("The local interface did not respond after a retry. Close other UTM windows, wait a moment and try again. If this continues, repair Microsoft Edge WebView2 in Windows Settings. Keep your local drafts in place.")
                    }
                }
            }
            if let Some(t)=startup.wake(){*flow=ControlFlow::WaitUntil(t);}
        }
        let send=|value:&Value|{
            // The object is parsed as JSON even for keys such as "__proto__".
            let script=format!("window.receive(JSON.parse({}))",json!(value.to_string()));
            let _=view.evaluate_script(&script);
        };
        match event{
            Event::WindowEvent{event:WindowEvent::CloseRequested,..}=>{
                if visible {send(&json!({"op":"closing"}));}
                else {*flow=ControlFlow::Exit;}
            }
            Event::UserEvent(Ui::Exit)=>*flow=ControlFlow::Exit,
            Event::UserEvent(Ui::Drag(enter))=>{
                if visible&&!reviewing{ send(&json!({"op":"drag","value":enter})); }
            }
            Event::UserEvent(Ui::Dropped(paths))=>{
                if visible&&!reviewing&&!current_revision.is_empty(){
                    match incoming.present(paths,&current_revision){
                        Ok(info)=>send(&info),
                        Err(e)=>send(&json!({"op":"incoming","error":e.to_string()})),
                    }
                }
            }
            #[cfg(feature="acceptance")]
            Event::UserEvent(Ui::Captured(label,ok))=>{
                let _=view.evaluate_script(&format!("window.captureDone({},{ok})",json!(label)));
            }
            Event::UserEvent(Ui::Output(mut value))=>{
                #[cfg(windows)]
                if value["op"]=="ready"&&(visible||value["opening"]!=startup.attempt){return}
                if value["state"].is_object(){
                    let preferred=value["state"]["appearance"]["zoom"].as_u64().unwrap_or(100);
                    #[cfg(all(feature="acceptance",windows))]
                    let preferred=if tests.as_deref().is_some_and(|s|s.starts_with("film")){200}else{preferred};
                    if preferred!=zoom {
                        let factor=preferred as f64/100.;
                        if view.zoom(factor).is_ok(){
                            zoom=preferred;
                            let current=win.inner_size().to_logical::<f64>(win.scale_factor());
                            let min=LogicalSize::new(620.*factor.max(1.),480.*factor.max(1.));
                            win.set_min_inner_size(Some(min));
                            if !win.is_maximized()&&(current.width<min.width||current.height<min.height){
                                win.set_inner_size(LogicalSize::new(current.width.max(min.width),current.height.max(min.height)));
                            }
                        }
                    }
                    let rev=text(&value["state"]["revision"]);
                    if current_revision!=rev{incoming.clear();current_revision=rev.to_owned();}
                    reviewing=value["state"]["migration"]=="review";
                    value["state"]["runtime"]=platform.clone();
                    value["state"]["runtime"]["scale"]=json!(win.scale_factor());
                    value["state"]["runtime"]["zoom"]=json!(zoom);
                }
                if let Some(state)=value["state"].as_object(){
                    let label=state.get("label").and_then(Value::as_str).unwrap_or("Catalog");
                    let new=if value["state"]["mode"]=="home"{"UEFN Transaction Manager".into()}else{format!("{}{}  ·  UEFN Transaction Manager",if value["state"]["changed"]==true{"•  "}else{""},label)};
                    if title!=new {win.set_title(&new);title=new;}
                    let mode=text(&value["state"]["theme"]);
                    if mode!=theme {
                        win.set_theme(match mode{"light"=>Some(Theme::Light),"dark"=>Some(Theme::Dark),_=>None});
                        theme=mode.into();
                    }
                }
                #[cfg(feature="acceptance")] trace(&format!("out {}",text(&value["op"])));
                send(&value);
            }
            Event::UserEvent(Ui::Input(raw))=>{
                let Ok(msg)=utm::parse_fields(&raw) else{return};
                if !msg.is_object(){return}
                let op=text(&msg["op"]);
                #[cfg(feature="acceptance")] trace(op);
                #[cfg(feature="acceptance")] if op.starts_with("error ") || op.starts_with("dom ") || op.starts_with("csp "){return;}
                #[cfg(windows)]
                if op=="ready" || op=="presented" {
                    // The user viewing generated Verse is a separate migration
                    // receipt, permitted only after the window is presented.
                    if op=="presented" && msg["verse"]==true {
                        if !visible {return}
                    }else if visible||msg["opening"]!=startup.attempt{return}
                }
                #[cfg(all(windows,feature="acceptance"))]
                if !injected_drop && matches!((tests.as_deref(),op),(Some("startupmiss"),"ready")|(Some("startupack"),"presented")){
                    injected_drop=true;
                    trace("startup dropped");
                    return
                }
                if op=="presented" && !visible{
                    #[cfg(windows)]
                    startup.done();
                    visible=true;
                    win.set_visible(true);
                    #[cfg(all(feature="acceptance",windows))]
                    if tests.as_deref().is_some_and(|s|s.starts_with("film")){
                        // Full-resolution local campaign frames without changing the user's desktop DPI.
                        win.set_inner_size(LogicalSize::new(2912.,1848.));
                    }
                    #[cfg(feature="acceptance")]
                    if let Some(s)=&tests{let _=view.evaluate_script(&format!("runChecks({},{})",json!(s),json!(std::env::var("UTM_TEST_MANIFEST_SHA").ok())));}
                }
                #[cfg(feature="acceptance")]
                if tests.is_some() && op=="test"{
                    use std::io::Write;
                    if let Ok(mut file)=std::fs::OpenOptions::new().append(true).create(true).open(root.join("acceptance.jsonl")){
                        let _=file.write_all(format!("{}\n",msg["data"]).as_bytes());
                    }
                    #[cfg(target_os="linux")]
                    if msg["data"]["capture"]==true {
                        capture::snapshot(&view,&root,text(&msg["data"]["label"]),capture_proxy.clone());
                    }
                    #[cfg(windows)]
                    if msg["data"]["capture"]==true {
                        // The capture harness acknowledges the on-disk frame before the next interaction.
                        let done=capture_proxy.clone();
                        let label=text(&msg["data"]["label"]).to_owned();
                        let ack=root.join("capture.ack");
                        let sequence=msg["data"]["sequence"].as_u64().unwrap_or_default().to_string();
                        std::thread::spawn(move||{
                            for _ in 0..240{
                                if std::fs::read_to_string(&ack).as_deref().ok()==Some(sequence.as_str()){
                                    let _=done.send_event(Ui::Captured(label,true));return
                                }
                                std::thread::sleep(std::time::Duration::from_millis(35));
                            }
                            let _=done.send_event(Ui::Captured(label,false));
                        });
                    }
                    if std::env::var("UTM_TEST_EXIT").as_deref()==Ok("1") &&
                        (msg["data"]["done"]==true||msg["data"]["error"].is_string()){
                         *flow=ControlFlow::Exit;
                    }
                    return;
                }
                if op=="cancelDrop" {incoming.clear();return;}
                #[cfg(feature="acceptance")]
                if op=="simulateDrop"&&tests.as_deref().is_some_and(|m|m.starts_with("incoming")){
                    let name=match text(&msg["file"]){
                        "image"=>"artwork.png","patch"=>"prices.json","legacy"=>"legacy-preset.json","oldFill"=>"old-fill.json","invalid"=>"broken.json","project"=>"PineRidge.uefnproject",
                        "log"=>"replay.log","forbidden"=>"not-opened.exe",_=>return
                    };
                    let file=if name.ends_with(".uefnproject"){root.parent().unwrap().join("Pine Ridge").join(name)}else{root.join(name)};
                    let _=injected.send_event(Ui::Dropped(vec![file]));return
                }
                let mut path=None;
                if let Some(ticket)=msg.get("ticket"){
                    match incoming.accept(text(ticket),text(&msg["revision"]),op){
                        Ok(p)=>path=Some(p),
                        Err(error)=>{send(&json!({"op":op,"seq":msg["seq"],"error":error.to_string()}));return}
                    }
                }
                #[cfg(feature="acceptance")]
                if tests.as_ref().is_some_and(|t| t.starts_with("developer")||t.starts_with("artwork")||t.starts_with("drafts")){
                    let file=match op{"iconPick"=>Some("artwork.png"),"iconExport"=>Some("reviewed.png"),"inspectLog"=>Some("replay.log"),"inspectReply"=>Some("failure.bin"),_=>None};
                    if let Some(f)=file.filter(|_|path.is_none()) {path=Some(root.join(f));}
                    if matches!(op,"connect"|"compile"|"import"|"iconImport"|"sync"|"verifyAssets") {
                         send(&json!({"op":op,"seq":msg["seq"],"error":"Offline acceptance forbids editor actions."}));return;
                    }
                }
                #[cfg(feature="acceptance")]
                if matches!(op,"benchOpen"|"benchExport")&&tests.as_deref().is_some_and(|m|m.starts_with("saved") || m=="filmchecks"){
                    path=Some(root.join("checkout-checks.json"));
                }
                #[cfg(feature="acceptance")]
                if op=="packageInspect"&&tests.as_deref().is_some_and(|m|m.starts_with("settings")){
                    path=Some(root.join("fixture/UTM-RELEASE.json"));
                }
                if let Some(spec)=dialogs::chooser(op).filter(|_|path.is_none()){
                    path=dialogs::choose(&win,spec);
                    if path.is_none(){send(&json!({"op":op,"seq":msg["seq"],"cancelled":true}));return}
                }
                let _=tx.send(Job::Request(msg,path));
            }
            _=>{}
        }
    });
}

// Hosted Windows jobs can have high-integrity tokens. WebView2 ignores
// environment overrides there. Request only the specific display emulation
// needed by the test through the supported per-WebView options. Neither this
// function nor the flag strings are present in a customer build.
#[cfg(feature="acceptance")]
fn acceptance_view<'a>(builder: WebViewBuilder<'a>) -> WebViewBuilder<'a> {
    #[cfg(windows)]
    {
        use wry::WebViewBuilderExtWindows;
        let args = match std::env::var("UTM_STUDIO_TEST").as_deref() {
            Ok("accesscontrast" | "accesscontrastcompact") =>
                "--force-high-contrast --force-prefers-reduced-motion",
            Ok("accessscale") => "--force-device-scale-factor=1.5",
            _ => return builder,
        };
        return builder.with_additional_browser_args(args);
    }
    #[cfg(not(windows))]
    builder
}
