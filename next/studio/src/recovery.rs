//! Recovery is scoped to a selected source. 4.x archives are read-only.
//! Exact rollback is available only with a native journal for this exact path.
use sha2::{Digest,Sha256};
use std::{fs,path::{Path,PathBuf}};
use utm_desktop::{model::Draft,utm::{self,catalog::{self,Result},edit::{list,text},json,Value}};

fn digest(bytes:&[u8])->String{format!("{:x}",Sha256::digest(bytes))}
fn file_name(p:&Path)->Result<&str>{p.file_name().and_then(|s|s.to_str()).ok_or_else(||"Missing backup filename.".into())}
fn regular_file(p:&Path)->Result<Vec<u8>>{
    if !p.symlink_metadata()?.is_file(){return Err("Select a regular backup file.".into())}
    catalog::read(p)
}

/// Match 4.6.1 shared/projectBackups.ts without inferring ownership from
/// arbitrary user files. In particular do not search a home directory.
fn legacy_scope(project:&Path)->String{
    let raw=project.to_string_lossy();
    let id=if let Some(path)=raw.strip_prefix(r"\\?\UNC\"){format!(r"\\{path}")}else{raw.trim_start_matches(r"\\?\").to_owned()};
    digest(id.trim_end_matches(['\\','/']).to_lowercase().as_bytes())[..24].to_string()
}
fn legacy_time(name:&str,source:&str)->Option<u64>{
    let mut parts=name.rsplitn(5,'.');
    if !parts.next()?.eq_ignore_ascii_case("bak"){return None;}
    let suffix=parts.next()?;
    let pid=parts.next()?;
    let s=parts.next()?;
    if !parts.next()?.eq_ignore_ascii_case(source)||suffix.len()!=8||!suffix.bytes().all(|c|c.is_ascii_hexdigit())
        ||pid.is_empty()||!pid.bytes().all(|c|c.is_ascii_digit())||s.len()!=24{return None;}
    if !s.bytes().zip(b"0000-00-00T00-00-00-000Z").all(|(a,b)|if *b==b'0'{a.is_ascii_digit()}else{a.eq_ignore_ascii_case(b)}){return None;}
    let part=|a:usize,b:usize|s[a..b].parse::<u64>().ok();
    let (year,month,day,h,m,sec,ms)=(part(0,4)?,part(5,7)?,part(8,10)?,part(11,13)?,part(14,16)?,part(17,19)?,part(20,23)?);
    let leap=|y:u64|y.is_multiple_of(4)&&(!y.is_multiple_of(100)||y.is_multiple_of(400));
    let days=[31,28+u64::from(leap(year)),31,30,31,30,31,31,30,31,30,31];
    if year<1970||!(1..=12).contains(&month)||day==0||day>days[month as usize-1]||h>23||m>59||sec>59{return None;}
    let years=|y:u64|y*365+y/4-y/100+y/400;
    let d=years(year-1)-years(1969)+days[..month as usize-1].iter().sum::<u64>()+day-1;
    Some((((d*24+h)*60+m)*60+sec)*1000+ms)
}

pub struct Row{pub meta:Value,pub path:PathBuf}
fn folder(d:&Path)->bool{fs::symlink_metadata(d).is_ok_and(|m|m.is_dir())}
pub fn history(root:&Path,descriptor:Option<&Path>,d:&Draft)->Result<Vec<Row>>{
    let source=d.managed_path().ok_or("Open a project or managed source first.")?;
    let mut rows=vec![];
    let recovery=root.join("Recovery");
    if folder(&recovery){
        for entry in fs::read_dir(recovery)?.flatten(){
            if !entry.file_type()?.is_dir(){continue}
            let path=entry.path();
            let id=entry.file_name().to_string_lossy().to_string();
            if !id.bytes().all(|b|b.is_ascii_digit()||b==b'-'){continue;}
            let Some(ms)=id.split('-').next().and_then(|t|t.parse::<u64>().ok()) else{continue};
            let Ok(bytes)=regular_file(&path.join("operations.json")) else{continue};
            let Ok(doc)=utm::parse_fields(std::str::from_utf8(&bytes).unwrap_or("")) else{continue};
            if Path::new(text(&doc["target"]))!=source{continue;}
            let first=doc["format"]=="utm.first-source.1";
            if !first&&doc["format"]!="utm.draft.1"{continue;}
            let file=path.join(if first{"created.utmbak"}else{"original.utmbak"});
            let Ok(meta)=file.symlink_metadata() else{continue};
            if !meta.is_file(){continue;}
            let edits=list(if first{&doc["operations"]["batches"]}else{&doc["batches"]}).count();
            rows.push(Row{meta:json!({"id":id,"time":ms,"edits":edits,"initial":first,"bytes":meta.len(),"kind":"native"}),path:file});
        }
    }
    // Only the exact, current profile's legacy hash directory. On Linux an
    // operator can select a Wine backup with the system picker.
    if let (Some(base),Some(project))=(root.parent(),descriptor){
        if cfg!(windows)||cfg!(test){
            let old=base.join("UEFN Entitlement Manager");
            let store=old.join("backups");
            let scope=store.join(legacy_scope(project));
            if folder(&old)&&folder(&store)&&folder(&scope){
                for entry in fs::read_dir(&scope)?.flatten(){
                    if !entry.file_type()?.is_file(){continue}
                    let name=entry.file_name().to_string_lossy().to_string();
                    let Some(ms)=legacy_time(&name,d.managed_filename()) else{continue};
                    let len=entry.metadata()?.len();
                    if len>catalog::LIMIT{continue;}
                    rows.push(Row{path:entry.path(),meta:json!({"id":format!("legacy-{}",digest(name.as_bytes())),"time":ms,"bytes":len,"kind":"legacy"})});
                }
            }
        }
    }
    rows.sort_by_key(|r|std::cmp::Reverse((r.meta["time"].as_u64().unwrap_or_default(),text(&r.meta["id"]).to_owned())));
    Ok(rows)
}

pub struct Review{
    path:PathBuf, revision:String, hash:String, journal:Option<String>, initial:bool, exact:bool,
    draft:Option<(Value,bool)>,
}
impl Review{
    pub fn prepare(d:&Draft,revision:String,path:&Path,manual:bool)->Result<(Self,Value)>{
        if !d.source_current()?{return Err("The source changed. Reload before reviewing a backup.".into())}
        let name=file_name(path)?;
        let initial=name=="created.utmbak";
        let legacy=!initial&&name!="original.utmbak";
        let directory=path.parent().ok_or("Missing recovery directory")?;
        if !folder(directory){return Err("Use a regular recovery directory.".into())}
        let target=d.managed_filename();
        let journal=if legacy{
            legacy_time(name,target).ok_or("Select a dated 4.x .bak for this managed filename.")?;
            None
        }else{
            let op=regular_file(&directory.join("operations.json"))?;
            let doc=utm::parse_fields(std::str::from_utf8(&op)?)?;
            if doc["target"]!=json!(d.managed_path())||doc["format"]!=if initial{"utm.first-source.1"}else{"utm.draft.1"}{
                return Err("This recovery record belongs to another source.".into())
            }
            Some(digest(&op))
        };
        let bytes=regular_file(path)?;
        let hash=digest(&bytes);
        let data=catalog::parse(&bytes)?;
        let (header,binding)=utm::verse::source_options(&bytes)?;
        if header!=target{return Err("The saved Verse filename does not match the current target.".into())}
        let generated=utm::verse::generate_for(&data,binding,target)?;
        if text(&generated["verse"]).as_bytes()!=bytes{
            return Err("This backup includes unrecognized code or formatting. Keep it intact and review it as a separate source.".into());
        }
        let mut blocked=None;
        let draft=if !initial{
            match utm::preset::replacement(&d.data,data.clone()){
                Ok(catalog)=>Some((catalog,binding)),
                Err(e)=>{blocked=Some(e.to_string());None}
            }
        }else{None};
        let exact=if legacy{false}else if initial{
            d.managed_path().is_some_and(|f|regular_file(f).is_ok_and(|b|b==bytes))
        }else{
            utm::sync::command("plan",d.managed_path().ok_or("Open a managed file.")?,&directory.join("operations.json"),path)
                .is_ok_and(|r|r["changed"]==true&&d.managed_path().is_some_and(|f|regular_file(f).is_ok_and(|b|b!=bytes)))
        };
        let empty=Draft::empty("".into());
        let (original,original_binding)=if initial{(&empty.data,false)}else{(&data,binding)};
        let diff=utm::review::catalog(&d.data,d.store_binding,original,original_binding)?;
        let draft_diff=match &draft{Some((value,store))=>Some(utm::review::catalog(&d.data,d.store_binding,value,*store)?),None=>None};
        let report=json!({"target":target,"source":name,"hash":hash,"bytes":bytes.len(),"revision":revision,"legacy":legacy,"manual":manual,"initial":initial,"exact":exact,"diff":diff,"draft":draft_diff,"blocked":blocked,"unsaved":d.unsynced()});
        Ok((Self{path:path.to_owned(),revision,hash,journal,initial,exact,draft},report))
    }
    pub fn apply(self,d:&mut Draft,revision:&str,hash:&str,as_draft:bool)->Result<()>{
        if self.revision!=revision||hash!=self.hash||!d.source_current()?||digest(&regular_file(&self.path)?)!=self.hash{
            return Err("This review is stale. Compare the backup again.".into());
        }
        let directory=self.path.parent().ok_or("Missing recovery directory.")?;
        if !folder(directory){return Err("The recovery folder changed.".into());}
        if let Some(key)=&self.journal{
            if &digest(&regular_file(&directory.join("operations.json"))?)!=key{return Err("Recovery journal changed.".into())}
            if directory.join("created.utmbak").try_exists()?!=self.initial{return Err("Ambiguous recovery entry.".into())}
        }
        if as_draft{
            let (next,binding)=self.draft.ok_or("A draft replacement would change a published identity.")?;
            d.replace_catalog(next,binding)
        }else{
            if self.journal.is_none()||!self.exact{return Err("This record does not match the saved version. Restore to a draft first.".into())}
            d.restore_from(directory)
        }
    }
}


#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn dotted_names_and_calendar_are_exact(){
        assert_eq!(legacy_time("a.verse.2000-02-29T00-00-00-008Z.9.abcdef00.bak","A.verse"),Some(951782400008));
        for n in ["wrong.verse.2000-02-29T00-00-00-008Z.9.abcdef00.bak","a.verse.2100-02-29T00-00-00-008Z.9.abcdef00.bak",
            "a.verse.2025-05-01T24-00-00-008Z.9.abcdef00.bak","a.verse.2025-05-01T09-26-00-008Z.5.bad.bak",
            "a.verse.2025-05-01T09-26-00-008Z.5.abcdef01.bak.txt","a.verse.éééééééééééé.5.aabbcc09.bak"] {
                assert_eq!(legacy_time(n,"a.verse"),None);
            }
    }
    #[test]
    fn windows_prefix_is_not_part_of_the_legacy_scope(){
        assert_eq!(legacy_scope(Path::new(r"\\?\C:\Sandbox\Island.uefnproject")),
            legacy_scope(Path::new(r"c:\sandbox\island.uefnproject")));
        assert_eq!(legacy_scope(Path::new(r"\\?\UNC\server\Share\island.uefnproject")),
            legacy_scope(Path::new(r"\\server\share\island.uefnproject")));
    }
}

