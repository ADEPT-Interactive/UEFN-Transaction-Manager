//! Creator artwork is local until a separate, confirmed transfer to the selected editor.
//! Full-size image data never travels through renderer IPC. Keep only the current candidate.
mod project_previews;
use base64::{engine::general_purpose::STANDARD,Engine};
use png::{BitDepth,ColorType};
use sha2::{Digest,Sha256};
use std::{fs,io::{Cursor,Read,Write},path::{Path,PathBuf}};
use utm_desktop::{model::Draft,utm::{self,catalog::Result,edit,json,Value}};
#[cfg(target_os="linux")]
pub(crate) fn app_icon()->Result<tao::window::Icon>{
    let icon=Raster::bounded(include_bytes!("../../brand/utm-128.png"),128)?;
    Ok(tao::window::Icon::from_rgba(icon.pixels,128,128)?)
}
const MAX_FILE:usize=5*1024*1024;
const MAX_EDGE:usize=4096;
const MAX_OUTPUT:usize=24*1024*1024;
const MARK:&[u8]=include_bytes!("../assets/utm-placeholder.png");
fn digest(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
fn data(b:&[u8])->String{format!("data:image/png;base64,{}",STANDARD.encode(b))}
fn load(p:&Path,limit:usize)->Result<Vec<u8>>{
 let meta=fs::symlink_metadata(p)?;
 if !meta.is_file()||meta.len()==0||meta.len()>limit as u64||!p.extension().is_some_and(|e|e.eq_ignore_ascii_case("png")){
  return Err("Choose a regular PNG within the size limit.".into());
 }
 let mut b=Vec::new();
 fs::File::open(p)?.take(limit as u64+1).read_to_end(&mut b)?;
 if b.len()!=meta.len() as usize{return Err("Image changed while opening.".into())}
 Ok(b)
}
fn write_new(p:&Path,b:&[u8])->Result<()>{
 let mut options=fs::OpenOptions::new();options.write(true).create_new(true);
 #[cfg(unix)] {use std::os::unix::fs::OpenOptionsExt;options.mode(0o600);}
 let mut f=options.open(p)?; f.write_all(b)?;f.sync_all()?;
 if fs::read(p)?!=b{return Err("Could not verify the saved copy.".into())}Ok(())
}
#[derive(Clone,Copy,Debug,PartialEq)]
struct Size(usize,usize);
#[derive(Clone,Copy,Debug,PartialEq)]
struct Layout{canvas:Size,draw:Size}
// Same area, scale and tie-break decisions as the tagged 4.6.1 textureDimensions.ts.
fn layout(Size(w,h):Size)->Layout{
 let mut best=(f64::INFINITY,f64::INFINITY,usize::MAX);
 let mut target=Layout{canvas:Size(w,h),draw:Size(w,h)};
 for i in 0..=12{for j in 0..=12{
  let (x,y)=(1usize<<i,1usize<<j);
  let scale=(x as f64/w as f64).min(y as f64/h as f64);
  let empty=1.-(w*h) as f64*scale*scale/(x*y) as f64;
  let dist=scale.log2().abs();let eps=1e-12;
  if empty<best.0-eps||((empty-best.0).abs()<=eps&&(dist<best.1-eps||((dist-best.1).abs()<=eps&&x*y<best.2))){
    best=(empty,dist,x*y);
    target=Layout{canvas:Size(x,y),draw:Size(((w as f64*scale).round() as usize).clamp(1,x),((h as f64*scale).round() as usize).clamp(1,y))};
  }
 }}
 target
}
struct Raster{size:Size,pixels:Vec<u8>,alpha:bool,rgba8:bool}
impl Raster{
 fn decode(bytes:&[u8])->Result<Self>{Self::bounded(bytes,MAX_EDGE)}
 fn bounded(bytes:&[u8],max:usize)->Result<Self>{
  let mut d=png::Decoder::new(Cursor::new(bytes));
  d.set_limits(png::Limits{bytes:if max>640{72<<20}else{4<<20}});
  d.set_transformations(png::Transformations::normalize_to_color8());
  d.set_ignore_text_chunk(true);d.set_ignore_iccp_chunk(true);
  let mut r=d.read_info()?;
  let head=r.info();let (w,h)=(head.width as usize,head.height as usize);
  if !(1..=max).contains(&w)||!(1..=max).contains(&h)||head.animation_control.is_some(){
    return Err("Use one still PNG up to 4096 × 4096 pixels.".into());
  }
  let rgba8=head.color_type==ColorType::Rgba&&head.bit_depth==BitDepth::Eight;
  let alpha=matches!(head.color_type,ColorType::Rgba|ColorType::GrayscaleAlpha)||head.trns.is_some();
  let mut p=vec![0;r.output_buffer_size().filter(|n|*n<=4*w*h).ok_or("Unsupported PNG layout")?];
  let out=r.next_frame(&mut p)?;r.finish()?;
  p.truncate(out.buffer_size());
  let pixels=match out.color_type{
   ColorType::Rgba=>p,
   ColorType::Rgb=>p.chunks_exact(3).flat_map(|c|[c[0],c[1],c[2],255]).collect(),
   ColorType::Grayscale=>p.into_iter().flat_map(|x|[x,x,x,255]).collect(),
   ColorType::GrayscaleAlpha=>p.chunks_exact(2).flat_map(|c|[c[0],c[0],c[0],c[1]]).collect(),
   ColorType::Indexed=>return Err("Palette could not be expanded.".into())
  };
  if pixels.len()!=w*h*4{return Err("Incomplete image.".into())}
  if !pixels.chunks_exact(4).any(|c|c[3]>0){return Err("The image is entirely transparent. Select a visible icon.".into())}
  Ok(Self{size:Size(w,h),pixels,alpha,rgba8})
 }
 fn encode(&self)->Result<Vec<u8>>{
   let Size(w,h)=self.size;
   let mut bytes=vec![];
   let mut e=png::Encoder::new(&mut bytes,w as u32,h as u32);
   e.set_color(ColorType::Rgba);e.set_depth(BitDepth::Eight);e.set_compression(png::Compression::Fast);
   let mut writer=e.write_header()?;writer.write_image_data(&self.pixels)?;writer.finish()?;
   Ok(bytes)
 }
 // Box integration when reducing and linear reconstruction when expanding.
 // Weight RGB by opacity so color from transparent edges cannot make dark halos.
 fn scaled(&self,Layout{canvas:Size(w,h),draw:Size(dw,dh)}:Layout)->Self{
  let Size(sw,sh)=self.size;
  let mut pixels=vec![0;w*h*4];let (left,top)=((w-dw)/2,(h-dh)/2);
  let table=|src:usize,dst:usize|->Vec<Vec<(usize,f32)>>{
    let step=src as f64/dst as f64;
    (0..dst).map(|n|{
      let center=(n as f64+0.5)*step;
      let low=(center-step.max(1.)/2.).max(0.);
      let high=(center+step.max(1.)/2.).min(src as f64);
      (low.floor() as usize..high.ceil() as usize).map(|k|
        (k,(((k+1) as f64).min(high)-(k as f64).max(low)) as f32/(high-low) as f32)).collect()
    }).collect()
  };
  let xs=table(sw,dw);let ys=table(sh,dh);
  for (y,yr) in ys.iter().enumerate(){for (x,xr) in xs.iter().enumerate(){
    let mut a=0.;let mut rgba=[0f32;3];
    for &(sy,wy) in yr{for &(sx,wx) in xr{
      let i=4*(sw*sy+sx);
      let weight=wy*wx*self.pixels[i+3] as f32;
      a+=weight;
      for (k,c) in rgba.iter_mut().enumerate(){*c+=weight*self.pixels[i+k] as f32;}
    }}
    if a>0. {
     let pos=((y+top)*w+x+left)*4;
     for k in 0..3{pixels[pos+k]=(rgba[k]/a).round() as u8;}
     pixels[pos+3]=a.round() as u8;
    }
  }}
  Self{size:Size(w,h),pixels,alpha:true,rgba8:true}
 }
 fn thumb(&self,max:usize)->Result<Vec<u8>>{
  let Size(w,h)=self.size;
  if w<=max&&h<=max{return self.encode()}
  let side=w.max(h);let fit=|n:usize|((n*max+side/2)/side).max(1);
  let size=Size(fit(w),fit(h));
  self.scaled(Layout{canvas:size,draw:size}).encode()
 }
}

struct Prepared{
 version:String,id:String,key:String,target:String,full:Vec<u8>,preview:Vec<u8>,facts:Value
}
impl Prepared{
 fn new(raw:Vec<u8>,id:&str,key:&str,target:String,version:String,source:&str)->Result<Self>{
    let r=Raster::decode(&raw).map_err(|e|format!("Cannot read this PNG. {e}"))?;
    let Size(w,h)=r.size;
    let l=if id.is_empty(){Layout{canvas:r.size,draw:r.size}}else{layout(r.size)};
    let Size(tw,th)=l.canvas;
    let Size(dw,dh)=l.draw;
    let alpha=r.alpha;
    let adjusted=l.canvas!=r.size;
    let converted=!r.rgba8;
    let ready=if adjusted {r.scaled(l)}else{r};
    let full=if adjusted||converted{ready.encode()?}else{raw};
    if full.len()>MAX_OUTPUT{return Err("The prepared copy exceeds 24 MiB. Choose a smaller PNG.".into())}
    let preview=ready.thumb(if id.is_empty(){640}else{288})?;
    let facts=json!({"id":id,"source":source,"image":data(&preview),"width":w,"height":h,
       "widthOut":tw,"heightOut":th,"widthDraw":dw,"heightDraw":dh,"alpha":alpha,
       "bytes":full.len(),"hash":digest(&full),"target":target,"converted":converted,"adjusted":adjusted,"padded":dw!=tw||dh!=th});
    Ok(Self{version,id:id.into(),key:key.into(),target,full,preview,facts})
 }
}
#[derive(Default)]
pub struct Gallery{
 root:Option<PathBuf>,
 cached:project_previews::Images,
 entries:std::collections::BTreeMap<String,Value>,
 pending:Option<Prepared>,
 serial:u64,
 changed:bool,
}
fn row_key(row:&Value)->String{digest(json!([row["id"],row["verseKey"]]).to_string().as_bytes())}
fn id_for(d:&Draft,id:&str)->Result<(String,String)>{
 if id.is_empty(){return Ok((digest(b"project-cover"),String::new()))}
 let rows=edit::rows(&d.data);
 let mut found=rows.iter().filter(|(row,_)|row["id"]==id);
 let (row,_)=found.next().ok_or("Select a current listing.")?;
 if found.next().is_some(){return Err("Resolve duplicate IDs before changing artwork.".into())}
 let vk=edit::text(&row["verseKey"]);
 let folder=edit::text(&d.data["generatedModuleConfiguration"]["assetFolderName"]);
 let slot=row_key(row);
 Ok((slot,format!("{folder}.{vk}_Icon")))
}
fn regular_dir(path:&Path)->Result<()>{
 if !path.try_exists()?{
  #[cfg_attr(not(unix),allow(unused_mut))]let mut options=fs::DirBuilder::new();
  #[cfg(unix)] {use std::os::unix::fs::DirBuilderExt;options.mode(0o700);}
  options.create(path)?;
 }
 if !path.symlink_metadata()?.is_dir(){return Err("Expected a private artwork directory.".into())}
 Ok(())
}
impl Gallery{
 pub fn open(root:&Path,path:Option<&Path>,d:&Draft)->Self{
   let mut s=Self{changed:true,..Self::default()};
   let Some(path)=path else{return s};
   s.cached=project_previews::read(path,d,&d.selection,4<<20);
   let scope=root.join("Artwork").join(digest(path.as_os_str().as_encoded_bytes()));
   s.root=Some(scope.clone());
   if !scope.parent().is_some_and(|p|fs::symlink_metadata(p).is_ok_and(|m|m.is_dir()))||!fs::symlink_metadata(&scope).is_ok_and(|m|m.is_dir()){return s}
   let mut budget=0;
   let ids=std::iter::once(("",digest(b"project-cover"))).chain(edit::rows(&d.data).into_iter().map(|(r,_)|(edit::text(&r["id"]),row_key(r))));
   for (id,key) in ids{
     if budget>=4*1024*1024{break}
     let p=scope.join(format!("{key}.png"));
     let Ok(png)=load(&p,2*1024*1024) else{continue};
     let cost=png.len().div_ceil(3)*4+22;
     if cost+budget<=4*1024*1024 && Raster::bounded(&png,640).is_ok(){
         budget+=cost;
         s.entries.insert(id.to_owned(),json!({"key":key,"image":data(&png)}));
     }
   }
   s
 }
 pub fn flush(&mut self,d:&Draft)->Value{
    if !self.changed{return Value::Null;}
    self.changed=false;self.items(d)
 }
 pub fn items(&self,d:&Draft)->Value{
   let by_id:std::collections::HashMap<&str,&Value>=edit::rows(&d.data).into_iter().map(|(r,_)|(edit::text(&r["id"]),r)).collect();
   let items=self.entries.iter().filter_map(|(id,record)|{
     let vk=if id.is_empty(){""}else{
       let row=by_id.get(id.as_str())?;
       if record["key"]!=row_key(row){return None}
       edit::text(&row["verseKey"])
     };
     Some(json!({"id":id,"verseKey":vk,"image":record["image"]}))
   }).collect::<Vec<_>>();
   let mut remaining=(4usize<<20).saturating_sub(items.iter().map(|item|edit::text(&item["image"]).len()).sum());
   let cached=self.cached.iter().filter_map(|(name,image)|{
       if remaining<image.len(){return None}
       remaining-=image.len();
       Some(json!({"name":name,"image":image}))
   }).collect::<Vec<_>>();
   json!({"items":items,"saved":self.root.is_some(),"project":cached})
 }
 pub fn reload_previews(&mut self,path:&Path,d:&Draft,selected:&str)->Result<()>{
    id_for(d,selected)?;
    self.cached=project_previews::read(path,d,selected,4<<20);
    self.changed=true;
    Ok(())
 }
 pub fn discard(&mut self){self.pending=None}
 fn store(&mut self,id:&str,key:&str,thumb:Option<&[u8]>)->Result<()>{
  if let Some(bytes)=thumb{
   let total:usize=self.entries.iter().filter(|(n,_)|n.as_str()!=id).map(|(_,v)|edit::text(&v["image"]).len()).sum();
   if total+bytes.len().div_ceil(3)*4+22>4<<20{return Err("Local preview cache is full. Clear unused previews first.".into())}
  }
  if let Some(dir)=&self.root{
    regular_dir(dir.parent().ok_or("Missing artwork folder")?)?;regular_dir(dir)?;
    let dst=dir.join(format!("{key}.png"));
    if dst.try_exists()? && !dst.symlink_metadata()?.is_file(){return Err("Unsafe local thumbnail.".into())}
    if let Some(bytes)=thumb{
        self.serial+=1;
        let scratch=dir.join(format!(".{key}-{}-{}.tmp",std::process::id(),self.serial));
        write_new(&scratch,bytes)?;fs::rename(&scratch,&dst)?;
    }else if dst.try_exists()?{fs::remove_file(dst)?;}
  }
  self.changed=true;
  if let Some(bytes)=thumb{self.entries.insert(id.into(),json!({"key":key,"image":data(bytes)}));}
  else{self.entries.remove(id);}
  Ok(())
 }
 pub fn stage(&mut self,d:&Draft,id:&str,version:String,file:Option<&Path>,placeholder:bool)->Result<Value>{
   self.discard();
   let (key,mut target)=id_for(d,id)?;
   let (b,label)=if placeholder{
      if id.is_empty(){return Err("Pick a cover image.".into())}
      target=format!("{}.UTM_PlaceholderIcon",edit::text(&d.data["generatedModuleConfiguration"]["assetFolderName"]));
      (MARK.to_vec(),"UTM placeholder")
   }else{
      let path=file.ok_or("Choose a PNG file.")?;
      (load(path,MAX_FILE)?,path.file_name().and_then(|p|p.to_str()).unwrap_or("Local PNG"))
   };
   let mut prepared=Prepared::new(b,id,&key,target,version,label)?;
   if !id.is_empty(){
    if let Some(content)=d.managed_path().and_then(Path::parent){
      let free=|expr:&str|->Result<bool>{
        let result=utm::assets::report(&json!({"entitlements":[{"iconTexture":expr}]}),content,"")?;
        Ok(result["references"][0]["present"]==false)
      };
      if !free(&prepared.target)? {
        prepared.facts["collision"]=json!(true);
        if placeholder{prepared.facts["reuse"]=json!(true)}
        else{
          let mut i=2;
          loop {
            if i>99{return Err("No available icon revision. Choose an existing verified asset.".into())}
            let expr=format!("{}_{i:02}",prepared.target);
            if free(&expr)?{prepared.target=expr.clone();prepared.facts["target"]=json!(expr);break}
            i+=1;
          }
        }
      }
    }
   }
   let reply=prepared.facts.clone();self.pending=Some(prepared);Ok(reply)
 }
 fn staged(&self,d:&Draft,id:&str,version:&str)->Result<&Prepared>{
   let candidate=self.pending.as_ref().ok_or("Choose the image again.")?;
   if candidate.version!=version||candidate.id!=id||candidate.key!=id_for(d,id)?.0{return Err("The draft changed. Review the image again.".into())}
   Ok(candidate)
 }
 pub fn keep(&mut self,d:&Draft,id:&str,version:&str)->Result<()>{
   let p=self.staged(d,id,version)?;
   let thumb=Raster::decode(&p.preview)?.thumb(if id.is_empty(){520}else{160})?;
   let key=p.key.clone();
   self.store(id,&key,Some(&thumb))?;
   self.pending=None;Ok(())
 }
 pub fn clear(&mut self,d:&Draft,id:&str)->Result<()> {
    self.pending=None;
    self.store(id,&id_for(d,id)?.0,None)
 }
 pub fn export(&self,d:&Draft,id:&str,version:&str,path:&Path)->Result<()>{
   let p=self.staged(d,id,version)?;
   if !path.extension().is_some_and(|s|s.eq_ignore_ascii_case("png"))||
    path.parent().ok_or("Missing parent")?.canonicalize()?.ancestors().any(|q|q.file_name().is_some_and(|s|s.eq_ignore_ascii_case("Content"))){
      return Err("Save a new PNG outside Content. Use Import to create an editor texture.".into())
   }
   write_new(path,&p.full)
 }
}

impl Gallery{
 pub fn import(&mut self,root:&Path,project:&Path,d:&mut Draft,id:&str,version:&str)->Result<Value>{
    if id.is_empty() || !d.bound_to(project)? || !d.source_current()?{return Err("Reopen the selected project and choose an offer.".into())}
    let p=self.staged(d,id,version)?;
    let mut next=d.clone();next.selection=id.to_owned();
    let target=p.target.clone();
    if edit::text(&next.selected().ok_or("Choose a current listing.")?.0["iconTexture"])!=target {
       next.apply_details(json!({"iconTexture":target}))?;
    }
    let content=d.managed_path().and_then(Path::parent).ok_or("Missing Content")?;
    let sample=json!({"entitlements":[{"iconTexture":target}]});
    let name=target.split('.').nth(1).filter(|s|edit::ident(s)).ok_or("Invalid managed icon target")?;
    if p.facts["reuse"]==true{
       d.editor.editor_check(project,content,&sample,None)?;
    }else{
       let transfer=root.join("TextureTransfer");
       regular_dir(&transfer)?;
       let isolated=transfer.join(format!("{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos()));
       fs::create_dir(&isolated)?;
       let copy=isolated.join(format!("{name}.png"));
       write_new(&copy,&p.full)?;
       let result=d.editor.import_prepared_png(project,content,&target,&copy,&digest(&p.full));
       if result.is_ok(){
          let _=fs::remove_file(&copy);
          let _=fs::remove_dir(&isolated);
       }
       result?;
    }
    utm::assets::require(&sample,content,"",false)?;
    if !d.source_current()?{return Err("Project changed during import. Check Content before retrying.".into())}
    let reuse=p.facts["reuse"]==true;
    let preview=if reuse{false}else{self.keep(d,id,version).is_ok()};
    *d=next;
    self.discard();
    Ok(json!({"texture":target,"verified":true,"localPreview":preview,"reuse":reuse}))
 }
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]
 fn contain_preserves_transparent_edges()->Result<()>{
   let r=Raster{pixels:vec![255,0,0,255,0,255,0,0],size:Size(2,1),alpha:true,rgba8:true};
   let scaled=r.scaled(Layout{canvas:Size(1,1),draw:Size(1,1)});
   assert_eq!(scaled.pixels,[255,0,0,128]);
   let padded=r.scaled(Layout{canvas:Size(4,4),draw:Size(4,2)});
   assert!(padded.pixels[..16].iter().all(|v|*v==0));
   assert_eq!(Raster::decode(&padded.encode()?)?.pixels,padded.pixels);
   Ok(())
 }
 #[test]
 fn decode_limits_and_original_placeholder()->Result<()>{
   let r=Raster::decode(MARK)?;
   assert_eq!(r.size,Size(256,256));assert!(r.alpha);
   assert_eq!(digest(MARK),"bda60029fa034e1087d9b864c3d1769995097b592f9f00fa2146d09d7faf77b0");
   for bytes in [&b"bogus"[..],&MARK[..29],&MARK[..MARK.len()/2]]{assert!(Raster::decode(bytes).is_err())}
   let transparent=Raster{pixels:vec![0;16],size:Size(2,2),alpha:true,rgba8:true};
   assert!(Raster::decode(&transparent.encode()?).is_err());
   let raw=r.encode()?;
   let candidate=Prepared::new(raw.clone(),"id","k","T.K".into(),"r".into(),"P")?;
   assert_eq!(candidate.full,raw);
   Ok(())
 }
 #[test]
 fn never_overwrites_and_keeps_original()->Result<()>{
    let d=crate::catalog::example();
    let id=edit::text(&d.data["entitlements"][0]["id"]);
    let root=std::env::temp_dir().join(format!("utm-png-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos()));
    fs::create_dir(&root)?;
    let input=root.join("test.png");write_new(&input,MARK)?;
    let mut g=Gallery::open(&root,Some(&input),&d);
    g.stage(&d,id,"rev".into(),Some(&input),false)?;
    assert!(g.keep(&d,id,"new").is_err());
    assert!(g.export(&d,id,"rev",&input).is_err());
    let out=root.join("export.png");
    g.export(&d,id,"rev",&out)?;
    assert_eq!(Raster::decode(&fs::read(&out)?)?.size,Size(256,256));
    g.keep(&d,id,"rev")?;
    let mut g=Gallery::open(&root,Some(&input),&d);
    assert_eq!(g.items(&d)["items"][0]["id"],id);
    g.clear(&d,id)?;
    assert!(Gallery::open(&root,Some(&input),&d).entries.is_empty());
    assert_eq!(fs::read(&input)?,MARK);
    fs::remove_dir_all(root)?;Ok(())
 }
 #[test]
 fn dimensions_match_legacy(){
    for a in [Size(1,1),Size(2048,512),Size(256,256),Size(4096,1)]{assert_eq!(layout(a).draw,a);assert_eq!(layout(a).canvas,a);}
    assert_eq!(layout(Size(500,300)),Layout{canvas:Size(512,256),draw:Size(427,256)});
    assert_eq!(layout(Size(400,400)).canvas,Size(512,512));
 }
}
