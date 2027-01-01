//! Dropping a file only grants the in-process renderer an opportunity to
//! request a named review. Paths stay on the host. A second drag revokes the
//! first grant and every accept (including failed ones) consumes it.
use std::{path::{Component,Path,PathBuf}, time::{Duration,Instant}};
use utm_desktop::utm::{catalog::Result,json,Value};

fn kind(p:&Path)->Result<&'static str>{
    if !p.is_absolute() || p.components().any(|p|matches!(p,Component::ParentDir)){
        return Err("Choose a local file with a full path.".into())
    }
    #[cfg(windows)]
    if !matches!(p.components().next(),Some(Component::Prefix(pre)) if matches!(pre.kind(),std::path::Prefix::Disk(_))){
        return Err("Network, device and extended paths are unavailable for drag and drop.".into())
    }
    let name=p.file_name().and_then(|v|v.to_str()).ok_or("Choose a named file.")?;
    if name.chars().any(|c|c.is_control()||c==':'||matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')) {
        return Err("Choose an unambiguous local filename.".into())
    }
    match p.extension().and_then(|v|v.to_str()).unwrap_or("").to_ascii_lowercase().as_str(){
        "png"=>Ok("image"),
        "uefnproject"=>Ok("project"),
        "verse"=>Ok("source"),
        "snapshot"=>Ok("snapshot"),
        "json"=>Ok("json"),
        "bak"|"utmbak"=>Ok("backup"),
        "log"=>Ok("log"),
        _=>Err("Drop a UEFN project, managed Verse file, JSON catalog or patch, UTM backup, editor log or PNG.".into())
    }
}
fn allowed(kind:&str,op:&str)->bool{
    matches!((kind,op),
        ("project"|"source"|"snapshot"|"json","open")
        |("image","iconPick")
        |("json","preset"|"patchPlan")
        |("backup","restoreFile")
        |("log","inspectLog"))
}

#[derive(Default)]
pub struct Incoming{
    serial:u64,
    pending:Option<(PathBuf,String,Instant)>,
}
impl Incoming {
    pub fn clear(&mut self){self.pending=None;}
    pub fn present(&mut self,paths:Vec<PathBuf>,revision:&str)->Result<Value>{
        self.clear();
        if paths.len()!=1{return Err("Drop one file at a time.".into())}
        let p=paths.into_iter().next().ok_or("Choose one file.")?;
        let purpose=kind(&p)?;
        self.serial=self.serial.wrapping_add(1);
        let info=json!({"op":"incoming","file":p.file_name().and_then(|v|v.to_str()),"kind":purpose,
            "revision":revision,"ticket":self.serial.to_string()});
        self.pending=Some((p,revision.to_owned(),Instant::now()));
        Ok(info)
    }
    pub fn accept(&mut self,ticket:&str,revision:&str,op:&str)->Result<PathBuf>{
        let (path,source,created)=self.pending.take().ok_or("Drop the file again.")?;
        if self.serial.to_string()!=ticket || revision!=source || created.elapsed()>Duration::from_secs(90) || !allowed(kind(&path)?,op) {
            return Err("The selection changed or expired. Drop the file again.".into())
        }
        let meta=path.symlink_metadata()?;
        if !meta.is_file() || meta.len()>utm_desktop::utm::catalog::LIMIT{
            return Err("Choose a regular file of at most 64 MiB.".into())
        }
        #[cfg(windows)] {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes()&0x400!=0{return Err("Choose a local file instead of a reparse point.".into())}
        }
        Ok(path)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn no_io_on_enter_bounded_single_use_controls()->Result<()>{
        let path=Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("tests/catalog.json");
        let dropped=||vec![path.clone()];
        let mut incoming=Incoming::default();
        assert!(incoming.present(vec![],"abc").is_err());
        assert!(incoming.present(vec![path.clone(),path.clone()],"abc").is_err());
        assert!(incoming.present(vec![path.with_extension("exe")],"abc").is_err());
        let a=incoming.present(vec![path.with_file_name("no such file.png")],"abc")?;
        assert_eq!(a["file"],"no such file.png");
        assert!(!a.to_string().contains("tests"));
        assert!(incoming.accept(a["ticket"].as_str().unwrap(),"abc","iconPick").is_err());
        let wrong=incoming.present(dropped(),"abc")?;
        assert!(incoming.accept(wrong["ticket"].as_str().unwrap(),"abc","export").is_err());
        assert!(incoming.accept(wrong["ticket"].as_str().unwrap(),"abc","open").is_err());
        let stale=incoming.present(dropped(),"abc")?;
        assert!(incoming.accept(stale["ticket"].as_str().unwrap(),"new","open").is_err());
        let expired=incoming.present(dropped(),"abc")?;
        incoming.pending.as_mut().unwrap().2-=Duration::from_secs(91);
        assert!(incoming.accept(expired["ticket"].as_str().unwrap(),"abc","open").is_err());
        let current=incoming.present(dropped(),"abc")?;
        assert_eq!(incoming.accept(current["ticket"].as_str().unwrap(),"abc","patchPlan")?,path);
        assert!(incoming.accept(current["ticket"].as_str().unwrap(),"abc","patchPlan").is_err());
        Ok(())
    }
}
