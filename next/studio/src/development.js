// Last checked state is a receipt, never authority to edit the open island.
let connectionLog=[],connectionView='latest',editorRefresh,howTo='inspect',diagnosis=null;
const issueGuide={
 session_changed:['The editor changed','Check the active island and the Verse Build Message Log before retrying. The last request may have completed.'],
 project_mismatch:['Different project detected','Open the currently selected descriptor in UEFN. A matching island name alone is insufficient.'],
 access:['Local access unavailable','Check that the app can read the editor log, process identity and socket ownership. Keep both apps in the same user session.'],
 editor_count:['One editor required','Finish opening this island in UEFN. If more than one editor is open, close the other instance before checking.'],
 initializing:['The editor is opening','Wait for Verse initialization to finish. Check the connection again after the island loads.'],
 log:['No current project log','Verify that the editor has opened this island under your account. You can inspect a saved log locally below.'],
 prefix:['Wine mapping incomplete','Enter the full path to the prefix. Check drive mappings and use the log inside that prefix.'],
 listener:['Workflow unavailable','Wait for the editor to finish starting. UTM must verify that UEFN owns the local listener on port 1962.'],
 timeout:['Response timed out','Look for a pending editor dialog and check the latest build log. Avoid repeating an uncertain compile.'],
 protocol:['Incomplete reply','Check the editor build log. UTM needs the final compile response before reporting a result.'],
 assets:['Could not verify textures','Confirm the same island is open. Check Epic MCP and Python scripting, then inspect local packages in Validation.'],
 unverified:['Could not verify the editor','Review the details below and check the same project in UEFN.']
};
function checkedNow(){
 const stamp=state.editor?.at;
 return !!(state.editor?.ok&&stamp&&Date.now()-stamp<60000&&Date.now()>=stamp);
}
function updateCheckedTime(){
 clearTimeout(editorRefresh);
 if(!checkedNow())return;
 const stamp=state.editor.at;
 editorRefresh=setTimeout(()=>{
  if(stamp!==state.editor?.at)return;
  const status=$('.toolbar .status');
  if(status){status.classList.remove('ok');status.innerHTML='<i class="dot"></i>Recheck editor'+icon('down',13);}
  const note=$('#freshCheck');
  if(note){note.textContent='Last check expired';note.classList.remove('passed');}
 },Math.max(20,stamp+60010-Date.now()));
}
function recordConnection(op,reply,error){
 if(!['inspectReply','inspectLog','connect','compile','observe','verifyAssets'].includes(op))return;
 const local=op.startsWith('inspect'),asset=op==='verifyAssets',stamp=local||asset?Date.now():state.editor?.at;
 const data=local||asset?reply:state.editor?.report;
 const reason=error&&local?'protocol':error&&asset?'assets':state.editor?.reason;
 connectionLog.unshift({op,local,stamp,report:data,error:error||'',reason});
 connectionLog.length=Math.min(12,connectionLog.length);
 connectionView='latest';
}
function pillBar(action,options,value){
 return `<div class="pillBar">${options.map(([id,label])=>`<button data-do="${action}" data-k="${id}" aria-pressed="${id===value}">${esc(label)}</button>`).join('')}</div>`;
}
function developerHeader(kicker,heading,description,actions){
 return `<div class="pageHead devHeading"><div><div class="overline">${esc(kicker)}</div><h1>${esc(heading)}</h1><p>${esc(description)}</p></div><div class="line wrap">${actions}</div></div>`;
}
function endpointNode(shape,label,sub,stateClass=''){
 return `<div class="endpoint ${stateClass}"><span>${icon(shape,22)}</span><div><b>${esc(label)}</b><p>${esc(sub)}</p></div></div>`;
}
function signal(mark,good){
 return `<div class="editorSignal ${good?'sending':''}" aria-hidden="true"><span>${esc(mark)}</span><i></i></div>`;
}
function humanTime(value){
 return value?new Date(value).toLocaleTimeString([],{hour:'2-digit',minute:'2-digit',second:'2-digit'}):'';
}
function technicalHeading(glyph,title,action=''){
 return `<div class="devSection"><span>${icon(glyph,18)}${esc(title)}</span>${action}</div>`;
}
function summaryLabel(report){
 if(!report)return 'No result';
 if(report.epicMcpVerified)return 'Project matched · '+report.textureCount+' unique textures';
 if(report.errors!=null)return report.errors?'Build needs attention':report.warnings?'Review warnings':report.warnings===0?'Build succeeded':'No errors reported';
 return ({opened:'Project opened',closed:'Project closed',opening:'Opening project',starting:'Editor starting',unknown:'No project event found'})[report.state]||(report.workflowListener?'Workflow verified':'Unverified');
}
function editorMessage(r){
 if(!r)return '';
 if(r.error){
  const [title,info]=issueGuide[r.reason]||issueGuide.unverified;
  return `<article class="receipt failed"><h3>${icon('warning',18)}${esc(title)}</h3><p>${esc(info)}</p><details><summary>Technical details</summary><code>${esc(r.error)}</code></details></article>`;
 }
 const data=r.report,build=data.errors!=null;
 const shade=data.errors?'failed':data.warnings||data.state==='unknown'?'warned':data.workflowListener||data.epicMcpVerified||build?'clean':'';
 const metric=(value,label,cls)=>`<span class="stat ${cls}"><b>${value??'—'}</b> ${value===1?label.slice(0,-1):label}</span>`;
 const messages=data.diagnostics??[];
 const jump=(m)=>m.file&&fileName(m.file).toLowerCase()===fileName(state.managed).toLowerCase()&&Number.isInteger(+m.line)&&+m.line>0&&!state.unsynced?btn('showSourceLine','Line '+m.line,'code','small',String(+m.line)):'';
 return `<article class="receipt ${shade}"><div class="line spread wrap"><h3>${icon(shade==='clean'?'done':shade?'warning':'file',18)}${summaryLabel(data)}</h3>${badge(r.local?'Saved evidence':'Editor response',r.local?'blue':'green')}</div>
  ${build?`<div class="buildCounts">${metric(data.errors,'errors',data.errors?'fail':'')}${metric(data.warnings,'warnings',data.warnings?'gold':'')}${metric(data.notifications,'notifications','')}</div>`:''}
  <p>${esc(data.next||data.project||(data.epicMcpVerified?'The editor reported matching Texture2D objects for this check.':data.workflowListener?'Process ownership and the selected project matched at the time of this check.':'This is a saved log entry. Check the editor separately.'))}</p>
  ${messages.length?`<ol class="buildIssues">${messages.map(m=>`<li><div><b>${esc([m.severity,m.code].filter(Boolean).join(' ')||'Workflow')}</b><p>${esc(m.message)}</p><small>${esc([fileName(m.file),m.line,m.column].filter(Boolean).join(' · '))}</small></div>${jump(m)}</li>`).join('')}</ol>`:''}
  <details><summary>Inspect local response</summary><pre class="textBox">${esc(JSON.stringify(data,null,2))}</pre></details></article>`;
}
function eventName(op){return {inspectLog:'Editor log',inspectReply:'Workflow reply',connect:'Connection check',compile:'Compile',verifyAssets:'Texture verification',observe:'Automatic check'}[op];}
function editorHistory(){
 return `<ol class="eventFeed">${connectionLog.map((r,i)=>`<li><button data-do="showReceipt" data-k="${i}">
   <time>${humanTime(r.stamp)}</time><div><b>${eventName(r.op)}</b><p>${esc(r.error?'Could not verify':summaryLabel(r.report))}</p></div>${badge(r.local?'Offline':'Editor',r.local?'blue':'green')}${icon('right',16)}
 </button></li>`).join('')}</ol>`;
}
function editorPage(){
 const linked=state.mode==='project',wine=state.os==='linux',report=state.editor,live=checkedNow(),reviewed=report?.ok;
 const checked=report?.at?'Checked '+humanTime(report.at):'No active check';
 const stateLabel=live?'Verified moments ago':reviewed?'Last check expired':report?'Check failed':linked?'Waiting for a check':'Offline';
 const primary=!linked?btn('open','Open project','folder','primary'):btn('connect',report?'Recheck':'Check connection','plug','primary');
 const action=linked?btn('compile','Compile saved Verse','play','secondary','',state.unsynced||state.first||!state.projectOptions.workflow?'disabled':''):'';
 const current=connectionLog[Number(connectionView)||0];
 const details=report?.report,info=linked?(!state.projectOptions.workflow?'Compile is off for this catalog. You can turn it on in Settings.':state.first?'Create the first managed file before compiling.':state.unsynced?'Sync your changes to compile this revision.':'UTM verifies project and process ownership again before a compile.'):'Open the same .uefnproject as the island in UEFN. Local design and tests stay available offline.';
 const btns=btn('doctor','Support summary','shield','secondary');
 return `<div class="pageBody devPage" data-scroll="editor"><div class="content">
 ${developerHeader('Development','Editor','Check the active island and inspect Verse builds.',btns)}
 <section class="wirePanel">
  <div class="wireHeader"><strong>${icon('activity',19)} Workflow</strong><span id="freshCheck" class="liveFlag ${live?'passed':''}">${esc(stateLabel)}</span></div>
  <div class="routeLine">
   ${endpointNode('folder',linked?state.label:'Select a project',linked?fileName(state.source):'Project descriptor',linked?'passed':'')}
   ${signal('identity',live)}
   ${endpointNode('shield','Ownership',live?'Project & PID match':'Process + log',live?'passed':report&&!reviewed?'failed':'')}
   ${signal('1962',live)}
   ${endpointNode('plug',wine?'UEFN · Wine':'UEFN',live&&details?.pid?'PID '+details.pid:checked,live?'passed':'')}
  </div>
  <div class="wireFoot"><p>${esc(info)}</p><div class="line wrap">${action}${primary}</div></div>
 </section>
 ${wine&&linked?`<section class="devBox">${technicalHeading('link','Wine connection')}<div class="wineInputs">${field('Wine prefix','prefix',editorConfig.prefix,{placeholder:'/home/me/Games/uefn'})}${field('Editor process ID','pid',editorConfig.pid,{type:'number'})}${field('Active log inside the prefix','log',editorConfig.log,{placeholder:'Absolute host path'})}</div>${notice('UEFN under Wine is unofficial. Both applications must share a user and network namespace. Enter the new PID after restarting the editor.','warn')}</section>`:''}
 ${linked?watchOptions():''}
 <div class="devColumns">
  <section class="devBox devReport">
   ${technicalHeading('list','Diagnostics',connectionLog.length?pillBar('editorTab',[['latest','Latest'],['history','History']],connectionView==='history'?'history':'latest'):'')}
   ${current?connectionView==='history'?editorHistory():`<div class="line spread meta"><b>${eventName(current.op)}</b><time>${humanTime(current.stamp)}</time></div>${editorMessage(current)}`:
    `<div class="firstReport"><span>${icon('activity',27)}</span><h3>No results yet</h3><p>Check the connection or open a saved log to see the last project event, build messages and next steps here.</p></div>`}
   <div class="localTools"><b>Open saved evidence</b><p>Read locally without contacting UEFN.</p><div class="line wrap">${btn('inspectLog','Read editor log','file','secondary')}${btn('inspectReply','Inspect Workflow reply','activity','secondary')}</div></div>
  </section>
  <aside class="guideBox">
   ${technicalHeading('target','Before a build')}
   <ol class="checkSteps">
    <li><span>1</span><div><b>Match the island</b><p>Wait for UEFN to open the selected project and finish Verse initialization.</p>${btn('navigate','Project files','folder','quiet','projects')}</div></li>
    <li><span>2</span><div><b>Check the catalog</b><p>${state.validation.issues.length?esc(state.validation.issues.length+' issues need attention.'):'Review restrictions, icons and generated names before syncing.'}</p>${btn('navigate','Validation','shield','quiet','checks')}</div></li>
    <li><span>3</span><div><b>Compile the saved file</b><p>Use F7 after sync. Check again after an editor restart.</p>${btn('navigate','Verse studio','code','quiet','verse')}</div></li>
   </ol>
  </aside>
 </div></div></div>`;
}
function sessionStatus(){
 const a=state.agent;
 if(!a)return '';
 const changes=a.activities.some(row=>row.mode==='mutating');
 return `<div class="accessMetrics">
  <div><strong>${a.clients}</strong><span>${a.clients===1?"Client":"Clients"}</span></div><div><strong>${a.activities.length}</strong><span>${a.activities.length===1?"Activity":"Activities"}</span></div><div><code>${esc(a.revision)}</code><span>Current revision</span></div>
 </div>
 ${a.activities.length?`<ul class="sessions">${a.activities.map(t=>`<li><span class="dot lit"></span><div><b>${t.mode==='mutating'?'Agent editing the draft':'Agent inspecting UTM'}</b><p>${esc(t.operation.replaceAll("-"," "))}${t.phase?" · "+esc(t.phase):""} · ${t.expiresIn}s until heartbeat expires</p></div></li>`).join('')}</ul>`:`<p class="listening">Waiting for an MCP client activity</p>`}
 ${proposalLabel(a)}
 ${a.approved?notice('One save is authorized for this revision. Approval expires automatically.','warn'):changes?btn('authorize','Authorize one save','shield','secondary','',state.unsynced?'':'disabled'):''}`;
}
const recipes={
 inspect:['Check the current scope','Get the project and revision before an edit or build.',[['describe_operation_contract',{}],['get_project_context',{}],['utm_diagnostics',{}]]],
 qa:['Ask for an economy review','Inspect the live draft locally. No editor or player account is needed.',[['utm_lab',{action:'audit'}],['utm_lab',{action:'matrix',scenario:{country:'CA',age:21,platform:'Windows'}}]]],
 changes:['Compare draft changes','Use the revision in the result to spot edits made during review.',[['utm_changes',{fromOpen:false,includeVerse:true}]]]
};
function clientRecipe(){
 const [title,description,steps]=recipes[howTo];
 return `<div class="recipe">
  ${pillBar('recipe',[['inspect','Connect'],['qa','Test'],['changes','Review']],howTo)}
  <h3>${esc(title)}</h3><p>${esc(description)}</p>
  ${steps.map(([toolName,args],i)=>`<div class="exampleCall"><div class="line spread"><b>${esc(toolName)}</b>${tool('copyCall','Copy '+toolName+' arguments','copy',String(i))}</div><pre>${esc(JSON.stringify(args,null,2))}</pre></div>`).join('')}
 </div>`;
}
function routeHint(){
 return clientType==='legacy'?'The 4.x address follows the port. Check the project in get_project_context before editing.':'This address targets the open project. Reuse the same port on restart or copy the new URL.';
}
function configBox(){
 return `<div class="configBlock">
  <div class="configHead">${selectField('Client format','config',[['mcp','MCP JSON'],['vscode','VS Code'],['toml','Codex TOML'],['legacy','4.x fixed path']],clientType)}${btn('copyText','Copy config','copy','secondary','agent')}</div>
  <pre id="agentConfig" class="textBox" tabindex="0">${esc(agentConfig())}</pre>
  <p><span id="routeHint">${routeHint()}</span></p>
 </div>`;
}
function agentsPage(){
 const linked=state.mode==='project',a=state.agent;
 const starter=linked?`<div class="startAgent">${field('Local TCP port','port','8001',{type:'number',help:'Use 0 for a free port.',extra:'min="0" max="65535"'})}${btn('enableAgent','Enable access','agent','primary')}</div>`:
 `<div class="startAgent">${btn('open','Choose project','folder','primary')}${btn('navigate','Project files','right','secondary','projects')}</div>`;
 return `<div class="pageBody devPage" data-scroll="agents"><div class="content">
 ${developerHeader('Development','Agent access','Let local MCP clients work on this exact draft.',btn('doctor','Support summary','shield','secondary'))}
 <div class="devColumns agentGrid">
  <div class="stackDev">
   <section class="accessBox ${a?'openAccess':''}">
    <div class="wireHeader"><strong>${icon('agent',21)} Project endpoint</strong><span class="liveFlag ${a?'passed':''}">${a?'Listening':'Off'}</span></div>
    <h2>${esc(a?'Local access enabled':linked?'Connect a coding agent':'Start with an island')}</h2>
    <p>${a?'This window owns the endpoint. Stopping access ends the session for connected clients.':linked?'Only enable access if you trust the local software running under your account.':'Open a .uefnproject to bind a local endpoint to its active draft and revision.'}</p>
    ${a?`<div class="endpointUrl"><code>${esc(a.url)}</code>${tool('copyEndpoint','Copy endpoint URL','copy')}</div><div id="session">${sessionStatus()}</div>`:starter}
    <div class="accessFooter"><span>${icon('folder',16)}${esc(linked?fileName(state.source):'No project linked')}</span>${a?btn('stopAgent','Stop access','pause','secondary'):badge('Loopback only','blue')}</div>
   </section>
   <section class="devBox">
    ${technicalHeading('code',a?'Client configuration':'Tool examples')}
    ${a?configBox():clientRecipe()}
   </section>
  </div>
  <div class="stackDev">
   ${guideCard()}
   <aside class="guideBox">
    ${technicalHeading('lock','Access boundaries')}
    <ol class="checkSteps">
     <li><span>1</span><div><b>Inspect the project</b><p>Confirm the descriptor and revision. An enabled endpoint can read the shared draft.</p>${btn('navigate','Project files','folder','quiet','projects')}</div></li>
     <li><span>2</span><div><b>Review edits together</b><p>Mutations require an activity, current revision and short-lived preflight. Unapplied fields block writes.</p>${btn('navigate','Review changes','split','quiet','changes')}</div></li>
     <li><span>3</span><div><b>Authorize one save</b><p>Approve the exact revision for 25 seconds. Sync retains a recovery copy.</p></div></li>
    </ol>
    ${state.os==='windows'?notice('Texture adoption can create an asset in Content immediately. Stopping access leaves that asset in place.','warn'):''}
   </aside>
   ${a?`<section class="devBox">${technicalHeading('list','Try a tool')}${clientRecipe()}</section>`:''}
  </div>
 </div></div></div>`;
}
function showSupportSummary(result){
 // Allowlisted fields only. Do not serialize editor errors, file paths, client keys or drafts.
 const editor=state.editor,build=editor?.report;
 diagnosis=JSON.stringify({...result,runtime:state.runtime,studio:{projectLinked:state.mode==='project',unsynced:!!state.unsynced,
   endpointEnabled:!!state.agent,clientCount:state.agent?.clients||0,
   editor:editor?{lastCheck:editor.action,result:editor.ok?'verified':editor.reason,expired:!checkedNow(),errors:build?.errors,warnings:build?.warnings}:'unchecked'}},null,2);
 promptBox('Support summary',`<p>Inspect the local report before sharing. Paths, names, messages, access tokens and catalog contents are excluded.</p><pre class="textBox diagnosticJSON" tabindex="0">${esc(diagnosis)}</pre>`,'Copy summary',()=>{copyText(diagnosis);hidePrompt();},'primary','Close');
}
function developmentAction(action,key){
 if(guideAction(action,key))return true;
 switch(action){
  case 'migrationReview':request('migrationReview',{proposal:key,agentRevision:state.agent?.revision},proposalReview);return true;
  case 'declineMigration':request('migrationDecision',{proposal:key,agentRevision:state.agent?.revision,approve:false},()=>toast('Migration approval cleared'));return true;
  case 'recipe':howTo=key;break;
  case 'copyCall':copyText(JSON.stringify(recipes[howTo][2][Number(key)][1],null,2));return true;
  case 'copyEndpoint':if(state.agent)copyText(state.agent.url);return true;
  case 'editorTab':case 'showReceipt':connectionView=key;break;
  case 'doctor':request('doctor',{},showSupportSummary);return true;
  case 'showSourceLine':{
   codeView='source';codeQuery='';foldMetadata=false;
   const view=()=>requestAnimationFrame(()=>{
     const el=$$('#codeText .codeLine').find(x=>x.dataset.n===key);
     if(el){el.classList.add('linkedError');el.tabIndex=-1;el.focus({preventScroll:true});el.scrollIntoView({block:'center'});toast('Generated line '+key+' · Verify against the saved build.');}
     else toast('The saved response refers to a line outside this preview.');
   });
   page='verse';if(code){render();view();}else request('preview',{},view);
   return true;
  }
  default:return false;
 }
 const saved=remember();render();restore(saved);
 if(action==='showReceipt')$('.receipt h3')?.scrollIntoView({block:'nearest'});
 return true;
}

