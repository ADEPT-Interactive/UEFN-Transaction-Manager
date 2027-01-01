// Switching is committed on a successful host response. In particular the
// operating system's Cancel button must keep an unapplied inspector alive.
function leavingCopyNotice(){
 return [pending?'Unapplied inspector fields will be lost.':'',
    state.localDrafts.saved?'Applied edits are in Recovery. Project Verse is unchanged.':state.changed?'Unsaved changes will be lost.':'',
    state.agent?'Agent access to this project will end.':''].filter(Boolean).join(' ');
}
function switchProject(op,args={}){
 if(isReview())return;
 const execute=()=>request(op,{...args,replaceAfterOpen:true});
 if(conflict){
   showError('The shared draft changed. Review the current revision before switching projects.');return;
 }
 if(!pending&&!state.changed&&!state.agent){execute();return;}
 const warning=leavingCopyNotice();
 confirmBox('Leave this workspace?',warning+' Your draft stays here if the new file can’t open.','Leave workspace',execute,true);
}

let fileOffer=null,dragTimeout;
function cancelFile(){
 if(fileOffer)post('cancelDrop');
 fileOffer=null;
}
function receiveFile(m){
 const hint=$('#dropHint');
 clearTimeout(dragTimeout);hint.hidden=true;
 if(!state||isReview()||job||$('#navigator').open||$('#prompt').open||conflict){
   if(m.op==='incoming'){cancelFile();post('cancelDrop');toast('Finish the current action and drop the file again.');}
   return;
 }
 if(m.op==='drag'){
   if(m.value){
     hint.innerHTML=`<div>${icon('folder',32)}<div><b>Drop one file to review</b><p>Project, catalog, patch, artwork, backup or log</p></div></div>`;
     hint.hidden=false;dragTimeout=setTimeout(()=>{hint.hidden=true;},15000);
   }
   return;
 }
 if(m.error){showError(m.error);return;}
 if(m.revision!==state.revision){post('cancelDrop');showError('The draft changed. Drop the file again.');return;}
 const options=[];
 const action=(key,glyph,label,detail)=>options.push(`<button class="fileAction" type="button" data-do="acceptDrop" data-k="${key}"><span class="fileGlyph">${icon(glyph,20)}</span><span class="grow"><b>${esc(label)}</b><small>${esc(detail)}</small></span>${icon('right',16)}</button>`);
 const authoring=state.mode!=='home'&&state.mode!=='snapshot';
 if(m.kind==='image'&&authoring){
    if(selected())action('icon','image','Preview on '+(selected().name||selected().verseKey),'Inspect size, alpha and placement before using it.');
    action('cover','folder','Preview as project cover','Local project art. No editor import.');
 }else if(m.kind==='json'){
    if(authoring){
       action('patchPlan','split','Review proposed changes','Compare a JSON operations array with this draft.');
       action('preset','layers','Compare catalog','Review a preset, replacements and retired keys.');
    }
    action('open','file','Open as a separate catalog','Leave this workspace and read the selected file.');
 }else if(m.kind==='log'&&authoring){
    action('inspectLog','plug','Inspect saved editor log','Check the most recent project state without connecting.');
 }else if(m.kind==='backup'&&state.managed){
    action('restoreFile','history','Compare with current source','Check the backup and choose a recovery option.');
 }else if(['project','source','snapshot'].includes(m.kind)){
    action('open','folder',({project:'Open UEFN project',source:'Read managed Verse',snapshot:'Inspect migration snapshot'})[m.kind],'Read the local catalog. No editor session starts.');
 }
 if(!options.length){post('cancelDrop');showError(m.kind==='backup'?'Open the project or managed file this backup belongs to first.':'Open a local draft or project before dropping this type of file.');return;}
 fileOffer={...m,id:chosen};
 promptBox('Review dropped file',`<div class="incomingName">${icon('file',18)}<bdi>${esc(m.file)}</bdi></div><div class="fileActions">${options.join('')}</div><p class="dropNote">${icon('shield',15)}Select a review to read this file. Nothing is applied automatically.</p>`);
 $('#prompt').classList.add('dropDialog');
 $('.fileAction')?.focus();
}
function acceptFile(key){
 const info=fileOffer;
 fileOffer=null;hidePrompt();
 if(!info||info.revision!==state.revision||conflict){post('cancelDrop');showError('The draft changed. Drop the file again.');return;}
 const args={ticket:info.ticket};
 if(key==='open'){switchProject('open',args);return;}
 if(pending){post('cancelDrop');showError('Apply or reset your pending edits, then drop the file again.');return;}
 if(key==='icon'||key==='cover')request('iconPick',{...args,id:key==='cover'?'':info.id},reviewArt);
 else if(key==='inspectLog')request(key,args,()=>{page='editor';connectionView='latest';});
 else if(key==='preset')request(key,args,presetReview);
 else if(key==='patchPlan')request(key,args,previewBatch);
 else if(key==='restoreFile')request(key,args,recoveryComparison);
}

