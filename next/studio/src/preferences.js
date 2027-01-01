// The comparison belongs to the reviewed snapshot. Never derive its values
// from an edited row or from 4.x localStorage in the native renderer.
function transferBanner(){
 const t=state.transfer;
 if(!t||!state.migration)return '';
 const review=isReview(),title=review?'Read-only migration review':'Migrated project';
 const retired=t.retired===1?'1 retired key':t.retired+' retired keys';
 return `<section class="migration" aria-label="Transfer from UTM 4.x">
   ${icon(review?'shield':'done',18)}
   <div class="transferLine grow"><b>${title}</b><span>${t.groups} preference groups · ${retired}</span></div>
   <button type="button" class="transferLink" data-do="transfer" aria-haspopup="dialog">Transfer details ${icon('right',15)}</button>
   ${review&&!code&&page!=='verse'?btn('navigate','Inspect Verse','code','small primary','verse'):''}</section>`;
}
function transferDetails(){
 const t=state.transfer;
 if(!state.migration||!t)return;
 const mode=v=>v==null?'Unspecified':v?'On':'Off';
 const review=isReview(),different=t.savedBinding!==t.displayedBinding;
 const label=review?'Review before switching':'Snapshot at transfer';
 const details=review?'Check the public names below, then inspect the generated file. Approval stays in 4.x.':'These values describe the copy opened from 4.x. Current draft edits are separate.';
 const counts=[[t.offers,'Offers'],[t.bundles,'Bundles'],[t.stores,'Storefronts'],[t.retired,'Retired keys']];
 const line=(name,old,current,highlight=false)=>`<tr><th scope="row">${name}</th><td>${mode(old)}</td><td${highlight?' class="preserved"':''}>${esc(current)}</td></tr>`;
 const data=`<header class="transferFile"><span class="transferIcon">${icon('code',24)}</span><div class="grow"><b>${esc(t.target)}</b><p>Saved Verse matched byte for byte</p></div>${icon('done',20)}</header>
   <p>${details}</p>
   <div class="transferCounts">${counts.map(([n,key])=>`<div><b>${n}</b><span>${key}</span></div>`).join('')}</div>
   <h3>Public names</h3>
   ${pairList({'Device class':t.device,'Modules':t.modules.filter(Boolean).join(' · ')})}
   <h3>Project settings</h3>
   <table class="transferTable"><thead><tr><th scope="col">Setting</th><th scope="col">4.x dashboard</th><th scope="col">UTM 5</th></tr></thead>
   <tbody>${line('All Offers buttons',t.displayedBinding,mode(t.savedBinding),different)}
   ${line('Backup before sync',t.backup,'Always')}
   ${line('Workflow compile',t.workflow,mode(t.effectiveWorkflow))}</tbody></table>
   ${different?notice('The dashboard setting differed from the saved file. UTM kept the button binding in Verse. The original 4.x setting is in the recovery copy.') : ''}
   <p class="transferFoot">4.x keeps its own settings. UTM retained the original source and ${t.groups} preference groups. Approving a transfer does not save to the project.</p>`;
 $('#prompt').classList.add('transferDialog');
 if(review&&page!=='verse')promptBox(label,data,'Inspect generated Verse',()=>{hidePrompt();navigate('verse');},'primary','Back');
 else promptBox(label,data);
}

