// Recovery never trusts a path from the renderer. The server resolves the
// selected history row, compares it, then checks the revision and hashes again.
let recoveryFilter='all';
const deferredCopies=new Set();
function draftSuggestion(){
 const s=state.localDrafts?.suggested;
 if(!s||state.migration||state.mode!=='project'||state.unsynced||page!=='offers'||deferredCopies.has(s.id))return '';
 return `<aside class="resumeDraft" aria-label="Local draft available">
    ${icon('layers',19)}
    <div class="grow"><b>A local draft differs from this project</b><small>${s.automatic?'Saved automatically':'Saved locally'} · ${esc(copyTime(s.time))}</small></div>
    ${btn('localReview','Compare draft','split','secondary small',s.id)}
    ${tool('deferCopy','Dismiss until next launch','exit',s.id)}
 </aside>`;
}
const copyTime=t=>new Date(t).toLocaleString(undefined,{month:'short',day:'numeric',year:'numeric',hour:'numeric',minute:'2-digit',second:'2-digit'});
function draftCopies(){
 if(state.mode!=='project')return '';
 const v=state.localDrafts,keep=state.projectOptions.keepDraft;
 const status=v.saved&&state.unsynced?'Current draft saved locally':v.count===1?'One local draft':v.count?v.count+' local drafts':'Save your work before you sync';
 const line=v.rows.map((r,i)=>`<li class="localRow">
    <span class="localDot ${r.current?'current':''}" aria-hidden="true"></span>
    <div><b>${esc(copyTime(r.time))}</b>
    <small>${r.automatic?'Automatic':'Manual'} · ${r.listings} ${r.listings===1?'listing':'listings'}${r.matches?r.current?' · Current draft':'':' · Project changed'}</small></div>
    ${btn('localReview','Review','split','small',r.id,`aria-label="Compare draft ${i+1} · ${esc(copyTime(r.time))}"`)}
 </li>`).join('');
 return `<section class="workCopies" aria-label="Local drafts">
    <div class="workTop"><span class="localIcon">${icon('layers',23)}</span>
      <div class="grow"><strong>${esc(status)}</strong>
      <small>${keep?'Applied edits are saved to one copy for this window.':'Keep a draft on this device without writing Verse.'}</small></div>
      ${btn('localSave','Save draft','layers','primary small','',state.unsynced?'title="Save a new draft · Ctrl+Shift+S"':'disabled')}
    </div>
    ${v.error?notice(esc(v.error),'warn'):''}
    ${v.unavailable?notice('Some local copies failed verification and were left untouched.','warn'):''}
    ${line?`<ol class="localCopies">${line}</ol>`:''}
    <div class="workSetting">${toggle('Save applied edits automatically','retainDraft',keep,'Includes agent edits. Unapplied fields stay in the inspector.',state.projectOptions.error?'disabled':'')}</div>
  </section>`;
}
function compareWork(v){
 const args={key:v.id,reviewed:v.revision};
 promptBox('Review local draft',`<section class="proposalPanel">
   <div class="proposalHead"><div class="line spread wrap">${badge(v.automatic?'Automatic copy':'Manual copy','blue')}<time>${esc(copyTime(v.time))}</time></div>
   <h3>${esc(v.target)}</h3>${deltaStats(v.diff)}</div>
   ${v.reason?notice(esc(v.reason),'warn'):notice(v.canApply?'Restoring replaces the open draft. You can undo it before syncing.':'This copy matches the open draft.')}
   ${changeCards(v.diff,true)}
 </section>`,v.canApply?'Restore draft':'',()=>request('localRestore',args,()=>{
    page='changes';reviewTab='catalog';toast('Draft restored · Verse unchanged');
 }));
 const dialog=$('#prompt');
 dialog.classList.add('reviewDialog');
 if(!dialog.querySelector('.dialogFoot'))dialog.insertAdjacentHTML('beforeend',`<div class="dialogFoot">${btn('cancel','Close','','quiet')}</div>`);
 const footer=dialog.querySelector('.dialogFoot');
 footer.classList.add('workFoot');
 footer.insertAdjacentHTML('afterbegin',`<div class="workChoices">${btn('localOpen','Open separately','file','secondary small')}${tool('localRemove','Remove copy','trash')}</div>`);
 dialog.querySelector('[data-do="localOpen"]').onclick=e=>{
    e.stopPropagation();hidePrompt();
    guard(()=>request('localOpen',args),true);
 };
 dialog.querySelector('[data-do="localRemove"]').onclick=e=>{
    e.stopPropagation();confirmBox('Remove this local copy?',copyTime(v.time)+' · This deletes only the reviewed draft. The project and its sync backups stay in place.','Remove copy',()=>request('localRemove',args,()=>toast('Local copy removed')),true);
 };
}
function recoveryPage(){
 const legacy=history.filter(r=>r.kind==='legacy').length;
 const filtered=history.filter(r=>recoveryFilter==='all'||r.kind===recoveryFilter);
 const current=state.managed,dirty=state.unsynced;
 const date=f=>new Date(f).toLocaleDateString(undefined,{month:'short',day:'numeric',year:'numeric'});
 const time=f=>new Date(f).toLocaleTimeString(undefined,{hour:'2-digit',minute:'2-digit',second:'2-digit'});
 const rows=filtered.map((r,i)=>{
    const old=r.kind==='legacy';
    const title=old?'4.x backup':r.initial?'Before first creation':'Before sync';
    const body=old?'Read-only legacy copy':r.initial?'Restore the original absence':r.edits+' edit '+(r.edits===1?'batch':'batches');
    return `<li>
        ${(!i||date(filtered[i-1].time)!==date(r.time))?`<h3>${esc(date(r.time))}</h3>`:''}
        <div class="archiveRow">
        <span class="archiveMark ${old?'older':''}">${icon(old?'file':'history',20)}</span>
        <div class="grow"><b>${title}</b><small>${body}</small></div>
        <div class="stamp"><b>${esc(time(r.time))}</b><small>${esc((r.bytes/1024).toLocaleString(undefined,{maximumFractionDigits:1}))} KiB</small></div>
        ${btn('recoveryReview',old?'Review':'Restore','split','small',r.id)}
        </div></li>`;
 }).join('');
 const empty=current?
 blank('history',history.length?'No matching records':'No sync backups yet',history.length?'Choose a different filter to see earlier backups.':'Sync a draft to start a recovery history. Browse to compare a 4.x backup or a saved UTM recovery file.',btn('restoreFile','Browse backups','folder','secondary')):
 blank('folder','Open an island or managed file','Choose a project or a managed Verse file to see its recovery history.',btn('open','Open project','folder','primary'));
 return `<div class="pageBody devPage" data-scroll="history"><div class="content">
 ${developerHeader('Project files','Recovery','Compare saved versions and restore a draft or the last sync.',current?btn('history','Refresh','refresh','secondary'):'')}
 <div class="devColumns recoveryColumns">
 <section class="devBox archive">
  ${current?`<div class="archiveHead">${icon('code',22)}<div class="grow"><strong>${esc(state.targetFile)}</strong><small>${esc(state.label)}</small></div>${badge(dirty?'Draft changes':state.first?'New file':'Saved',dirty?'gold':state.first?'blue':'green')}</div>`:''}
  ${draftCopies()}
  ${history.length?`<div class="archiveTools">${pillBar('recoveryFilter',[['all','All · '+history.length],['native','UTM 5 · '+(history.length-legacy)],['legacy','4.x · '+legacy]],recoveryFilter)}</div>`:''}
  ${rows?`<ol class="archiveList">${rows}</ol>`:state.mode==='project'&&!history.length?`<div class="noSyncYet"><b>No sync backups yet</b>The first time you sync, UTM will record the previous state of this file here.</div>`:empty}
 </section>
 <aside class="stackDev">
  <section class="guideBox">
    ${technicalHeading('shield','Before restoring')}
    <ol class="checkSteps">
      <li><span>1</span><div><b>Compare the saved catalog</b><p>Check the filename, date, changes and published Verse identifiers.</p></div></li>
      <li><span>2</span><div><b>Choose what to restore</b><p>Load a compatible copy into your draft, or undo a verified sync on disk. 4.x backups always open as drafts.</p></div></li>
      <li><span>3</span><div><b>Check the result</b><p>Review the generated code and validate texture references. Project assets stay in place.</p>${current?btn('navigate','Open validation','right','quiet','checks'):''}</div></li>
    </ol>
  </section>
  ${current?`<section class="devBox recoveryActions">
     ${technicalHeading('folder','More options')}
     <p>Choose a 4.x .bak file or a UTM 5 recovery copy with its original journal.</p>
     <div class="line wrap">${btn('restoreFile','Browse backups','folder','secondary')}${btn('undo','Undo draft edit','undo','quiet','',state.canUndo?'':'disabled')}</div>
   </section>`:''}
 </aside>
 </div></div></div>`;
}
function recoveryComparison(v,useDraft=false){
 const draft=useDraft||!v.exact;
 const diff=draft?(v.draft||v.diff):v.diff;
 const action=draft?'recoverDraft':'restore';
 const enabled=draft?!!v.draft?.changes?.length:v.exact;
 const title=draft?'Load a previous catalog':'Review disk restore';
 const scope=draft?'Your current file stays in place. You can undo this draft edit or sync it separately.':
 v.initial?'This removes the file created by UTM. A complete copy is retained for recovery.':'This restores the exact earlier file on disk. The current file must still match the sync record.';
 const blocked=draft&&!v.draft;
 const choose=v.exact&&v.draft&&v.draft.changes.length?
    `<button type="button" class="btn secondary" id="changeRecovery"><span>${draft?'Review disk restore':'Review as draft'}</span></button>`:'';
 promptBox(title,`<section class="proposalPanel">
  <div class="proposalHead">
   <div class="line spread">${badge(v.legacy?'UTM 4.x':'UTM 5',v.legacy?'gold':'blue')}<span>${Math.ceil(v.bytes/1024)} KiB</span></div>
   <h3>${esc(v.target)}</h3><p class="selectable">${esc(v.source)}</p>
   ${deltaStats(diff)}
  </div>
  ${blocked?notice(v.blocked||'This backup is unavailable for draft recovery.','warn'):notice(scope,draft?'':'warn')}
  ${v.manual&&v.legacy?notice('Selected manually. Verify that this backup came from the intended project.','warn'):''}
  ${v.unsaved&&!draft?notice('Restoring the file discards your unsynced draft. Export a copy first if you need it.','warn'):''}
  ${choose}
  <details class="backupHash"><summary>File fingerprint</summary><code>SHA-256 · ${esc(v.hash)}</code></details>
  ${changeCards(diff,true)}
 </section>`,enabled?(draft?'Load into draft':'Restore'):'',()=>request(action,{reviewed:v.revision,hash:v.hash},()=>{
     if(draft){page='changes';reviewTab='catalog';}
     else{history=[];request('history');}
 }),draft?'primary':'danger');
 $('#prompt').classList.add('reviewDialog');
 const change=$('#changeRecovery');
 if(change)change.onclick=()=>recoveryComparison(v,!draft);
}