let candidates=[],results=[],currentResult=0,finderFocus;
function openFinder(){
 const dlg=$('#navigator');
 if(dlg.open||$('#prompt').open||job)return;
 candidates=[];finderFocus=document.activeElement;
 const add=(title,detail,glyph,group,go,terms='',record=null)=>candidates.push({title,detail,glyph,group,go,record,query:(title+' '+detail+' '+terms+' '+group).toLocaleLowerCase()});
 const invoke=(a,k)=>()=>actions(a,k||'');
 const start=page==='home';
 const prior=!start?['checks','shop','changes','audit','bench','verse']:[]; 
 if(state.migration)add('Transfer details','Compare the saved file and project settings','shield','Action',invoke('transfer'),'migration 4.x backup');
 if(!isReview()){
    if(start)add('Open project or file','Ctrl O','folder','Action',invoke('open'),'browse import');
    if(start)add('New catalog','Ctrl N','plus','Action',invoke('new'));
    if(start)add('Explore the example catalog','Local workspace','offers','Action',invoke('example'),'sample');
 }
 if(!start){
    for(const key of [...prior,...Object.keys(pages).filter(p=>!prior.includes(p))]){
       if(isReview()&&!reviewPages.has(key))continue;
       const extra={checks:'errors warnings fixes lint',agents:'MCP SDK CLI assistant',changes:'compare diff review batch undo',bench:'simulate purchase checkout matrix QA duplicate restore',shop:'preview player scenarios ownership price',audit:'dependency graph value discounted pricing',history:'backup restore',editor:'diagnostic status connect workflow UEFN compile',verse:'generate code examples api',projects:'switch project location',stores:'lists groups'};
       add(pages[key][1],key===page?'Current view':key==='checks'&&state.validation.issues.length?state.validation.issues.length+' issues':'Go to page',pages[key][0],'Page',invoke('navigate',key),extra[key]||'');
    }
    for(const r of rows){
      add(r.name||r.verseKey||r.id,r.verseKey||r.id,'offers',r.kind,()=>guard(()=>{
         page=r.items?'bundles':'offers';query='';filter='All';returnToChecks=false;currentStore=null;selectRow(r.id,true);
      }),[r.id,r.iconTexture,r.priceVBucks,r.parent,rows.find(x=>x.id===r.parent)?.name].join(' '),r);
    }
    for(const s of focused()){
       add(s.name||s.verseKey,s.verseKey,'store','Storefront',()=>guard(()=>{
          page='stores';storeId=s.id;currentStore=null;render();$('#main').focus({preventScroll:true});
       }),s.id);
    }
    if(!isReview()){
       add('Open project or file','Ctrl O','folder','Action',invoke('open'),'browse');
       add('Edit multiple prices','Review adjustments','split','Action',invoke('batchPrices'),'bulk batch cost V-Bucks');
       add('Import changes','Compare a preset or patch','layers','Action',invoke('openImport'),'JSON operations');
       add('Export catalog copy','Ctrl S','export','Action',invoke('export'),'JSON save');
       if(state.canUndo)add('Undo draft edit','Ctrl Z','undo','Action',invoke('undo'));
       if(state.canRedo)add('Redo draft edit','Ctrl Y','redo','Action',invoke('redo'));
       for(const [where,kind,title] of [['offers','durable','New offer'],['bundles','bundle','New bundle'],['stores','focused','New storefront']]){
           if(kind==='bundle'&&!rows.length)continue;
           add(title,'Create in draft','plus','Action',()=>guard(()=>{page=where;query='';filter='All';render();createPrompt(kind);}), 'add create');
       }
    }
 }
 if(!isReview()){
   for(const [i,p] of state.recent.entries())add(fileName(p),p,'folder','Recent',invoke('recent',String(i)),'project');
 }
 add('Keyboard shortcuts','F1','keyboard','Help',invoke('shortcuts'));
 dlg.innerHTML=`<div class="findBox">${icon('search',21)}<input id="queryAll" autocomplete="off" role="combobox" aria-label="Search offers, pages, actions and projects" aria-expanded="true" aria-controls="found" aria-autocomplete="list" placeholder="Find an offer, Verse key, page or action…"><button type="button" class="tool" id="endFinder" aria-label="Close quick find">${icon('exit',18)}</button></div>
 <div id="found" role="listbox" aria-label="Search results"></div>
 <div class="finderFoot"><span role="status" id="findCount"></span><span><kbd>↑</kbd><kbd>↓</kbd> Navigate</span><span><kbd>Enter</kbd> Open</span><span><kbd>Esc</kbd> Close</span></div>`;
 $('#endFinder').onclick=closeFinder;
 dlg.oncancel=e=>{e.preventDefault();closeFinder();};
 $('#queryAll').oninput=refreshFinder;
 $('#found').onclick=e=>{const item=e.target.closest('[role=option]');if(item)chooseResult(Number(item.dataset.index));};
 dlg.showModal();refreshFinder();$('#queryAll').focus();
}
function refreshFinder(){
 const term=$('#queryAll').value.trim().toLocaleLowerCase(),parts=term.split(/\s+/);
 const match=candidates.filter(c=>parts.every(part=>c.query.includes(part)));
 if(term){
    const rank=entry=>{const s=entry.title.toLocaleLowerCase();return s===term?0:s.startsWith(term)?1:s.includes(term)?2:entry.detail.toLocaleLowerCase().startsWith(term)?3:4;};
    match.sort((a,b)=>rank(a)-rank(b));
 }
 results=match.slice(0,80);currentResult=0;
 $('#found').innerHTML=results.length?results.map((c,i)=>`<div role="option" aria-selected="${i===0}" id="result-${i}" data-index="${i}">
    ${c.record?art(c.record):`<span class="fileGlyph">${icon(c.glyph,19)}</span>`}
    <div class="grow cut"><b class="cut">${esc(c.title)}</b><small class="cut">${esc(c.detail)}</small></div>
    <span class="findTag">${esc(c.group)}</span>${icon('right',16)}
 </div>`).join(''):`<div class="findNone">${icon('search',23)}<b>No matches</b><p>Try a name, price, Verse key or page.</p></div>`;
 $('#found').scrollTop=0;
 $('#findCount').textContent=match.length>results.length?`First ${results.length} of ${match.length}`:match.length+(match.length===1?' result':' results');
 if(results.length)$('#queryAll').setAttribute('aria-activedescendant','result-0');
 else $('#queryAll').removeAttribute('aria-activedescendant');
}
function closeFinder(){
 const dlg=$('#navigator');dlg.close();dlg.replaceChildren();
 if(finderFocus?.isConnected)finderFocus.focus({preventScroll:true});finderFocus=null;candidates=[];results=[];
}
function chooseResult(index){
 const hit=results[index];if(hit){closeFinder();hit.go();}
}
function finderKey(event){
 if(event.key==='Escape'){event.preventDefault();closeFinder();return;}
 if(event.target.id!=='queryAll'||!results.length)return;
 if(event.key==='Enter'){event.preventDefault();chooseResult(currentResult);return;}
 const delta=({ArrowDown:1,ArrowUp:-1,PageDown:6,PageUp:-6})[event.key];
 if(!delta)return;
 event.preventDefault();
 $('#result-'+currentResult).setAttribute('aria-selected',false);
 currentResult=(currentResult+delta+results.length*6)%results.length;
 const option=$('#result-'+currentResult);option.setAttribute('aria-selected',true);option.scrollIntoView({block:'nearest'});
 $('#queryAll').setAttribute('aria-activedescendant',option.id);
}