function proposalLabel(a){
 const p=a.proposal;if(!p)return '';
 return `<div class="requestCard">
  <div class="line">${icon('shield',20)}<b>${p.approved?'Draft migration approved':'Migration needs review'}</b></div>
  <p>${p.mode==='catalog-only-migration'?'Catalog only':'Full project request'} · ${p.records} ${p.records===1?"record":"records"} · ${p.seconds}s ${p.approved?"to apply":"to review"}</p>
  <div class="line wrap">${p.approved?'':btn('migrationReview','Review migration','split','primary',p.id)}
  ${btn('declineMigration',p.approved?'Revoke approval':'Decline','','quiet',p.id)}</div>
 </div>`;
}
function proposalReview(v){
 const p=v.proposal,partial=p.mode==='catalog-only-migration',changed=v.identities.filter(a=>a.beforeConfiguration&&a.beforeConfiguration.verseKey!==a.effective.verseKey);
 const first=v.identities.find(x=>x.beforeConfiguration);
 const moduleChanges=first?Object.keys(first.effective.modules).filter(k=>first.beforeConfiguration.modules[k]!==first.effective.modules[k]):[];
 const label=partial?'Partial migration':'Project migration';
 const pairs=Object.entries(v.parity[0]||{}).filter(([,pair])=>pair&&typeof pair==='object'&&Object.hasOwn(pair,'proposed')).map(([k])=>k);
 const fields=value=>value===null?'None':typeof value==='object'?JSON.stringify(value,null,2):String(value);
 const rows=v.parity.map(row=>{
    const item=v.identities.find(a=>a.targetId===row.proposedId),old=item?.beforeConfiguration,after=item?.effective;
    return `<details class="mapping">
      <summary><span class="grow"><strong>${esc(row.name.proposed)}</strong><small>${esc(row.legacySourceIdentity)}</small></span>
      ${old&&after&&old.verseKey!==after.verseKey?`<span class="keySwap"><code>${esc(old.verseKey)}</code>${icon('arrow',15)}<code>${esc(after.verseKey)}</code></span>`:badge(old&&JSON.stringify(old.paths)!==JSON.stringify(after.paths)?'Paths change':'Matched',old&&JSON.stringify(old.paths)!==JSON.stringify(after.paths)?'blue':'green')}</summary>
      <div class="mappingBody">
       <p>${esc(row.kind.replaceAll('_',' '))} · ${esc(row.proposedId)}</p>
       ${after?`<h4>Published paths</h4>${Object.entries(after.paths).map(([k,path])=>`<div><b>${esc(fieldLabel(k))}</b><div>${old?.paths?.[k]&&old.paths[k]!==path?`<del>${esc(old.paths[k])}</del>`:''}<code>${esc(path)}</code></div></div>`).join('')}`:''}
       <h4>Source evidence and proposed terms</h4>
       ${pairs.filter(k=>k!=='publicIdentity'&&row[k]).map(k=>`<div><b>${esc(fieldLabel(k))}</b><div>${fields(row[k].legacy)!==fields(row[k].proposed)?`<del>${esc(fields(row[k].legacy))}</del>`:''}<span>${esc(fields(row[k].proposed))}</span></div></div>`).join('')}
      </div></details>`;
 }).join('');
 const scope=partial?'Catalog only. Asset imports, gameplay Verse, wiring and compilation remain separate.':'This approval covers only the displayed UTM draft changes. Editor actions need their own checks.';
 promptBox('Review migration',`<section class="proposalPanel">
    <div class="proposalHead"><div class="line spread">${badge(label,partial?'gold':'blue')}<code>${esc(v.revision)}</code></div>
    <h3>${esc(fileName(v.project))}</h3><p class="selectable">${esc(v.project)}</p>
    ${deltaStats(v.review)}</div>
    ${notice(scope,'warn')}
    ${moduleChanges.map(k=>`<div class="moduleChange"><b>${esc(fieldLabel(k))} module</b><span class="keySwap"><code>${esc(first.beforeConfiguration.modules[k])}</code>${icon('arrow',15)}<code>${esc(first.effective.modules[k])}</code></span></div>`).join('')}
    <h3>Identity map <span>${changed.length} key${changed.length===1?'':'s'} to retire · ${v.parity.length} records</span></h3>
    <p>Check the agent’s source evidence in each record. Gameplay still needs a live test.</p>
    <div class="mappingList">${rows}</div>
    <h3>All changes</h3>${changeCards(v.review,true)}
    <p>Approval lasts up to 30 seconds for one exact request. You can undo the draft. Saving Verse requires a separate decision.</p>
 </section>`,v.review.changes.length?'Allow draft migration':'',()=>request('migrationDecision',{proposal:p.id,approve:true,agentRevision:v.revision},()=>toast('One migration approved · No file written')));
 $('#prompt').classList.add('reviewDialog');
}


