//! Linux acceptance builds only. Take a snapshot of this WebKit view without
//! screen capture, a compositor request, or access to another window's pixels.
use crate::Ui;
use std::{io::Write,path::Path};
use tao::event_loop::EventLoopProxy;
use webkit2gtk::{SnapshotRegion,SnapshotOptions,WebViewExt};
use wry::WebViewExtUnix;

pub fn snapshot(view:&wry::WebView,root:&Path,label:&str,ui:EventLoopProxy<Ui>){
    let label=label.to_owned();
    if label.is_empty()||label.len()>56||!label.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'-'){
        let _=ui.send_event(Ui::Captured(label,false));return
    }
    let path=root.join(format!("view-{label}.png"));
    view.webview().snapshot(SnapshotRegion::Visible,SnapshotOptions::empty(),None::<&gtk::gio::Cancellable>,move|result|{
        let saved=(||->Option<()>{
            let image=gtk::cairo::ImageSurface::try_from(result.ok()?).ok()?;
            if image.width()<=0||image.height()<=0||image.width()>8192||image.height()>8192{return None}
            let bitmap=gtk::gdk::pixbuf_get_from_surface(&image,0,0,image.width(),image.height())?;
            let png=bitmap.save_to_bufferv("png",&[]).ok()?;
            let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(path).ok()?;
            f.write_all(&png).ok()?;
            f.flush().ok()
        })();
        let _=ui.send_event(Ui::Captured(label,saved.is_some()));
    });
}

