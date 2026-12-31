use std::path::PathBuf;
use tao::window::Window;

pub fn chooser(op:&str)->Option<(&'static str,&'static str,bool)> {
    Some(match op {
        "packageInspect"=>("Select UTM-RELEASE.json","UTM-RELEASE.json",false),
        "open"=>("Open project, catalog or snapshot","*.uefnproject;*.json;*.verse;*.snapshot",false),
        "iconPick"=>("Choose PNG artwork","*.png",false),
        "iconExport"=>("Save prepared PNG","*.png",true),
        "patchPlan"=>("Review JSON operations","*.json",false),
        "preset"=>("Review a catalog preset","*.json",false),
        "benchOpen"=>("Review saved checks","*.json",false),
        "benchExport"=>("Save checks in a new JSON file","*.json",true),
        "export"=>("Save catalog copy","*.json",true),
        "exportVerse"=>("Export Verse for review","*.verse",true),
        "inspectLog"=>("Read editor log","*.log;*.txt",false),
        "inspectReply"=>("Inspect Workflow response","*.json;*.txt",false),
        "restoreFile"=>("Select a recovery file","*.utmbak;*.bak",false),
        _=>return None,
    })
}
#[cfg(windows)]
pub fn choose(win:&Window,(title,patterns,save):(&str,&str,bool))->Option<PathBuf>{
    use std::os::windows::ffi::OsStringExt;
    use tao::platform::windows::WindowExtWindows;
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let wide=|s:&str|s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let filter=wide(&format!("{title}\0{patterns}\0All files\0*.*\0"));
    let name=wide(title);
    let ext=wide(patterns.trim_start_matches("*.").split(';').next()?);
    let mut buf=vec![0u16;32768];
    // The OS owns the modal dialog. The title, filter and UTF-16 buffers outlive both calls.
    unsafe {
        let mut dialog=std::mem::zeroed::<OPENFILENAMEW>();
        dialog.lStructSize=std::mem::size_of::<OPENFILENAMEW>() as u32;
        dialog.hwndOwner=win.hwnd() as _;
        dialog.lpstrTitle=name.as_ptr();
        dialog.lpstrFile=buf.as_mut_ptr();
        dialog.nMaxFile=buf.len() as u32;
        dialog.lpstrFilter=filter.as_ptr();
        if save {dialog.lpstrDefExt=ext.as_ptr();}
        dialog.Flags=OFN_EXPLORER|OFN_PATHMUSTEXIST|OFN_NOCHANGEDIR|OFN_DONTADDTORECENT|if save{0}else{OFN_FILEMUSTEXIST};
        let chosen=if save{GetSaveFileNameW(&mut dialog)}else{GetOpenFileNameW(&mut dialog)};
        if chosen==0{return None;}
        Some(std::ffi::OsString::from_wide(&buf[..buf.iter().position(|x|*x==0)?]).into())
    }
}
#[cfg(target_os="linux")]
pub fn choose(win:&Window,(title,patterns,save):(&str,&str,bool))->Option<PathBuf>{
    use gtk::{prelude::*,FileChooserAction,FileChooserNative,FileFilter,ResponseType};
    use tao::platform::unix::WindowExtUnix;
    let dialog=FileChooserNative::new(Some(title),Some(win.gtk_window()),
        if save{FileChooserAction::Save}else{FileChooserAction::Open},
        Some(if save{"Save"}else{"Open"}),Some("Cancel"));
    let filter=FileFilter::new();
    filter.set_name(Some(title));
    for pat in patterns.split(';'){filter.add_pattern(pat);}
    dialog.add_filter(filter);
    if save {dialog.set_current_name(&format!("catalog.{}",&patterns[2..]));}
    let response = dialog.run();
    let result=if response==ResponseType::Accept{dialog.filename()}else{None};
    dialog.destroy();
    result
}
