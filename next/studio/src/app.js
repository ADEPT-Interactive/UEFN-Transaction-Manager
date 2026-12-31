const $=s=>document.querySelector(s), $$=s=>[...document.querySelectorAll(s)];
const esc=s=>String(s??'').replace(/[&<>"']/g,x=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[x]));
const clone=x=>JSON.parse(JSON.stringify(x));
const count=n=>`<span class="count">${esc(n)}</span>`;
const fileName=s=>s?.split(/[\\/]/).pop()||'';
const stateName={project:'UEFN project',catalog:'Catalog file',example:'Example project',scratch:'Local draft',verse:'Managed source',snapshot:'Migration snapshot'};
const toastCopy={iconKeep:'Local artwork updated',iconClear:'Preview removed',applyBatch:'Batch applied as one draft edit',redo:'Draft edit restored',apply:'Changes applied to your draft',create:'Created in your draft',undo:'Last edit undone',store:'Storefront updated',remove:'Removed from draft',binding:'Device binding updated',sync:'Managed Verse saved with recovery',restore:'Original source restored',recoverDraft:'Earlier version loaded into your draft',export:'Catalog copy saved',exportVerse:'Verse copy saved',authorize:'One save permitted for 25 seconds',import:'Texture adopted',reload:'Source reloaded',agent:'Agent access updated',modules:'Generator configuration applied',applyPreset:'Preset applied to draft'};
const pages={changes:['split','Changes'],shop:['eye','Store preview'],audit:['audit','Economy audit'],bench:['tube','Test bench'],offers:['offers','Offers'],bundles:['box','Bundles'],stores:['store','Storefronts'],verse:['code','Verse studio'],checks:['shield','Validation'],editor:['plug','Editor'],agents:['agent','Agent access'],history:['history','Recovery'],settings:['settings','Settings'],projects:['folder','Projects']};
let state,rows=[],chosen='',page='offers',section='Details',query='',filter='All',sort='Catalog order',layout='list',inspected=false,viewMode='regular',lastFocus='';
let pending=false,seq=0,job=null,dialogAction=null,noticeTimeout,agentTick,conflict=null,code=null,assetReport=null,history=[],discovered=[],storeId='',currentStore=null,buffer=null;
const isReview=()=>state.migration==='review';
const reviewPages=new Set(['offers','bundles','stores','checks','verse','settings','shop','audit','bench','changes']);
const selected=()=>rows.find(r=>r.id===chosen);
const wide=()=>matchMedia('(min-width: 990px)').matches;
const focused=()=>state.catalog.storefrontMembership?.focused||[];
const refFor=r=>r.items?{bundleId:r.id}:r.parent?{entitlementId:r.parent,offerVerseKey:r.verseKey}:{entitlementId:r.id};
const matches=(ref,r)=>r && (ref.bundleId?ref.bundleId===r.id:ref.offerVerseKey?ref.entitlementId===r.parent&&(ref.offerVerseKey||'').toLowerCase()===(r.verseKey||'').toLowerCase():ref.entitlementId===r.id);
const fromRef=ref=>rows.find(r=>matches(ref,r));
const listed=r=>state.catalog.storefrontMembership?.allOffers?.some(ref=>matches(ref,r));
function rebuild(){
 rows=[...(state.catalog.entitlements||[]).flatMap(e=>[{...e,parent:undefined,kind:e.itemType==='durable'?'Durable':'Consumable'},...(e.alternateOffers||[]).map(a=>({...a,parent:e.id,kind:'Alternate'}))]),...(state.catalog.bundles||[]).map(b=>({...b,parent:undefined,items:b.items||[],kind:'Bundle'}))];
}
let studioPresented=false;
function post(op,args={}){
 window.ipc.postMessage(JSON.stringify({op,...args,revision:state?.revision,seq:++seq}));
}
function request(op,args={},after){
 if(job){toast('Wait for the current action to finish.');return;}
 job={op,seq:seq+1,after};
 const activeJob=job;
 $('#app').setAttribute('aria-busy','true');
 clearError();
 post(op,args);
 setTimeout(()=>{if(job===activeJob){document.body.classList.add('working');const el=$('#progress');if(el)el.textContent=({theme:'Saving theme…',appearance:'Saving appearance…',benchChange:'Saving checks…',benchMatrix:'Comparing cases…',compile:'Compiling saved Verse…',connect:'Checking the editor…',verifyAssets:'Checking editor textures…',sync:'Saving managed Verse…',import:'Verifying texture…'})[op]||'Working…';}},250);
}
function toast(message){
 const n=$('#notice');n.textContent=message;n.classList.add('visible');clearTimeout(noticeTimeout);
 noticeTimeout=setTimeout(()=>n.classList.remove('visible'),3000);
}
function clearError(){
 $('#alert').replaceChildren();
 const inline=$('#inlineError');if(inline)inline.replaceChildren();
 const error=$('#promptError');if(error)error.replaceChildren();
}
function errorMessage(raw){
 const tips={MISSING_EDITOR_ASSET:'Choose a texture in the selected project’s Content Browser.',EXPECTED_TEXTURE2D:'Choose a Texture2D, then copy its object path.',INVALID_TEXTURE_PATH:'Copy an object path ending in /Name.Name.',TARGET_EXISTS:'Use the existing texture expression or choose a new destination.',EDITOR_PROJECT_MISMATCH:'Select the same project in UTM and UEFN.'};
 return (tips[raw]?tips[raw]+'  ':'')+String(raw).replace(/^Error: /,'');
}
function showError(raw,fieldKey=""){
 const el=($('#prompt').open&&$('#promptError'))||$('#inlineError')||$('#alert');
 el.dataset.errorField=fieldKey;
 el.innerHTML=`<div class="alertLine">${icon('warning')}<span>${esc(errorMessage(raw))}</span><button aria-label="Dismiss error" data-do="clearError">${icon('exit',16)}</button></div>`;
 if(el.id==='inlineError'||el.id==='promptError')el.scrollIntoView({block:'nearest'});
}
window.addEventListener('error',e=>{showError('Interface error. '+e.message);if(!state)post('presented',{opening});});
function markPending(value=true){
 if(pending===value)return;
 pending=value;post('pending',{value});
 updateFooter();
}
function updateFooter(){
 const btn=$('#apply');if(btn)btn.disabled=!pending||!!conflict;
 const msg=$('#pendingMsg');if(msg)msg.textContent=pending?'Unapplied edits':state.dirty?'In your draft':'No changes';
 const reset=$('#reset');if(reset)reset.disabled=!pending;
}
function remember(){
 const a=document.activeElement;
 return {id:a?.id,action:a?.dataset.do,key:a?.dataset.k,scroll:$$('[data-scroll]').map(el=>[el.dataset.scroll,el.scrollTop])};
}
function restore(saved){
 if(!saved)return;
 for(const [key,top] of saved.scroll) {const el=$$('[data-scroll]').find(e=>e.dataset.scroll===key);if(el)el.scrollTop=top;}
 // A new modal owns its initial focus. Reusing a previous "confirm" button
 // here could move directly from Review changes to Apply to draft.
 if($('#prompt').open)return;
 const target=(saved.id&&document.getElementById(saved.id))||(saved.action&&$$('[data-do]').find(e=>e.dataset.do===saved.action&&e.dataset.k===saved.key));
 target?.focus({preventScroll:true});
}
function statusTick(value){
 state.agent=value;
 const el=$('#session');if(el){
   const active=el.contains(document.activeElement)?document.activeElement.dataset.do:'';
   el.innerHTML=sessionStatus();if(active)el.querySelector('[data-do="'+active+'"]')?.focus({preventScroll:true});
 }
 const led=$('#accessLed');if(led)led.classList.toggle('lit',!!value?.activities.length);
 clearTimeout(agentTick);
 if(value?.activities.length||value?.approved)agentTick=setTimeout(()=>post('status'),1500);
}
window.receive=message=>{
 const {op,value,error,cancelled}=message;
 if(op==='ready'&&studioPresented){announceStudio();return;}
 if(op==='drag'||op==='incoming'){receiveFile(message);return;}
 if(op==='lint'){receiveLint(message);return;}
 if(op==='observation'){acceptObservation(message);return;}
 if(op==='closing'){closeApp();return;}
 if(op==='status'){if(state)statusTick(value);return;}
 if(op==='agentChange'){
    if($('#navigator').open)closeFinder();
    if(pending||$('#prompt').open){conflict=message.state;showError('The shared draft changed. Keep your inputs for reference or reload the current draft.');updateFooter();return;}
    const saved=remember();state=message.state;resetChecks();loadGallery(state);rebuild();resetLab(false);resetChanges(false);buffer=null;code=null;currentStore=null;assetReport=null;render();restore(saved);refreshLab();loadChanges();if(page==='verse')request('preview');if(page==='history'&&!job)request('history');if(state.localDrafts.error)showError('Local recovery · '+state.localDrafts.error);else toast('Agent updated the shared draft');return;
 }
 const previous=state?.revision;
 const after=job?.after,nextPage=job?.nextPage;
 $('#app').setAttribute('aria-busy','false');
 document.body.classList.remove('working');job=null;
 if(op==='theme'&&state&&(error||cancelled||!message.state))paintTheme(state.theme);
 if(cancelled)return;
 if(error&&state){
    if(message.state&&message.state.revision!==previous){conflict=message.state;updateFooter();}
    if(['connect','compile','verifyAssets','inspectLog','inspectReply'].includes(op)){
       if(message.state){state.editor=message.state.editor;state.monitor=message.state.monitor;scheduleObservation();}
       if(!op.startsWith('inspect'))textureReceipt=null;
       recordConnection(op,value,error);render();
    }
    showError(op==='theme'?'Could not save the theme. Your previous choice is still in use. '+error:error,op==='pricePlan'?'pricePlan':'');return;
 }
 if(!message.state){if(error)showError(error);return;}
 if(op==='appearance'&&state&&message.state.revision===state.revision&&page!=='settings'){
   state.appearance=message.state.appearance;state.runtime=message.state.runtime;
   applyPreferences();
   if(state.appearance.zoom!==state.runtime.zoom)showError('Your system web view couldn’t change the view size.');
   else toast('View size · '+state.appearance.zoom+'%');
   return;
 }
 if(op.startsWith('guide')&&previous===message.state.revision){if(after)after(value);return;}
 state=message.state;rebuild();
 const switched=['ready','localOpen','new','example','open','reload','recent','project','home','useDetected','targetFile'].includes(op);
 loadGallery(state,switched);
 if(previous!==state.revision||switched){
    pending=false;conflict=null;buffer=null;assetReport=null;currentStore=null;code=null;
 }
 if(switched||previous!==state.revision){textureReceipt=null;resetChecks();resetLab(switched);resetChanges(switched);}
 if(switched){
    returnToChecks=false;page=state.mode==='home'?'home':'offers';chosen=state.selection;query='';filter='All';section='Details';inspected=false;
    storeId='';codeView='source';apiQuery='';apiSelected='';codeQuery='';editorConfig={prefix:'',log:'',pid:''};history=[];recoveryFilter='all';connectionLog=[];connectionView='latest';diagnosis=null;discovered=[];viewMode='regular';
 }
 if(op==='create'||op==='remove'||op==='applyPreset'){chosen=state.selection;section='Details';query='';filter='All';}
 if(['apply','store','discard','create'].includes(op)){pending=false;buffer=null;currentStore=null;}
 if(op==='preview')code=value;
 if(op==='history')history=value;
 if(['iconKeep','iconClear','iconImport'].includes(op))prepared=null;
 if(op==='discover')discovered=value;
 if(op==='inspect')assetReport=value;
 if(op==='verifyAssets')textureReceipt={...value,revision:state.revision};
 if(['connect','compile'].includes(op))textureReceipt=null;
 scheduleObservation();
 recordConnection(op,value,'');
 const saved=switched||op==='create'?null:remember();
 if($('#prompt').open)hidePrompt();
 if(after)after(value);
 render();
 restore(saved);
 if(error)showError(error);
 else if(state.localDrafts.error&&(previous!==state.revision||op==='retainDraft'))showError('Local recovery · '+state.localDrafts.error);
 if(toastCopy[op])toast(toastCopy[op]);
 if(op==='ready'){studioPresented=true;announceStudio();}
 if(op==='preview')requestAnimationFrame(()=>{if($('#codeText'))post('presented',{verse:true});});
 if(op==='agent'||op==='authorize')statusTick(state.agent);
 if(nextPage&&!job){navigate(nextPage);return;}
 if(!job&&(previous!==state.revision||switched)){
    if(page==='history'&&state.managed)request('history');else{refreshLab();loadChanges();}
 }
};
function btn(action,label,glyph='',cls='',key='',extra=''){
 return `<button type="button" class="btn ${cls}" ${extra.includes("aria-label")?"":`aria-label="${esc(label)}"`} data-do="${action}" data-k="${esc(key)}" ${extra}>${glyph?icon(glyph,17):''}<span>${esc(label)}</span></button>`;
}
function tool(action,label,glyph,key='',extra=''){
 return `<button type="button" class="tool" aria-label="${esc(label)}" title="${esc(label)}" data-do="${action}" data-k="${esc(key)}" ${extra}>${icon(glyph)}</button>`;
}
const badge=(word,cls='')=>`<span class="badge ${cls}">${esc(word)}</span>`;
function blank(glyph,title,text,actions=''){
 return `<div class="blank"><span class="well">${icon(glyph,28)}</span><h2>${esc(title)}</h2><p>${esc(text)}</p><div class="line wrap">${actions}</div></div>`;
}
function notice(text,cls=''){
 return `<div class="hint ${cls}">${icon(cls==='warn'?'warning':'info',17)}<span>${esc(text)}</span></div>`;
}
function navItem(id){
 if(isReview()&&!reviewPages.has(id))return '';
 const [glyph,label]=pages[id], errors=state.validation.issues.length;
 const n=id==='checks'&&errors?count(errors):id==='history'&&state.localDrafts.count?count(state.localDrafts.count):id==='agents'?`<i id="accessLed" class="dot ${state.agent?.activities.length?'lit':''}"></i>`:'';
 return `<button data-do="navigate" data-k="${id}" aria-label="${label}" title="${label}" class="navItem ${id===page?'selected':''}" ${id===page?'aria-current="page"':''}>${icon(glyph,19)}<span>${label}</span>${n}</button>`;
}
function sidebar(){
 const group=(name,ids)=>`<div class="navGroup"><h3>${name}</h3>${ids.map(navItem).join('')}</div>`;
 return `<aside id="rail">
    <button class="brand" data-do="${isReview()?'transfer':'home'}" aria-label="${isReview()?'Review UTM transfer':'UEFN Transaction Manager home'}">${mark}<span><b>UEFN</b>Transaction Manager</span></button>
    <button class="project" data-do="${isReview()?'transfer':'navigate'}" data-k="projects" aria-label="${isReview()?'Review project transfer':'Switch project'}" title="${isReview()?esc(state.targetFile)+' · Transfer details':esc(state.label)+' · Switch project'}"><span class="terrain">${scene()}</span><span class="projectText"><b class="cut">${esc(isReview()?state.targetFile:state.label)}</b><small>${stateName[state.mode]}</small></span>${icon(isReview()?'shield':'switch',15)}</button>
    <nav aria-label="Workspace">${group('Catalog',['offers','bundles','stores','changes'])}${group('Test locally',['shop','audit','bench'])}${group('Development',['verse','checks','editor','agents'])}</nav>
    <div class="railBottom">${navItem('history')}${navItem('settings')}
       <button class="navItem" data-do="shortcuts" aria-label="Keyboard shortcuts" title="Keyboard shortcuts · F1">${icon('keyboard',19)}<span>Shortcuts</span><kbd>F1</kbd></button>
    </div>
 </aside>`;
}
function toolbar(){
 const linked=state.mode==='project', ok=checkedNow(), busy=state.agent?.activities.length;
 const subtitle=linked?(ok?'Editor verified':state.editor?.ok?'Recheck editor':state.editor?'Check failed':'Check editor'):'Offline';
 return `<header class="toolbar">
    <div class="line toolbarStart">
      ${isReview()?`<span class="status">${icon('shield',16)} Snapshot</span>`:`<button class="status ${ok?'ok':''}" data-do="navigate" data-k="editor" title="Editor status"><i class="dot"></i>${esc(subtitle)}${icon('down',13)}</button>`}
      <span class="hair"></span>
      <button data-do="navigate" data-k="changes" title="Review changed fields and Verse" class="draftState ${state.dirty?'changed':''}">${icon(state.dirty?'pen':busy?'agent':'done',16)} ${isReview()?'Read only':state.dirty?state.localDrafts.saved?'Saved locally':state.changed?'Draft changes':'Copy exported':busy?'Agent active':linked?'Up to date':state.mode==='example'?'Example catalog':'Local catalog'}</button>
    </div>
    <div class="line actions"><button type="button" class="findButton" data-do="finder" title="Quick find · Ctrl+K" aria-label="Find an offer, project or action" aria-keyshortcuts="Control+K">${icon('search',16)}<span>Quick find</span><kbd>Ctrl K</kbd></button>${isReview()?btn('close','Return to 4.x','back',code?'primary':'secondary'):`${tool('undo','Undo draft edit · Ctrl+Z','undo','',state.canUndo?'':'disabled')}
      ${tool('export','Export catalog copy · Ctrl+S','export')}
      <span class="hair"></span>
      ${btn('navigate','View Verse','code','quiet','verse')}
      ${state.managed?btn('sync','Sync draft','cloud','secondary','',state.unsynced?'':'disabled'):btn('open','Open project','folder','secondary')}
      ${linked?tool('compile',state.projectOptions.workflow?'Compile saved Verse · F7':'Compile is off in Settings','play','',state.projectOptions.workflow?'':'disabled'):''}`}
    </div>
 </header>`;
}
function filtered(){
 const term=query.toLowerCase().trim();
 const branch=rows.filter(r=>page==='bundles'?r.items:!r.items);
 const out=branch.filter(r=>(filter==='All'||r.kind===filter)&&[r.name,r.verseKey,r.shortDescription,r.iconTexture].join(' ').toLowerCase().includes(term));
 if(sort==='Name')out.sort((a,b)=>(a.name||'').localeCompare(b.name||''));
 if(sort==='Lowest price')out.sort((a,b)=>a.priceVBucks-b.priceVBucks);
 if(sort==='Highest price')out.sort((a,b)=>b.priceVBucks-a.priceVBucks);
 return out;
}
function money(row){
 return `<span class="money" aria-label="${esc(row.priceVBucks)} V-Bucks">${buck}${Number(row.priceVBucks).toLocaleString('en-US')}</span>`;
}
function storeCount(r){
 const total=Number(!!listed(r))+focused().filter(s=>s.entries?.some(ref=>matches(ref,r))).length;
 return total;
}
function itemRows(){
 const result=filtered();
 if(!result.length){
   if(query||filter!=='All')return blank('search','No matches','Try another search or clear your filters.',btn('clearFilter','Clear filters'));
   const bundle=page==='bundles';
   if(bundle&&!rows.length)return blank('box','Add an offer first','Bundles need at least one item.',btn('navigate','Go to offers','offers','primary','offers'));
   return blank(bundle?'box':'offers',bundle?'Create your first bundle':'Start your catalog',bundle?'Group offers and choose quantities or calculate them at runtime.':'Add an entitlement, set a price and review the Verse generated for your island.',isReview()?'':btn('newOffer',bundle?'New bundle':'New offer','plus','primary'));
 }
 return `<div class="rowArea ${layout}" role="group" aria-label="Catalog results">
 ${layout==='list'?`<div class="columnNames" aria-hidden="true"><span>${page==='bundles'?'Bundle':'Offer'}</span><span class="kind">${page==='bundles'?'Contents':'Type'}</span><span class="shops">Storefronts</span><span>Price</span><i></i></div>`:''}
 ${result.map((r,index)=>{
    const selected=chosen===r.id;
    const rowIssues=state.validation.issues.filter(x=>x.id===r.id);
    const caption=r.items?`${r.items.length} items`:r.kind;
    const hint=r.parent?`For ${rows.find(x=>x.id===r.parent)?.name}`:r.verseKey;
    const stores=storeCount(r);
    const summary=[r.name,caption,hint,r.priceVBucks+' V-Bucks',stores+' '+(stores===1?'storefront':'storefronts'),r.dynamicOffer?.priceBehavior==='runtime'?'Runtime price':'',rowIssues.length?rowIssues.length+' validation '+(rowIssues.length===1?'issue':'issues'):''].filter(Boolean).join(', ');
    return `<button type="button" data-do="select" aria-label="${esc(summary)}" class="offer ${selected?'current':''}" data-k="${esc(r.id)}" aria-pressed="${selected}" tabindex="${chosen===r.id||index===0&&!result.some(x=>x.id===chosen)?0:-1}">
      <span class="offerLabel">${art(r)}
        <span class="offerName"><span class="line"><b class="cut">${esc(r.name)}</b>${r.dynamicOffer?.priceBehavior==='runtime'?`<span class="dynamic" title="Runtime price">${icon('bolt',14)}</span>`:''}${rowIssues.length?icon('warning',14):''}</span><small class="cut">${esc(hint)}</small></span>
      </span>
      <span class="kind ${r.kind}">${esc(caption)}</span>
      <span class="shops" title="Storefronts containing this offer">${icon('store',14)} ${stores||'None'}</span>
      ${money(r)}
      <span class="reveal">${icon('right',15)}</span>
    </button>`;
 }).join('')}
 </div>`;
}
function catalogPage(){
 const bundles=page==='bundles', branch=rows.filter(r=>!!r.items===bundles);
 if(!branch.some(r=>r.id===chosen))chosen=branch[0]?.id||'';
 const r=selected();
 const name=bundles?'Bundles':'Offers';
 return `<div class="catalog ${inspected&&r?'inspected':''} ${r?'':'noSelection'}">
 <section class="collection" aria-label="${name}">
    <div class="collectionHead">
      <div class="line spread titleLine"><h1>${name} ${count(branch.length)}</h1>${isReview()?'':btn('newOffer',bundles?'New bundle':'New offer','plus','primary','',bundles&&!rows.length?'disabled':'')}</div>
      <div class="line find">
         <label class="search">${icon('search',18)}<input id="search" aria-label="Search ${name.toLowerCase()}" placeholder="Search ${name.toLowerCase()} or Verse keys" value="${esc(query)}" autocomplete="off"><kbd>Ctrl F</kbd></label>
         ${tool('sort','Sort by · '+sort,'order')}
         <div class="switcher" aria-label="Layout">${tool('layout','List view','list','list',`aria-pressed="${layout==='list'}"`)}${tool('layout','Card view','grid','grid',`aria-pressed="${layout==='grid'}"`)}</div>
      </div>
      ${bundles?'':`<div class="line filters" aria-label="Offer type">${['All','Durable','Consumable','Alternate'].map(t=>`<button data-do="filter" data-k="${t}" aria-pressed="${filter===t}">${t} ${count(t==='All'?branch.length:branch.filter(r=>r.kind===t).length)}</button>`).join('')}</div>`}
    </div>
    <div class="results" id="results" data-scroll="catalog">${itemRows()}</div>
    <div class="resultsFoot"><span id="showing">${filtered().length} of ${branch.length} ${name.toLowerCase()}</span><span>${icon('up',13)}${icon('down',13)} Select · Enter to edit</span></div>
 </section>
 ${r?inspector(r):''}</div>`;
}
function render(){
 applyPreferences();
 document.documentElement.dataset.theme=themeColor(job?.previewTheme||state.theme);
 const app=$('#app');
 app.className=page==='home'?'home':'workspace';
 if(page==='home'){app.innerHTML=welcome();return;}
 app.classList.toggle('reviewing',isReview());
 const banner=transferBanner();
 app.dataset.page=page;
 const body=['offers','bundles'].includes(page)?catalogPage():otherPage();
 app.innerHTML=`${sidebar()}<div id="surface">${toolbar()}${banner}${draftSuggestion()}<main id="main" tabindex="-1">${body}</main></div><span id="progress" role="status"></span>`;
 updateFooter();
 if(page==='verse'&&code)paintCode();
 if(page==='stores')updateStoreView();
 if($('#offerForm'))paintInspectorChecks();
 observeGraph();updateCheckedTime();
}
function refreshRows(){
 $('#results').innerHTML=itemRows();
 $('#showing').textContent=filtered().length+' of '+rows.filter(r=>!!r.items===(page==='bundles')).length+' '+page;
}
function selectRow(id,focus=false,browse=false){
 guard(()=>{
    chosen=id;section='Details';inspected=!browse;buffer=null;
    const top=$('#results')?.scrollTop;render();
    $('#results').scrollTop=top;
    const row=$('.offer.current');row?.scrollIntoView({block:'nearest'});
    (focus||(!wide()&&!browse)?$('#offerName')||$('#backToList'):row)?.focus({preventScroll:true});
 });
}
function navigate(id){
 if(!pages[id]||id===page)return;
 if(isReview()&&!reviewPages.has(id)){toast('Read-only snapshot. Return to 4.x for other projects.');return;}
 guard(()=>{
    $('#notice').classList.remove('visible');
    if(id==='changes')resetChanges(false);
    returnToChecks=false;page=id;query='';filter='All';section='Details';inspected=false;buffer=null;currentStore=null;
    render();$('#main')?.focus({preventScroll:true});
    refreshLab();loadChanges();
    if(id==='verse'&&!code)request('preview');
    if(id==='history'&&state.managed)request('history');
 });
}
function promptBox(title,content,accept,run,style='primary',cancel='Cancel'){
 const el=$('#prompt');
 if(!el.open)lastFocus=document.activeElement;
 dialogAction=run;
 el.innerHTML=`<div class="dialogHead"><h2 id="question">${esc(title)}</h2>${tool('cancel','Close dialog','exit')}</div><div class="dialogBody">${content}<div id="promptError" role="alert"></div></div>${accept?`<div class="dialogFoot">${btn('cancel',cancel,'','quiet')}${btn('confirm',accept,'',style)}</div>`:''}`;
 el.setAttribute('aria-labelledby','question');
 if(!el.open)el.showModal();
 (el.querySelector('[autofocus]')||el.querySelector('input,select')||el.querySelector('button'))?.focus();
}
function hidePrompt(){
 dismissMatrixReview();
 const el=$('#prompt');if(el.open)el.close();el.classList.remove('reviewDialog','artDialog','dropDialog','guideDialog','regionDialog','packageDialog','offerDialog','transferDialog');dialogAction=null;
 let origin=lastFocus;
 if(origin&&!origin.isConnected&&origin.dataset?.do){
    origin=$$('#app [data-do]').find(b=>b.dataset.do===origin.dataset.do&&b.dataset.k===origin.dataset.k&&!b.disabled&&b.getClientRects().length);
 }
 origin?.focus?.({preventScroll:true});lastFocus=null;
}
function confirmBox(title,detail,accept,run,danger=false){
 promptBox(title,`<p>${esc(detail)}</p>`,accept,()=>{hidePrompt();run();},danger?'danger':'primary');
}
function discard(next){
 if(conflict){state=conflict;conflict=null;rebuild();resetLab(false);resetChanges(false);code=null;currentStore=null;assetReport=null;}
 buffer=null;currentStore=null;markPending(false);next();
}
function guard(next,leave=false){
 if($('#runtime[data-changed]')){
    confirmBox('Discard runtime edits?','The price or quantities you entered have not been applied. Cancel to keep editing or choose Set inputs before leaving.',
       'Discard inputs',()=>{resetRuntimeInputs();guard(next,leave);},true);
    return;
 }
 if(pending||conflict||(leave&&(state.changed||state.agent))){
    confirmBox(leave?'Leave this workspace?':'Discard pending edits?',leave?leavingCopyNotice():'The changes in this panel have not been applied to your draft.',leave?'Leave workspace':'Discard changes',()=>discard(next),true);
 }else next();
}
function closeApp(){
 if(job){toast('Finish the current action before closing.');return;}
 if($('#navigator').open)closeFinder();
 guard(()=>request('close'),true);
}
function actions(action,key,el){
 if(job&&action!=='clearError'){
    if(action==='navigate'&&['changes','lab','history','preview','inspect','diagnose','theme'].includes(job.op)){
       job.nextPage=key;return;
    }
    toast('An action is in progress.');return;
 }
 switch(action){
   case 'finder':openFinder();break;
   case 'transfer':transferDetails();break;
   case 'acceptDrop':acceptFile(key);break;
   case 'clearError':clearError();break;
   case 'cancel':cancelFile();cancelArtwork();hidePrompt();break;
   case 'confirm':dialogAction?.();break;
   case 'close':closeApp();break;
   case 'home':if(isReview())closeApp();else switchProject('home');break;
   case 'navigate':navigate(key);break;
   case 'open':case 'new':case 'example':case 'reload':case 'recent':case 'project':
      if(!isReview())switchProject(action,{index:Number(key)});break;
   case 'select':selectRow(key);break;
   case 'back':guard(()=>{inspected=false;render();$$('.offer').find(e=>e.dataset.k===chosen)?.focus();});break;
   case 'filter':case 'layout':case 'clearFilter':case 'sortBy':guard(()=>{
      if(action==='layout')layout=key;
      if(action==='filter')filter=key;
      if(action==='clearFilter'){query='';filter='All';}
      if(action==='sortBy'){hidePrompt();sort=key;}
      const first=filtered()[0];
      if(first&&!filtered().some(r=>r.id===chosen)){chosen=first.id;buffer=null;section='Details';}
      render();$$('[data-do]').find(b=>b.dataset.do===action&&b.dataset.k===key)?.focus();
   });break;
   case 'sort':promptBox('Sort catalog',`<div class="choiceList">${['Catalog order','Name','Lowest price','Highest price'].map(n=>btn('sortBy',n,n===sort?'check':'order','quiet',n)).join('')}</div>`);break;
   case 'export':case 'exportVerse':case 'redo':case 'undo':guard(()=>request(action));break;
   case 'sync':guard(()=>confirmBox(state.first?'Create managed Verse?':'Save managed Verse?',(!rows.length?'This creates an empty device scaffold. Add an entitlement before testing a purchase flow.':state.first?'This creates the first managed file in the selected project. Referenced textures need an editor check.':'UTM will back up the current file and refuse to replace a changed source.')+' '+state.managed,'Sync draft',()=>request('sync')));break;
   default:if(!preferencesAction(action,key)&&!watchAction(action)&&!checkAction(action,key,el)&&!artworkAction(action,key)&&!developmentAction(action,key)&&!reviewAction(action,key,el)&&!labAction(action,key,el)&&!inspectorAction(action,key,el))pageAction(action,key,el);
 }
}
// A success message should never cover the next action or its keyboard focus.
function dismissSuccess(){
 const n=$('#notice');if(n?.classList.contains('visible')){n.classList.remove('visible');clearTimeout(noticeTimeout);}
}
document.addEventListener('keydown',dismissSuccess,true);
document.addEventListener('click',e=>{
 dismissSuccess();
 const button=e.target.closest('[data-do]');if(button&&!button.disabled)actions(button.dataset.do,button.dataset.k||'',button);
});
document.addEventListener('input',e=>{
 const el=e.target;
 if(el.id==='search'){query=el.value;refreshRows();return;}
 if(el.id==='verseSearch'){paintCode();return;}
 if(el.closest('#offerForm'))editInput(el);
 if(el.closest('#storeEditor'))storeInput(el);
});
document.addEventListener('keydown',e=>{
 const mod=e.ctrlKey||e.metaKey, key=e.key.toLowerCase(),el=e.target;
 if(!state||e.isComposing)return;
 if($('#navigator').open){finderKey(e);return;}
 if($('#prompt').open){
    if(regionKey(e))return;
    if(e.key==='Enter'&&el.matches('input')&&dialogAction){e.preventDefault();dialogAction();}
    return;
 }
 const run=(a,k='')=>{e.preventDefault();actions(a,k);};
 if(mod&&['+','=','-','0'].includes(key)&&!isReview()){
    e.preventDefault();
    if(!job)changeZoom(key==='0'?0:key==='-'?-1:1);
    return;
 }
 if(mod&&key==='k')return run('finder');
 if(e.key==='F1')return run('shortcuts');
 if(e.key==='F7'&&!isReview())return run('compile');
 if(mod&&key==='o')return run('open');
 if(mod&&key==='s'&&!isReview())return run(e.shiftKey?'localSave':'export');
 if(mod&&key==='n'&&!isReview()&&['offers','bundles','stores','home'].includes(page))return run(page==='home'?'new':page==='stores'?'newStore':'newOffer');
 if(mod&&key==='f'){e.preventDefault();($('#matrixSearch')||$('#checkSearch')||$('#search')||$('#verseSearch')||$('#apiSearch'))?.focus();return;}
 if(mod&&e.key==='Enter'&&pending)return run(page==='stores'?'applyStore':'apply');
 if(mod&&['z','y'].includes(key)&&!el.matches('input,textarea')&&!isReview())return run(key==='y'||e.shiftKey?'redo':'undo');
 if(e.key==='Escape'){
    if($('#alert').textContent){clearError();return;}
    if(el.id==='search'&&query){el.value='';query='';refreshRows();return;}
    if(casePage&&page==='bench'&&el.closest('.caseBrowser'))return;
    if(pending)return run('reset');
    if(inspected&&!wide())return run('back');
 }
 if(el.matches('.offer')){
    const all=$$('.offer'),index=all.indexOf(el);
    if(e.key==='Enter'){e.preventDefault();selectRow(el.dataset.k,true);return;}
    const columns=layout==='grid'?Math.max(1,all.filter(b=>b.offsetTop===all[0].offsetTop).length):1;
    const jump=columns*Math.max(1,Math.floor($('#results').clientHeight/Math.max(el.offsetHeight,1))-1);
    const next={ArrowDown:index+columns,ArrowUp:index-columns,ArrowRight:index+1,ArrowLeft:index-1,Home:0,End:all.length-1,PageDown:Math.min(all.length-1,index+jump),PageUp:Math.max(0,index-jump)}[e.key];
    if(next!==undefined){e.preventDefault();if(all[next]&&next!==index)selectRow(all[next].dataset.k,false,true);}
 }
});
$('#prompt').addEventListener('cancel',e=>{e.preventDefault();if(!job){cancelFile();cancelArtwork();hidePrompt();}});

matchMedia('(prefers-color-scheme: light)').addEventListener('change',e=>{if((job?.previewTheme||state?.theme)==='system')document.documentElement.dataset.theme=e.matches?'light':'dark';});
matchMedia('(min-width: 990px)').addEventListener('change',()=>{
 if($('#results')){
    if(pending&&!wide()){inspected=true;$('.catalog').classList.add('inspected');}
    refreshRows();
 }
});
