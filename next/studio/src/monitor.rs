//! Opt-in process observations. They cannot launch an editor, execute Python,
//! compile, save, renew an agent approval or authorize a project switch.
use std::{path::{Path,PathBuf},time::{Duration,Instant}};
use utm_desktop::utm::{self,assets::EditorLink,catalog::Result,json,Value};

#[derive(Default)]
pub struct Monitor{
    serial:u64,
    enabled:bool,
    config:Value,
    skips:u8,
    due:Option<Instant>,
    busy:bool,
    paused:Option<&'static str>,
}
pub struct Probe{
    serial:u64,
    project:PathBuf,
    config:Value,
    revision:String,
}
pub struct Completion{
    pub revision:String,
    pub project:PathBuf,
    pub result:std::result::Result<(EditorLink,Value),String>,
    serial:u64,
}
pub fn check(project:&Path,options:&Value,compile:bool)->Result<(EditorLink,Value)>{
    #[cfg(windows)]{
        let _=options;
        Ok((EditorLink::default(),utm::native::windows_workflow(project,compile)?))
    }
    #[cfg(target_os="linux")]{
        let mut link=EditorLink::default();
        let pid=u32::try_from(options["pid"].as_u64().ok_or("Enter the editor PID.")?)?;
        let report=link.bind_wine(project,Path::new(utm::edit::text(&options["prefix"])),pid,Path::new(utm::edit::text(&options["log"])),compile)?;
        Ok((link,report))
    }
}
impl Probe{
    pub fn run(self)->Completion{
        let outcome=check(&self.project,&self.config,false).map_err(|e|e.to_string());
        Completion{project:self.project,revision:self.revision,result:outcome,serial:self.serial}
    }
}
impl Monitor{
    pub fn clear(&mut self){
        *self=Self{serial:self.serial.wrapping_add(1),..Self::default()};
    }
    pub fn configure(&mut self,config:&Value,now:Instant)->Result<()>{
        self.clear();
        if config["active"]==true{
            if cfg!(target_os="linux")&&
              (!config["pid"].as_u64().is_some_and(|pid|pid>0&&pid<=u32::MAX as u64)
                ||!["prefix","log"].iter().all(|k|Path::new(utm::edit::text(&config[*k])).is_absolute())){
                return Err("Choose the absolute prefix, PID and current log first.".into())
            }
            self.enabled=true;
            self.config=json!({"prefix":config["prefix"],"pid":config["pid"],"log":config["log"]});
            self.due=Some(now);
        }
        Ok(())
    }
    pub fn take(&mut self,now:Instant,project:&Path,revision:String)->Option<Probe>{
        if !self.enabled||self.busy||self.due.is_none_or(|t|now<t){return None}
        self.serial=self.serial.wrapping_add(1);
        self.busy=true;self.due=None;
        Some(Probe{serial:self.serial,project:project.into(),config:self.config.clone(),revision})
    }
    pub fn finish(&mut self,done:&Completion,now:Instant,still_current:bool)->bool{
        if done.serial!=self.serial||!self.busy{return false}
        self.busy=false;
        if !still_current{self.due=Some(now+Duration::from_secs(4));return false}
        let failure=done.result.as_ref().err().map(|s|utm::doctor::issue(s));
        self.schedule(failure,now);
        true
    }
    fn schedule(&mut self,failure:Option<&'static str>,now:Instant){
        if !self.enabled{return}
        let wait=match failure{
            None=>{self.skips=0;45},
            Some(reason)=>{
                self.skips+=1;
                if self.skips>5||!matches!(reason,"editor_count"|"initializing"|"log"|"listener"|"timeout"|"session_changed") {
                    self.enabled=false;
                    self.paused=Some(reason);
                    self.due=None;
                    return;
                }
                [3,7,15,30,60][(self.skips-1)as usize]
            }
        };
        self.due=Some(now+Duration::from_secs(wait));
    }
    /// A manual check supersedes in-flight observations. It may never be
    /// subsequently replaced with the result of a previous editor instance.
    pub fn manual(&mut self,now:Instant,reason:Option<&'static str>){
        self.serial=self.serial.wrapping_add(1);
        self.busy=false;self.paused=None;
        self.schedule(reason,now);
    }
    pub fn view(&self,now:Instant)->Value{
        json!({"enabled":self.enabled,"busy":self.busy,"failures":self.skips,"paused":self.paused,
            "waitMs":self.due.map(|t|t.saturating_duration_since(now).as_millis() as u64)})
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn config()->Value{
        let path=std::env::temp_dir();
        json!({"active":true,"pid":1,"prefix":path,"log":path})
    }
    fn simulate(m:&mut Monitor,t:Instant,err:Option<&str>)->Completion{
        let probe=m.take(t,Path::new("test"),"0-1".into()).unwrap();
        assert!(m.take(t,Path::new("test"),"0-1".into()).is_none());
        let result=if let Some(reason)=err{Err(reason.into())}else{Ok((EditorLink::default(),json!({"pid":1})))};
        Completion{project:probe.project,serial:probe.serial,revision:probe.revision,result}
    }
    #[test]
    fn closed_restart_then_success_and_explicit_denial()->Result<()>{
        let mut monitor=Monitor::default();let mut t=Instant::now();
        monitor.configure(&config(),t)?;
        for (reason,wait) in [("Open exactly one editor",3),("Wait to finish opening",7),("listener unavailable",15)]{
            let done=simulate(&mut monitor,t,Some(reason));
            assert!(monitor.finish(&done,t,true));
            assert_eq!(monitor.view(t)["waitMs"],wait*1000);
            assert!(monitor.take(t,Path::new("test"),"x".into()).is_none());
            t+=Duration::from_secs(wait);
        }
        let success=simulate(&mut monitor,t,None);
        assert!(monitor.finish(&success,t,true));assert_eq!(monitor.view(t)["failures"],0);
        t+=Duration::from_secs(45);
        let wrong=simulate(&mut monitor,t,Some("Wrong project"));
        assert!(monitor.finish(&wrong,t,true));
        assert_eq!(monitor.view(t)["paused"],"project_mismatch");
        assert!(!monitor.enabled);
        Ok(())
    }
    #[test]
    fn cancellation_revision_manual_override_and_bounded_retries()->Result<()>{
        let mut m=Monitor::default();let t=Instant::now();
        m.configure(&config(),t)?;
        let old=simulate(&mut m,t,None);m.clear();
        assert!(!m.finish(&old,t,true));
        m.configure(&config(),t)?;
        let done=simulate(&mut m,t,None);m.manual(t,None);
        assert!(!m.finish(&done,t,true));
        m.configure(&config(),t)?;
        let obsolete=simulate(&mut m,t,None);
        assert!(!m.finish(&obsolete,t,false));
        for i in 1..=6{
            let now=t+Duration::from_secs(100*i);
            let failed=simulate(&mut m,now,Some("No editor"));
            assert!(m.finish(&failed,now,true));
        }
        assert!(!m.enabled);
        Ok(())
    }
}