// Observations are scoped to this open project and stop with the window.
// A check can neither save a file nor compile or extend a client's consent.
let observationTimer,textureReceipt=null;
function scheduleObservation(){
 clearTimeout(observationTimer);
 const schedule=state?.monitor;
 if(!schedule?.enabled||schedule.busy||document.hidden||state.mode!=='project')return;
 const revision=state.revision;
 function submit(){
    if(!state.monitor?.enabled||state.revision!==revision||document.hidden)return;
    if(job||pending||$('#prompt').open||document.activeElement?.matches('input,textarea,select')){
       observationTimer=setTimeout(submit,3000);return;
    }
    post('watchTick');
 }
 observationTimer=setTimeout(submit,Math.max(250,Number(schedule.waitMs)||0));
}
document.addEventListener('visibilitychange',()=>{if(state)scheduleObservation();});
function acceptObservation(message){
 if(!state||state.revision!==message.revision)return;
 state.monitor=message.monitor;
 const old=state.editor;
 state.editor=message.editor;
 if(message.changed){
    const changed=old?.ok!==state.editor?.ok||old?.reason!==state.editor?.reason||
       old?.report?.processStart!==state.editor?.report?.processStart;
    if(changed) {
       textureReceipt=null;
       recordConnection('observe',state.editor.report,state.editor.error);
       toast(state.editor.ok?'Editor ownership verified':state.monitor.paused?'Automatic checks paused':'Waiting for the editor');
    }
 }
 if(page==='editor'&&!$('#prompt').open&&!document.activeElement?.matches('input,textarea,select')){
    const saved=remember();render();restore(saved);
 }else{
    const button=$('.toolbar .status');
    if(button){
        button.classList.toggle('ok',checkedNow());
        const label=checkedNow()?'Editor verified':state.monitor?.enabled?'Checking editor':state.editor?.ok?'Recheck editor':'Check editor';
        button.innerHTML=`<i class="dot"></i>${esc(label)}${icon('down',13)}`;
    }
    updateCheckedTime();
 }
 scheduleObservation();
}
function invalidateEditor(){
 if(!state.editor&&!state.monitor?.enabled&&!textureReceipt)return;
 clearTimeout(observationTimer);
 post('forgetEvidence');state.editor=null;textureReceipt=null;state.monitor={enabled:false};
 const status=$('.toolbar .status');
 if(status){status.classList.remove('ok');status.innerHTML='<i class="dot"></i>Check editor'+icon('down',13);}
 const area=$('#freshCheck');if(area){area.classList.remove('passed');area.textContent='Recheck Wine settings';}
 const controls=$('#watchOptions');if(controls)controls.outerHTML=watchOptions();
}
function canTransfer(){
 return state.mode==='project'&&(state.os==='windows'||checkedNow());
}
function watchOptions(){
 const plan=state.monitor||{},on=!!plan.enabled;
 const monitorLabel=plan.paused?'Automatic checks paused':plan.busy?'Checking editor…':
      on&&plan.failures?'Waiting to reconnect':on?'Automatic checks on':'Manual checks';
 const note=plan.paused?'Resolve the connection issue and enable checks again.':
   on?'This project only. Checks pause while the window is hidden.':'Retry when the editor starts or restarts. No automatic compile or save.';
 const live=textureReceipt?.revision===state.revision;
 const note2=live?`${textureReceipt.textureCount} verified at ${humanTime(textureReceipt.at)} · ${fileName(state.source)}`:
   'Check referenced Texture2D objects using the editor’s Epic MCP connection.';
 const canVerify=state.mode==='project'&&(state.os!=='linux'||checkedNow());
 return `<div class="watchOptions" id="watchOptions">
    <section><i class="miniIcon ${on?'teal':''}">${icon('activity',18)}</i><div class="grow"><b>${monitorLabel}</b>
       <p>${esc(note)}</p></div>${btn('toggleMonitor',on?'Stop':'Enable',on?'':'bolt','small')}</section>
    <section><i class="miniIcon ${live?'teal':''}">${icon(live?'done':'image',18)}</i><div class="grow"><b>${live?'Project textures verified':'Project textures'}</b>
       <p>${esc(note2)}</p></div>${btn('verifyAssets','Verify','','small','',canVerify?'':'disabled title="Check the Wine connection first"')}</section>
 </div>`;
}
function watchAction(action){
 switch(action){
   case 'toggleMonitor':{
     if(state.monitor?.enabled){request('monitor',{active:false});break}
     if(state.os==='linux'&&(!editorConfig.pid||!editorConfig.prefix||!editorConfig.log)){
        showError('Enter the prefix, process ID and active log before enabling automatic checks.');break;
     }
     confirmBox('Check this project automatically?', 'UTM verifies the editor process, current log and local Workflow listener. Checks use increasing delays on failure and stop on a project mismatch. They end when you leave the project.','Enable checks',()=>request('monitor',{active:true,...editorArgs()}));
     break;
   }
   case 'verifyAssets':
     confirmBox('Verify project textures?',`UTM will ask Epic MCP to confirm the open project and check ${rows.length} listing references. This read-only check uses the editor’s Python scripting tools.`,'Verify textures',()=>request('verifyAssets'));break;
   default:return false;
 }
 return true;
}

