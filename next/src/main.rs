use utm::{catalog, edit, host, verse};
mod mcp;
mod compiler_cli;
mod command_help;
use utm::workflow;

use base64::{engine::general_purpose::STANDARD, Engine};
use catalog::{inspect, parse, read, rename, Result};
use serde_json::{json, Value};
use std::{env, fs, io::Write, path::Path};

fn migration(source: &Path, target: &Path, action: &str, prefs: Option<&String>) -> Result<Value> {
    let raw = read(source)?;
    if raw.len() > 16 << 20 {
        return Err("migration input exceeds 16 MiB".into());
    }
    let catalog = catalog::snapshot_input(&raw)?;
    let preferences = if let Some(path) = prefs {
        let bytes = read(Path::new(path))?;
        let p: Value = serde_json::from_str(std::str::from_utf8(&bytes)?.trim_start_matches('\u{feff}'))?;
        for key in p
            .as_object()
            .ok_or("expected project storage export")?
            .keys()
        {
            if !matches!(
                key.as_str(),
                "config"
                    | "dismissedWarnings"
                    | "entitlements"
                    | "bundles"
                    | "storefrontMembership"
                    | "offerDisplayGroups"
                    | "retiredVerseKeys"
            ) {
                return Err("unexpected preference key".into());
            }
        }
        p
    } else {
        Value::Null
    };
    let report = inspect(&catalog);
    let archive = json!({"format":"utm5.snapshot.1","catalog":catalog,"preferences":preferences,
                         "originalBase64":STANDARD.encode(raw)});
    let bytes = serde_json::to_vec(&archive)?;
    if bytes.len() as u64 > catalog::LIMIT {
        return Err("snapshot exceeds size limit".into());
    }
    let exists = match target.symlink_metadata() {
        Ok(meta) if meta.is_file() && meta.len() == bytes.len() as u64 && read(target)? == bytes => true,
        Ok(_) => return Err("destination differs; refusing overwrite or rollback".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Err(e.into()),
    };
    let status = match action {
        "plan" if !exists => "would-create",
        "apply" if !exists => {
            let mut options = fs::OpenOptions::new();
            options.create_new(true).write(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut out = options.open(target)?;
            out.write_all(&bytes)?;
            out.sync_all()?;
            drop(out);
            if read(target)? != bytes {
                return Err("snapshot verification failed. Keep the original and inspect the new file".into());
            }
            "created"
        }
        "rollback" if exists => {
            fs::remove_file(target)?;
            "removed"
        }
        "rollback" => "absent",
        "plan" | "apply" => "unchanged",
        _ => return Err("choose plan, apply or rollback".into()),
    };
    Ok(json!({"status":status,"bytes":bytes.len(),"screen":report}))
}

fn run(args: &[String]) -> Result<Value> {
    match args {
        #[cfg(all(feature="packages",windows))]
        [cmd,rest @ ..] if cmd=="private-setup"=>utm::packages::install::command(rest),
        #[cfg(feature="packages")]
        [cmd,action,client] if cmd=="skill"&&action=="inspect"=>utm::packages::skills::status(client),
        #[cfg(feature="packages")]
        [cmd,action,document] if cmd=="skill"&&action=="read"=>utm::packages::skills::read(document),
        #[cfg(feature="packages")]
        [cmd,action,client,flag,pin] if cmd=="skill"&&flag=="--review"=>utm::packages::skills::apply(client,action,pin),
        [cmd] if cmd=="doctor"=>Ok(utm::doctor::report(None)),
        [cmd,path] if cmd=="doctor"=>Ok(utm::doctor::report(Some(&utm::preset::input(&read(Path::new(path))?)?.data))),
        [cmd,first,second] if cmd=="diff"  => {
            let open=|path:&str|->Result<(Value,bool)>{
                let item=utm::preset::input(&read(Path::new(path))?)?;
                if item.data["schemaVersion"]!=4{return utm::preset::decode(&serde_json::to_vec(&item.data)?,&utm::preset::defaults());}
                Ok((item.data,item.binding))
            };
            let (a,ab)=open(first)?;let (b,bb)=open(second)?;
            utm::review::catalog(&a,ab,&b,bb)
        }
        [cmd,source,request] if cmd=="batch" => {
            let item=utm::preset::input(&read(Path::new(source))?)?;
            let v=item.data;
            let raw=read(Path::new(request))?;
            let args=serde_json::from_slice(raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&raw))?;
            let ops=utm::review::price_patch(&v,&args)?;
            utm::review::preview(&v,item.binding,&ops)
        }
        #[cfg(feature="packages")]
        [cmd,rest @ ..] if cmd=="update"=>utm::packages::command(rest),
        [cmd,action,source,suite,flag,patch] if cmd=="lab" && action=="check" && flag=="--patch" => {
            let doc=utm::preset::input(&read(Path::new(source))?)?;
            let raw=read(Path::new(suite))?;
            let checks:Value=serde_json::from_slice(raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&raw))?;
            let raw=read(Path::new(patch))?;
            let ops=utm::review::operations(&raw)?;
            utm::lab::projected(&doc.data,doc.binding,&checks,&ops)
        }
        [cmd,action,source] if cmd=="lab" => utm::lab::run(action,&utm::preset::input(&read(Path::new(source))?)?.data,&json!({})),
        [cmd,action,source,scenario] if cmd=="lab" => utm::lab::run(action,&utm::preset::input(&read(Path::new(source))?)?.data,&{let raw=read(Path::new(scenario))?;serde_json::from_slice(raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&raw))?}),
        [cmd,path,recovery] if cmd=="undo-initial"=>{
            let source=Path::new(path);
            if !source.symlink_metadata()?.is_file(){return Err("Expected regular managed source".into())}
            utm::sync::undo_initial(&source.canonicalize()?,Path::new(recovery))?;
            Ok(json!({"restored":"absent","retained":true}))
        },
        [cmd,path,expression] if cmd=="verify-texture"=>{
            let file=Path::new(path).canonicalize()?;
            let report=utm::host::discover(file.parent().ok_or("Missing root")?)?;
            let row=utm::edit::list(&report["projects"]).find(|p| Path::new(utm::edit::text(&p["project"]))==file).ok_or("Unknown project")?;
            utm::assets::editor_check(&file,Path::new(utm::edit::text(&row["content"])),&json!({"entitlements":[{"iconTexture":expression}]}),None)?;
            Ok(json!({"verified":true,"class":"Texture2D","expression":expression}))
        },
        [cmd,action,path,ops,backup] if cmd=="sync"=>utm::sync::command(action,Path::new(path),Path::new(ops),Path::new(backup)),
        #[cfg(target_os="linux")]
        [cmd,path,prefix,pid,log,expr] if cmd=="wine-verify-texture"=>{
            let file=Path::new(path).canonicalize()?;
            let report=utm::host::discover(file.parent().ok_or("Missing root")?)?;
            let row=utm::edit::list(&report["projects"]).find(|p|Path::new(utm::edit::text(&p["project"]))==file).ok_or("Unknown project")?;
            let mut link=utm::assets::EditorLink::default();
            link.bind_wine(&file,Path::new(prefix),pid.parse()?,Path::new(log),false)?;
            link.editor_check(&file,Path::new(utm::edit::text(&row["content"])),&json!({"entitlements":[{"iconTexture":expr}]}),None)?;
            Ok(json!({"host":"wine","verified":true,"class":"Texture2D","expression":expr,"projectWrites":false}))
        },
        #[cfg(target_os="linux")]
        [cmd,action,path,prefix,pid,log] if cmd=="wine-workflow" && matches!(action.as_str(),"status"|"compile")=>utm::wine::workflow(Path::new(path),Path::new(prefix),pid.parse()?,Path::new(log),action=="compile"),
        #[cfg(windows)]
        [cmd,action,path] if cmd=="workflow" && matches!(action.as_str(),"status"|"compile")=>utm::native::windows_workflow(Path::new(path),action=="compile"),
        #[cfg(feature="handoff")]
        [cmd,rest @ ..] if cmd=="handoff"=>utm::handoff::command(rest),
        [cmd,path,request] if cmd=="migration-preview"=>{
            let bytes=read(Path::new(path))?;
            let item=utm::preset::input(&bytes)?;
            let (v,file,binding)=(item.data,item.target.as_str(),item.binding);
            let args:Value=serde_json::from_slice(&read(Path::new(request))?)?;
            utm::adoption::preview(&v,binding,file,&args)
        },
        [cmd,path] if cmd=="migration-parity"=>Ok(utm::parity::check(&serde_json::from_slice(&read(Path::new(path))?)?)),
        [cmd,path,options @ ..] if cmd=="integration"||cmd=="generate"=>{
            let bytes=read(Path::new(path))?;
            let item=utm::preset::authoring(&bytes)?;
            let (mut file,mut binding)=(item.target.as_str(),item.binding);
            let mut options=options.iter();
            while let Some(flag)=options.next(){
                match flag.as_str(){
                    "--storefront-binding"=>binding=true,
                    "--no-storefront-binding"=>binding=false,
                    "--target"=>file=verse::validate_filename(options.next().ok_or("Choose a basename after --target.")?)?,
                    _=>return Err("Choose --target NAME.verse or --storefront-binding.".into())
                }
            }
            let data=item.data;
            if cmd=="generate"{verse::generate_for(&data,binding,file)}else{verse::integration_for(&data,binding,file)}
        }
        [cmd,path] if cmd=="editor-log"=>host::lifecycle(Path::new(path)),
        [cmd,local,reported] if cmd=="preflight"=>host::Host::Native.preflight(Path::new(local),reported),
        [cmd,local,reported,prefix] if cmd=="preflight"=>host::Host::Wine(Path::new(prefix)).preflight(Path::new(local),reported),
        [cmd] if cmd=="templates"=>utm::templates::definitions(),
        [cmd,path,request] if cmd=="template-preview"=>{let doc=utm::preset::authoring(&read(Path::new(path))?)?;utm::templates::call(&doc.data,doc.binding,&serde_json::from_slice(&read(Path::new(request))?)?)},
        [cmd] if cmd == "version" => Ok(json!({"version":env!("CARGO_PKG_VERSION")})),
        [cmd,path] if cmd == "compile-report" => workflow::report(&read(Path::new(path))?),
        [cmd,path] if cmd == "discover" => host::discover(Path::new(path)),
        [cmd,path,option,target] if cmd=="discover" && option=="--target"=>host::discover_for(Path::new(path),target),
        [cmd,prefix,path] if cmd == "wine-path" => host::wine(Path::new(prefix),path),
        [cmd,path] if cmd == "validate" => Ok(edit::validate(&utm::preset::input(&read(Path::new(path))?)?.data)),
        [cmd,path] if cmd == "verse-preview" => verse::preview(&utm::preset::authoring(&read(Path::new(path))?)?.data),
        [cmd,path,op] if cmd == "repair-preview" => {
            let input=utm::preset::input(&read(Path::new(path))?)?;
            let original=input.data;
            let mut result=edit::repair(original.clone(),&serde_json::from_slice(&read(Path::new(op))?)?)?;
            result["review"]=utm::review::catalog(&original,input.binding,&result["catalog"],input.binding)?;
            Ok(result)
        },
        [cmd,path,ops] if cmd == "patch" => utm::review::patch(&utm::preset::input(&read(Path::new(path))?)?.data,&serde_json::from_slice(&read(Path::new(ops))?)?),
        [cmd,path] if cmd == "inspect" => Ok(inspect(&parse(&read(Path::new(path))?)?)),
        [cmd,path] if cmd == "export" => parse(&read(Path::new(path))?),
        [cmd,path,id,name] if cmd == "rename" => rename(parse(&read(Path::new(path))?)?,id,name),
        [cmd,action,path,out,rest @ ..] if cmd == "migrate" && rest.len() <= 1 =>
            migration(Path::new(path),Path::new(out),action,rest.first()),
        _ => Err("Unknown command or missing arguments. Run utm help [COMMAND] or utm help --json.".into())
    }
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let result = match args.as_slice() {
        [] => command_help::run(&args),
        [cmd, ..] if matches!(cmd.as_str(),"help"|"--help"|"-h") => command_help::run(&args),
        [_,flag] if flag=="--help" => command_help::run(&args),
        [_,flag,format] if flag=="--help"&&format=="--json"=>command_help::run(&args),
        [cmd] if cmd=="--version" => {println!("utm {}",env!("CARGO_PKG_VERSION"));Ok(())},
        [cmd, rest @ ..] if cmd == "verse-compile" => compiler_cli::run(rest),
        [cmd, action, _, _, extra @ .., flag] if cmd=="lab" && action=="check" && flag=="--fail-on-change" && matches!(extra.len(),0|2) => {
            run(&args[..args.len()-1]).map(|report| {
                println!("{report}");
                if report["ok"]!=true {std::process::exit(1);}
            })
        }
        [cmd, path] if cmd == "mcp" => mcp::serve(Path::new(path), None),
        [cmd, path, flag, out] if cmd == "mcp" && flag == "--export" => {
            mcp::serve(Path::new(path), Some(Path::new(out)))
        }
        _ => run(&args).map(|v| println!("{v}")),
    };
    if let Err(e) = result {
        eprintln!("{}", json!({"error":e.to_string()}));
        std::process::exit(2);
    }
}