const scales=[90,100,110,125,150];
function changeZoom(d){
 const a=state.appearance;
 const zoom=d===0?100:scales[Math.min(scales.length-1,Math.max(0,scales.indexOf(a.zoom)+d))];
 if(a.zoom!==zoom)request('appearance',{appearance:{...a,zoom}});
}
function applyPreferences(){
 const prefs=state.appearance;
 document.documentElement.dataset.density=prefs.density;
 document.documentElement.dataset.motion=prefs.motion;
}
function themeColor(value){
 return value==='system'?(matchMedia('(prefers-color-scheme: light)').matches?'light':'dark'):value;
}
// A slow local write should never postpone the visual response. Keep the
// committed preference in state until the native atomic replacement succeeds.
function paintTheme(value){
 document.documentElement.dataset.theme=themeColor(value);
 for(const el of $$('.themeOption[data-do="theme"]'))el.setAttribute('aria-pressed',String(el.dataset.k===value));
}
function chooseTheme(value){
 if(job||isReview()||!['system','light','dark'].includes(value)||value===state.theme)return;
 request('theme',{value});
 job.previewTheme=value;
 paintTheme(value);
}
function appearanceButtons(){
 const list=[['dark','Dark','moon'],['light','Light','sun'],['system','System','screen']];
 return `<div class="themeOptions">${list.map(([k,name,glyph])=>`<button class="themeOption" data-do="theme" data-k="${k}" aria-pressed="${state.theme===k}" ${isReview()?'disabled':''}>
   <span class="themeMini ${k}" aria-hidden="true"><i></i><i></i><i></i><i></i><i></i><i></i></span>
   <span>${icon(glyph,16)}${name}${icon('done',17)}</span>
 </button>`).join('')}</div>`;
}
function prefOptions(field,options){
 return `<div class="prefChoices" role="group" aria-label="${esc(({density:'Catalog spacing',motion:'Motion',zoom:'View size'})[field])}">${options.map(([id,label])=>btn('appearance',label,'','pref',field+'.'+id,`aria-pressed="${state.appearance[field]===id}" ${isReview()?'disabled':''}`)).join('')}</div>`;
}
function carriedPreferences(old){
 const states=v=>v==null?'Unspecified':v?'On':'Off';
 return block('Imported settings',
   pairList({'Managed file':state.targetFile,'4.x compile':states(old.workflow),'4.x backups':states(old.automaticBackup),'Dismissed warnings':old.dismissed})+
   '<p class="reviewNote">UTM keeps a recovery copy before replacing a file. Validation checks all warnings again under the current rules.</p>',
   state.mode==='catalog'?'These preferences travel with your preset. The original project path stays private.':'Your original settings stay with the saved recovery copy.');
}
function projectControls(){
 const prefs=state.projectOptions,old=prefs.legacy;
 const compile=prefs.saved?block('Project behavior',
   toggle('Compile through Workflow','workflowSetting',prefs.workflow,'Allow manual compile requests from UTM, including F7.',prefs.error?'disabled':'')+
   toggle('Save applied edits automatically','retainDraft',prefs.keepDraft,'Keep a local copy for this window in Recovery. Includes agent edits.',prefs.error?'disabled':'')+
   (prefs.error?notice('Local settings could not be read. Compile is paused to protect this project.','warn'):
     dataLine('shield','Recovery before sync','A local copy is kept before UTM replaces managed Verse.',btn('navigate','History','history','quiet small','history'))),
   'Applies to '+state.targetFile+' on this computer.'):'';
 return compile+(old?carriedPreferences(old):'');
}
function settingsPage(){
 const m=state.catalog.generatedModuleConfiguration||{},present=state.runtime||{};
 const native=state.os==='windows'?'Windows':'Linux';
 const appInfo=`<div class="buildCard"><span class="productMark">${mark}</span><div class="grow"><h2>UEFN Transaction Manager</h2>
  <p>${esc(state.version)} · ${native}</p></div>${!isReview()?btn('updates','Offline updates','download','secondary small'):''}</div>
  <div class="buildFacts">${pairList({...{'Display':present.backend,'System scale':present.scale?Math.round(present.scale*100)+'%':null},...present.gtk?{'GTK':present.gtk}:{},[state.os==='windows'?'WebView2':'WebKitGTK']:present.engine,'Update checks':'Manual'})}</div>
  ${dataLine('keyboard','Keyboard shortcuts','Find actions with Ctrl + K.',btn('shortcuts','Show','keyboard','small'))}`;
 const appearance=block('Appearance',`${appearanceButtons()}
    <div class="prefLine"><div><b>View size</b><small>Ctrl + or − · Ctrl 0 to reset</small></div>
    ${prefOptions('zoom',scales.map(n=>[n,n+'%']))}</div>
    <div class="prefLine"><div><b>Catalog spacing</b><small>Offers and bundles in list view</small></div>
    ${prefOptions('density',[['regular','Regular'],['compact','Compact']])}</div>
    <div class="prefLine"><div><b>Motion</b><small>System follows your device setting</small></div>
    ${prefOptions('motion',[['system','System'],['reduced','Reduce']])}</div>`);
 const generator=block('Generated device',toggle('All Offers button binding','binding',state.binding,'Expose the open buttons on the generated Verse device.',isReview()?'disabled':'')+
  pairList({'Device class':m.deviceClassName,'Assets':m.assetFolderName,'Metadata':m.infoModuleName,'Entitlements':m.entitlementsModuleName,'Offers':m.offersModuleName,'Prices':m.pricesModuleName}),
  'Existing class and module names are protected across catalog changes.',!isReview()&&(!state.managed||state.first&&!rows.length)?btn('editModules','Configure','pen','small'):'');
 const identity=block('Public identity',pairList({'Retired Verse keys':(state.catalog.retiredVerseKeys||[]).join(', ')||'None','Preserved preference groups':state.preferences}), 'Renames retain the published key. Duplicate an offer to create a new identity.');
 return pageLayout('Settings','Customize this device and review the active project’s Verse names.',
    `<div class="prefsGrid"><div>${appearance}<section class="panel buildPanel">${appInfo}</section></div>
      <div>${projectControls()}${generator}${identity}</div></div>`,'','settingsPage');
}
function readPin(){
 promptBox('Verify an offline package',`<div class="formStack">
   <p>Use a new folder to extract the native ${state.os==='windows'?'ZIP':'tar.xz'}. Select <b>UTM-RELEASE.json</b> from that folder after entering its SHA-256.</p>
   ${field('Approved manifest SHA-256','pin','',{placeholder:'64 hexadecimal characters',extra:'spellcheck="false" autocomplete="off" required pattern="[0-9A-Fa-f]{64}" maxlength="64" autofocus'})}
   ${notice('Get the digest from a trusted source separate from the package. This verifies a file match, not publisher identity.','warn')}
   <small>4.x updates use the original installer or portable channel. A native package cannot replace either one.</small></div>`,'Choose manifest',()=>{
     const el=$('#i_pin');
     if(el.reportValidity())request('packageInspect',{pin:el.value.trim().toLowerCase()},inspectPackage);
   });
 $('#prompt').classList.add('packageDialog');
}
function packageSummary(p){
 return `<div class="verifiedBuild"><div class="line">${icon('shield',23)}<div><b>UTM ${esc(p.version)}</b><small>${esc(p.os)} · ${esc(p.arch)} · ${esc(p.loader)}</small></div></div><div class="verifiedFiles"><span>${p.files} files</span><span>${Number(p.bytes).toLocaleString()} bytes</span></div>
 <code>${esc(p.manifestSha256)}</code></div>`;
}
function inspectPackage(p){
 promptBox('Verified local files',`<div class="formStack">${packageSummary(p)}
  <p>Keep a separate copy in your private UTM folder. This leaves your current version, settings, catalogs and 4.x installation in place.</p>
  ${notice('Nothing will start automatically. You can review the copy again before choosing it.')}
  </div>`,'Stage private copy',()=>request('packageStage',{pin:p.manifestSha256,confirmed:true},stagePackage));
 $('#prompt').classList.add('packageDialog');
}
function stagePackage(result){
 const p=result.package,s=result.status;
 promptBox('Private copy ready',`<div class="formStack">${packageSummary(p)}<p>${p.reused?'This version was already staged and passed verification again.':'The staged copy passed a second integrity check.'}</p>
 <p>${s.selected?'The current choice is '+esc(s.selected.version||'unavailable')+'.':'No separate copy is selected.'} Choose the copy whose path you want to use for manual launches. You can return to the previous choice.</p>
 ${notice('Your running app and existing shortcuts stay unchanged.')}
 </div>`,'Use this copy',()=>request('packageSelect',{pin:p.manifestSha256,head:s.head,confirmed:true},updateStatus));
 $('#prompt').classList.add('packageDialog');
}
function updateStatus(s){
 const p=s.selected;
 const status=!p?`<p>There’s no separate copy selected. Verify a native package to keep a second version on this device.</p>`:
 p.verified?`<h3>Selected for manual launch</h3>${packageSummary(p)}
  <p>When ready, close UTM and open this file. Your existing shortcuts stay unchanged.</p>
  <div class="verifiedLocation"><code id="selectedDesktop">${esc(p.desktopPath)}</code>${tool('copyDesktopPath','Copy desktop path','copy')}</div>`:
 notice('The selected copy failed verification. '+p.error,'warn');
 promptBox('Offline updates',`<div class="formStack"><div class="updateIntro">${mark}<div><b>UEFN Transaction Manager</b><small>Running ${esc(s.runningVersion)} · Manual updates</small></div></div>
  ${status}
  ${s.previous?`<p>Previous copy · ${s.previous.verified?esc(s.previous.version):'Failed verification'}</p>`:''}
  <div class="line wrap">${btn('readPin','Verify a package','shield','primary')}
  ${s.canRollback?btn('rollbackPackage',s.previous?'Return to previous':'Clear selection','undo','secondary'):''}</div>
  <small>Verifying, choosing and reverting a copy never start the app or write to project files.</small>
  </div>`);
 $('#prompt').classList.add('packageDialog');
 const revert=$('[data-do=rollbackPackage]');
 if(revert)revert.onclick=event=>{
    event.stopPropagation();
    confirmBox(s.previous?'Use the previous copy?':'Clear this choice?',s.previous?'UTM will verify '+s.previous.version+' before restoring its path. Both copies will remain on this device.':'The staged copy will remain on this device. Your current app stays open.','Confirm',()=>{
        request('packageRollback',{head:s.head,pin:p.manifestSha256,confirmed:true},updateStatus);
    });
 };
}
function preferencesAction(action,key){
 switch(action){
    case 'appearance':{
      const [field,value]=key.split('.');
      request('appearance',{appearance:{...state.appearance,[field]:field==='zoom'?Number(value):value}});break;
    }
    case 'updates':if(!isReview())guard(()=>request('packageStatus',{},updateStatus));break;
    case 'readPin':readPin();break;
    case 'copyDesktopPath':copyText($('#selectedDesktop').textContent);break;
    default:return false;
 }
 return true;
}
