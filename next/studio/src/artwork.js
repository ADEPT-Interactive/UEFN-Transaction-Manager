// Display adapters only. Every import/export uses the revision-bound Rust candidate.
let gallery=new Map(),projectImages=new Map(),artSaved=false,prepared=null;
function loadGallery(next,switching=false){
 if(switching){gallery.clear();projectImages.clear();prepared=null;}
 if(next.artwork){
   gallery=new Map(next.artwork.items.map(x=>[x.id,x]));
   projectImages=new Map((next.artwork.project||[]).map(x=>[x.name,x.image]));
   artSaved=next.artwork.saved;
   next.artwork=null;
 }
}
function personalThumbnail(row){
 const t=gallery.get(row.id);
 return t&&t.verseKey===row.verseKey?t.image:'';
}
function projectThumbnail(row){return projectImages.get(row.iconTexture)||'';}
function thumbnail(row){return personalThumbnail(row)||projectThumbnail(row);}
function scene(){
 const cover=gallery.get('')?.image;
 return cover?`<img class="landscape coverImage" alt="" src="${esc(cover)}">`:panorama();
}
function cancelArtwork(){
 if(!prepared)return;
 prepared=null;post('iconDiscard');
}
const localDescription=()=>artSaved?'Saved on this device for this source only.':'Available until you close this draft.';
function localArtActions(row){
 return `<div class="artRow">
   <button class="imageAction" data-do="artwork" aria-label="Choose artwork">${art(row,true)}<span><b>${personalThumbnail(row)?'Change local artwork':projectThumbnail(row)?'View project preview':'Choose artwork'}</b><small>${!personalThumbnail(row)&&projectThumbnail(row)?'4.x PNG · read only':'PNG · up to 5 MiB'}</small></span>${icon('right',16)}</button>
   ${personalThumbnail(row)?tool('iconClear','Clear local preview','exit',row.id):''}</div>`;
}
function artDialog(){
 const row=selected();if(!row)return;
 const card=(id,title,subtitle,graphic)=>`<button class="imageOption" data-do="${id}" data-k="${esc(row.id)}"><span>${icon(graphic,22)}</span><span><b>${title}</b><small>${subtitle}</small></span>${icon('right',16)}</button>`;
 const cached=projectThumbnail(row);
 const local=personalThumbnail(row);
 const cachedTitle=cached?'Project preview · 4.x':'Look for a project preview';
 const cachedHint=cached?(local?'A local image takes priority. Refresh the 4.x preview.':'Read-only PNG. Refresh from the project.'):'Check for an existing 4.x PNG at this reference.';
 promptBox('Artwork for '+row.name,`<div class="imageChoices">
  ${state.mode==='project'?`<button type="button" class="imageOption" data-do="projectPreviews" data-k="${esc(row.id)}">
   <span>${cached?`<img class="projectThumbnail" alt="" src="${esc(cached)}">`:icon('image',22)}</span>
   <span><b>${cachedTitle}</b><small>${esc(cachedHint)}</small></span>${icon('refresh',16)}
  </button>`:''}
  ${card('iconPick','Choose a PNG','Preview, prepare or export an image.','image')}
  ${card('placeholder','Use the UTM placeholder','Inspect the built-in 256 × 256 texture.','box')}
  ${canTransfer()?card('import','Adopt a project Texture2D','Verify a texture in the active editor.','plug'):''}
  ${local?card('iconClear','Remove local preview',cached?'Show the existing project preview again.':'Return to the category illustration.','undo'):''}
  ${notice(cached?'This PNG is for display only. Verify the Texture2D in Editor before syncing.':'The artwork preview is separate from the Verse texture reference. '+localDescription())}
 </div>`);
}
function reviewArt(result){
 prepared=result;
 const cover=!result.id,available=canTransfer()&&!cover;
 const normalized=result.adjusted?'Resized to fit':result.converted?'Converted to RGBA':'Original size';
 const desc=cover?'The project switcher and store preview use this cover. Your island files stay unchanged.':
  'A local preview leaves the Verse texture reference unchanged.';
 const property=(k,v)=>`<div><span>${k}</span><b>${esc(v)}</b></div>`;
 const collision=result.collision?notice(result.reuse?'A placeholder already exists. UTM verifies its class and uses the existing asset.':'This texture already exists. Import creates the displayed versioned copy and leaves the original in place.','warn'):'';
 const editorAction=available?btn('reviewImport',result.reuse?'Verify and use existing':'Import to UEFN','plug','secondary'):'';
 promptBox(cover?'Project cover':'Review artwork',`<div class="artReview">
  <div class="pngPreview ${cover?'coverCrop':''}"><img src="${esc(result.image)}" alt="Prepared PNG preview"></div>
  <div class="artSpecs">
    <div class="line spread wrap"><b>${esc(result.source)}</b>${badge(normalized,'blue')}</div>
    <div class="artFacts">${property('Source',result.width+' × '+result.height)}${property('Prepared',result.widthOut+' × '+result.heightOut)}
      ${property('Source alpha',result.alpha?'Present':'Opaque')}${property('PNG size',Math.ceil(result.bytes/1024)+' KiB')}</div>
    ${result.padded?`<p>Proportional fit · ${result.widthDraw} × ${result.heightDraw} pixels with transparent padding.</p>`:''}
    ${!cover?`<div class="artDestination"><small>Managed reference</small><code>${esc(result.target)}</code></div>`:''}
  </div>
  <div class="artNote"><p>${desc} ${localDescription()}</p>${collision}</div>
  <div class="line wrap artButtons">${!cover?btn('iconExport','Save PNG copy','download','secondary'):''}${editorAction}</div>
 </div>`,cover?'Use cover':'Use local preview',()=>request('iconKeep',{id:result.id}));
 $('#prompt').classList.add('artDialog');
}
function projectCard(){
 const rowCount=rows.length,linked=state.mode==='project';
 return `<div class="islandCard"><div class="islandScene">${scene()}</div>
 <div class="islandText"><small>${esc(stateName[state.mode])}</small><h2>${esc(state.label)}</h2>
 <p>${rowCount} ${rowCount===1?'listing':'listings'} · ${1+focused().length} ${focused().length?'storefronts':'storefront'}</p>
 <div class="line wrap">${btn('iconPick',gallery.has('')?'Change cover':'Choose cover','image','secondary','')}
 ${gallery.has('')?btn('iconClear','Remove cover','undo','secondary',''):''}</div></div>
 </div>`;
}
function artworkAction(action,key){
 switch(action){
 case 'artwork':guard(artDialog);break;
 case 'projectPreviews':{
    hidePrompt();
    request('projectPreviews',{id:key},()=>{
       artDialog();
       if(!projectThumbnail(selected()))toast('No readable PNG for this texture reference.');
    });
    break;
 }
 case 'iconPick':case 'placeholder':{
   if(isReview())return true;
   hidePrompt();request(action,{id:key},reviewArt);break;
 }
 case 'iconExport':{
    if(!prepared)return true;
    request('iconExport',{id:prepared.id},()=>{reviewArt(prepared);toast('PNG copy saved');});break;
 }
 case 'iconClear':
    hidePrompt();confirmBox(key?'Remove local preview?':'Remove this cover?','Only the local thumbnail is removed. Original images, project textures and Verse references stay unchanged.','Remove',()=>request('iconClear',{id:key}));break;
 case 'reviewImport':{
   const p=prepared;
   if(!p?.id)return true;
   promptBox(p.reuse?'Use the existing texture?':'Create a texture in Content?',`<div class="formStack"><p>UTM verifies the editor project before ${p.reuse?'checking the existing Texture2D.':'importing the prepared PNG.'}</p>
   ${pairList({Project:state.source,Target:p.target,Size:p.widthOut+' × '+p.heightOut})}
   ${notice('Undo changes the catalog reference only. A created asset remains in Content.','warn')}</div>`,p.reuse?'Verify existing':'Create texture',
   ()=>request('iconImport',{id:p.id},v=>toast(v.reuse?'Verified existing texture':v.localPreview?'Created Texture2D and updated the draft':'Texture created. Review the local preview separately.')));break;
 }
 default:return false;
 }
 return true;
}
