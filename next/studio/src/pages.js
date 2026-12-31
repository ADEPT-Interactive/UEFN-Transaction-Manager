function recentList(){
 return state.recent.length?`<div class="recentList">${state.recent.map((p,i)=>`<button data-do="recent" data-k="${i}" class="recentItem" title="${esc(p)}">
  <span class="miniIcon">${icon(p.toLowerCase().endsWith('.uefnproject')?'folder':'file',20)}</span>
  <span class="grow cut"><b class="cut">${esc(fileName(p))}</b><small class="cut">${esc(p)}</small></span>${icon('right',16)}
  </button>`).join('')}</div>`:'';
}
function welcome(){
 return `<main id="main" class="landing" tabindex="-1"><div class="welcome">
 <header class="line spread"><div class="brand">${mark}<span><b>UEFN</b>Transaction Manager</span></div><div class="line">${tool('updates','Offline updates','download')}${tool('finder','Quick find · Ctrl+K','search')}${tool('theme',document.documentElement.dataset.theme==='dark'?'Switch to light':'Switch to dark',document.documentElement.dataset.theme==='dark'?'sun':'moon',document.documentElement.dataset.theme==='dark'?'light':'dark')}${tool('shortcuts','Shortcuts · F1','keyboard')}</div></header>
 <div class="splash">
   <div class="splashCopy"><div class="upper">UEFN Transaction Manager</div>
     <h1>Build your island’s<br>catalog.</h1>
     <p>Design offers, try your store as a player and test purchases locally before you sync Verse.</p>
     <div class="line wrap">${btn('open','Open project','folder','primary')}${btn('new','New catalog','plus','secondary')}</div>
   </div><div class="scenery">${panorama()}</div>
 </div>
 ${state.os==='windows'?`<div class="detectLine">${btn('detect','Find current UEFN project','target','quiet')}</div>`:''}
 <div class="startOptions">
   <button data-do="example" class="startCard"><span class="miniIcon lilac">${icon('trail',22)}</span><span><b>Explore Summit Isles</b><small>Open a sample store and run local tests.</small></span>${icon('right',18)}</button>
   <button data-do="open" class="startCard"><span class="miniIcon teal">${icon('file',21)}</span><span><b>Open a local file</b><small>Catalog JSON, managed Verse or a snapshot.</small></span>${icon('right',18)}</button>
 </div>
 ${state.recent.length?`<section class="recent"><div class="line spread"><h2>Recent</h2>${btn('forget','Clear list','','quiet')}</div>${recentList()}</section>`:`<div class="landingFoot"><span>${icon('shield',16)} Files stay local until you choose to share them.</span><span>Version ${esc(state.version)}</span></div>`}
 </div></main>`;
}
function pageLayout(title,subtitle,body,actions='',cls=''){
 return `<div class="pageBody ${cls}" data-scroll="${page}"><div class="content">
    <div class="pageHead"><div><h1>${esc(title)}</h1><p>${esc(subtitle)}</p></div><div class="line wrap">${actions}</div></div>
    ${body}</div></div>`;
}
function block(title,body,info='',actions=''){
 return `<section class="panel"><div class="panelHead"><h2>${esc(title)}</h2>${actions}</div>${info?`<p>${esc(info)}</p>`:''}${body}</section>`;
}
function pairList(entries){
 return `<dl>${Object.entries(entries).map(([k,v])=>`<dt>${esc(k)}</dt><dd>${esc(v??'—')}</dd>`).join('')}</dl>`;
}
function dataLine(glyph,title,body,actions='',cls=''){
 return `<div class="dataLine"><span class="miniIcon ${cls}">${icon(glyph,19)}</span><div class="grow"><b>${esc(title)}</b><p>${esc(body)}</p></div>${actions}</div>`;
}
function projectsPage(){
 const target=state.mode==='project'?dataLine('code','Managed Verse file',state.targetFile,btn('targetFile','Select target','file','secondary')):'';
 const location=state.source?block('Project files',target+pairList({'Source':state.source,'Managed Verse':state.managed||'Unlinked','State':state.first?'First file pending':state.dirty?'Draft changes':'Opened'}),'',btn('reload','Reload','refresh','small')):'';
 const results=discovered.map((r,i)=>dataLine('folder',fileName(r.path),r.path,btn('project',r.managed?'Open':'Set up','right','small',i))).join('');
 return pageLayout('Projects','Open an island or work with a standalone catalog.',
 projectCard()+location+block('Preset exchange',dataLine('file','Open a 4.x preset','Review an import before replacing your draft. Projects keep published identities and reserve retired keys.',btn('preset','Review import','download','small'))+dataLine('export','Save a preset copy','Export your draft and generator settings to a new JSON file.',btn('export','Export','export','small')))+block('Find projects',`<div class="formStack">${field('Projects folder','projectsRoot',lastRoot,{placeholder:state.os==='windows'?'D:\\Islands':'/home/me/Islands'})}
 <div class="line">${btn('discover','Search folder','search','secondary')}</div></div>${results|| (lastRoot?'<p>No projects found here.</p>':'')}`,
 'Searches the selected folder and its immediate subfolders for .uefnproject files.',state.os==='windows'?btn('detect','Check current log','target','small'):'')+
 (state.recent.length?block('Recent files',recentList(),'',btn('forget','Clear list','','quiet')):'')+
 block('Local catalogs',dataLine('trail','Summit Isles','Explore an editable example without linking to UEFN.',btn('example','Explore','arrow','small'))),
 btn('new','New catalog','plus','secondary')+btn('open','Open','folder','primary'));
}
let lastRoot='',editorConfig={prefix:'',log:'',pid:''};
function storesPage(){
 const stores=[{id:'',name:'All Offers',entries:state.catalog.storefrontMembership?.allOffers||[]},...focused()];
 if(!stores.some(s=>s.id===storeId)){storeId='';currentStore=null;}
 if(!currentStore)currentStore=clone(stores.find(s=>s.id===storeId));
 return pageLayout('Storefronts','Arrange offers in the order players will see them.',
 `<div class="storeLayout"><nav class="storeNav" aria-label="Storefronts">${stores.map(s=>`<button data-do="storeTab" data-k="${esc(s.id)}" aria-pressed="${storeId===s.id}">${icon(s.id?'store':'grid',17)}<span class="grow cut">${esc(s.name)}</span>${count(s.entries?.length||0)}</button>`).join('')}</nav>
 <section class="panel" id="storeArea"></section></div>`,
 isReview()?'':btn('newStore','New storefront','plus','primary'));
}
function updateStoreView(){
 const area=$('#storeArea'),s=currentStore;
 if(!area||!s)return;
 area.innerHTML=`${returnToChecks?btn('returnChecks','Back to validation','left','quiet backCheck'):''}<fieldset class="formStack" id="storeEditor" ${isReview()?'disabled':''}>
   ${s.id?`${field('Storefront name','storeName',s.name,{limit:50})}
      ${toggle('Generate trigger binding','storeTrigger',s.generateTriggerBinding,'Expose a trigger for this storefront on the device.')}
      <div class="line spread"><span class="mono cut">${esc(s.verseKey)}</span>${btn('deleteStore','Delete','trash','quiet negative')}</div>`:
      `<h2>All Offers</h2><p>This storefront can contain primary offers, alternates and bundles. The device’s open button is managed in Settings.</p>`}
   <div class="line spread"><h3>Items ${count(s.entries.length)}</h3>${btn('addMember','Add item','plus','small')}</div>
   ${s.entries.length?members(s.entries):'<p>No items yet. Add offers to this storefront to make them available here.</p>'}
 </fieldset><div id="inlineError" role="alert"></div>
 ${isReview()?'':`<div class="editorFoot"><small id="pendingMsg"></small>${btn('reset','Reset','','quiet','','id="reset"')}${btn('applyStore','Apply','check','primary','','id="apply"')}</div>`}`;
 updateFooter();
}
function storeInput(el){
 if(el.dataset.field==='storeName')currentStore.name=el.value;
 if(el.dataset.field==='storeTrigger')currentStore.generateTriggerBinding=el.checked;
 markPending();
}
let codeView='source',codeQuery='',matchIndex=0;
function versePage(){
 const count=code?.verse.split('\n').length||0;
 const manage=state.managed?btn('sync','Sync draft','cloud','secondary','',state.unsynced?'':'disabled'):'';
 const tabs=[['source','Source'],['contract','API reference'],['setup','Setup'],['examples','Examples']];
 return pageLayout('Verse studio',state.managed?fileName(state.managed)+' · Generated from your current draft':'Preview generated code for this catalog.',
 code?`<section class="codePanel">
   <div class="line spread wrap codeTop"><div class="tabs">${tabs.map(([v,label])=>`<button data-do="codeView" data-k="${v}" aria-pressed="${codeView===v}">${label}</button>`).join('')}</div>
      <div class="line">${(codeView==='source'?tool('fold',foldMetadata?'Expand metadata':'Fold metadata','layers'):'')+(codeView==='setup'?'':tool('copyText',codeView==='contract'?'Copy full API contract':'Copy complete source','copy','code'))}${tool('preview','Regenerate','refresh')}</div></div>
   ${codeView==='contract'?referenceShell():codeView==='setup'?setupView():`<div class="codeControls line">
      <label class="search">${icon('search',16)}<input id="verseSearch" placeholder="Find in Verse" value="${esc(codeQuery)}" aria-label="Find in displayed code"></label>
      <small id="matchCount"></small>${tool('prevMatch','Previous match','up')}${tool('nextMatch','Next match','down')}
   </div>
   <pre id="codeText" data-scroll="code" tabindex="0" aria-label="Generated preview"></pre>`}
   <div class="resultsFoot"><span>${icon('code',15)} ${count} source lines</span><span>${esc(code.contract?.generatedDeviceClass||'Verse')}</span></div>
 </section>`:blank('code','Generate a preview','Resolve any catalog issues before generating managed Verse.',btn('preview','Generate','refresh','secondary')),
 isReview()?badge('Read only','purple'):btn('exportVerse','Export Verse','download','secondary')+manage+btn('compile','Compile','play','primary','',state.mode==='project'&&state.projectOptions.workflow&&!state.first&&!state.unsynced?'':'disabled'),'versePage');
}
function displayCode(){
 if(!code)return '';
 if(codeView==='source')return code.verse;
 if(!code.contract)return 'This schema has no managed API reference.';
 return codeView==='examples'?[...(code.contract.examples||[]),...(code.contract.callbackExamples||[]),...(code.contract.runtimeConstraints||[])].map(x=>typeof x==='string'?x:JSON.stringify(x,null,2)).join('\n\n'):JSON.stringify(code.contract,null,2);
}
function paintCode(offset=0){
 if(codeView==='contract'){renderReference();return;}
 const el=$('#codeText');if(!el)return;
 const q=$('#verseSearch').value;
 if(q!==codeQuery)matchIndex=0;
 codeQuery=q;
 const source=displayCode();
 const needle=q.toLowerCase(),hits=[];
 const lines=sourceLines(source,q);
 const slice=(line,num)=>{
    const i=needle?line.toLowerCase().indexOf(needle):-1;
    if(i>=0){hits.push(num);return esc(line.slice(0,i))+'<mark>'+esc(line.slice(i,i+q.length))+'</mark>'+esc(line.slice(i+q.length));}
    if(line.trimStart().startsWith('#'))return `<span class="comment">${esc(line)}</span>`;
    if(line.length>1400)return esc(line);
    return line.split(/("(?:[^"\\]|\\.)*"|\b(?:using|class|module|public|private|final|override|concrete|var|if|else|for|logic|int|float|string|void|return|true|false|struct|suspends|decides)\b)/g).map((part,k)=>k%2?`<span class="${part.startsWith('"')?'literal':'keyword'}">${esc(part)}</span>`:esc(part)).join('');
 };
 el.innerHTML=lines.map(({text:s,n,folded})=>`<span class="codeLine" data-n="${n}">${folded?'<button class="folded" data-do="fold">'+esc(s)+'</button>':slice(s,n)}\n</span>`).join('');
 matchIndex=hits.length?(matchIndex+offset+hits.length)%hits.length:0;
 $('#matchCount').textContent=needle?(hits.length?`${matchIndex+1} / ${hits.length} lines`:'No matches'):'';
 const target=el.querySelectorAll('mark')[matchIndex];
 if(target){target.classList.add('found');target.scrollIntoView({block:'center',inline:'center'});}
}
function editorArgs(){
 return {prefix:editorConfig.prefix,log:editorConfig.log,pid:Number(editorConfig.pid)};
}
function agentConfig(){
 if(!state.agent)return '';
 const url=clientType==='legacy'?state.agent.legacyUrl:state.agent.url;
 return clientType==='toml'?`[mcp_servers.utm-mcp]\nurl = "${url}"`:JSON.stringify({[clientType==='vscode'?'servers':'mcpServers']:{'utm-mcp':{type:'http',url}}},null,2);
}
let clientType='mcp';
function otherPage(){
 return ({changes:changesPage,shop:shopPage,audit:auditPage,bench:benchPage,stores:storesPage,verse:versePage,checks:checksPage,agents:agentsPage,projects:projectsPage,editor:editorPage,settings:settingsPage,history:recoveryPage})[page]();
}
function copyText(text){
 const el=document.createElement('textarea');el.value=text;el.setAttribute('readonly','');el.className='offscreen';
 const target=document.activeElement;
 ($('#prompt').open?$('#prompt'):document.body).appendChild(el);el.select();
 const copied=document.execCommand('copy');
 el.remove();target?.focus();if(copied)toast('Copied to clipboard');else showError('Copy unavailable. Select the text and use Ctrl+C.');
}
function pageAction(action,key,el){
 switch(action){
    case 'theme':chooseTheme(key);break;
    case 'targetFile':{
        if(state.unsynced||state.agent){showError('Sync or undo draft changes and stop agent access before switching files.');break;}
        promptBox('Select a managed file',`<div class="formStack">
        <p>Open an existing UTM source in this project’s Content folder, or set a filename for a new catalog.</p>
        ${field('Verse filename','targetFile',state.targetFile,{help:'Use letters, digits and underscores. Start with a letter or underscore and end in .verse.',extra:'autofocus'})}
        ${notice('UTM remembers this choice with the recent project. Switching files leaves the previous file unchanged.')}
        </div>`,'Use filename',()=>request('targetFile',{target:$('#i_targetFile').value},()=>{page='projects';toast('Project target selected');}));
        break;
    }
    case 'editModules':{
       const names={assetFolderName:'Public icon folder',deviceClassName:'Device class',infoModuleName:'Metadata module',entitlementsModuleName:'Entitlements module',offersModuleName:'Offers module',pricesModuleName:'Prices module'};
       const inputs=Object.entries(names).map(([key,label])=>field(label,key,state.catalog.generatedModuleConfiguration[key])).join('');
       promptBox('Generator names',`<div class="formStack"><p>Choose distinct Verse identifiers. Editing the asset folder does not move existing textures.</p>${inputs}</div>`,'Apply',()=>request('modules',{fields:Object.fromEntries(Object.keys(names).map(k=>[k,document.getElementById(safeId(k)).value.trim()]))}));
       break;
    }
    case 'detect':guard(()=>request('detect',{},v=>confirmBox('Open the last project in the log?',v.path+' — The log can be out of date. Verify the editor separately before compiling.','Open project',()=>request('useDetected'))),true);break;
    case 'preset':guard(()=>request('preset',{},presetReview));break;
    case 'forget':confirmBox('Clear recent files?','This only clears the list of shortcuts. Your project files will remain where they are.','Clear list',()=>request('forget'));break;
    case 'discover':lastRoot=$('#i_projectsRoot').value;request('discover',{root:lastRoot});break;
    case 'inspect':case 'inspectReply':case 'inspectLog':case 'history':case 'preview':request(action);break;
    case 'copyText':copyText(key==='agent'?agentConfig():key==='manager'?managerSnippet():key==='apiExample'||key==='apiCallback'?document.getElementById(key).textContent:displayCode());break;
    case 'fold':foldMetadata=!foldMetadata;codeQuery='';render();break;
    case 'apiItem':apiSelected=key;renderReference();$('#apiList [aria-pressed=true]')?.focus();break;
    case 'codeView':codeView=key;codeQuery='';matchIndex=0;render();break;
    case 'prevMatch':case 'nextMatch':paintCode(action==='prevMatch'?-1:1);break;
    case 'connect':request('connect',editorArgs());break;
    case 'compile':{
        if(state.mode!=='project'){toast('Open a project descriptor before compiling.');return;}
        if(!state.projectOptions.workflow){showError('Compile is off for this catalog. Turn it on in Settings.');return;}
        if(state.first||state.unsynced||pending){toast('Apply and sync draft changes before compiling.');return;}
        if(state.os==='linux'&&!editorConfig.pid){navigate('editor');showError('Enter a prefix, log and editor PID.');return;}
        confirmBox('Compile saved Verse?',`UTM will verify the project and request a Workflow compile in the open editor for ${state.label}.`,'Compile',()=>request('compile',editorArgs()));break;
    }
    case 'enableAgent':{
        const port=$('#i_port').valueAsNumber;
        if(!Number.isInteger(port)||port<0||port>65535){showError('Choose a port between 0 and 65535.');return;}
        confirmBox('Enable local MCP access?','Local clients can inspect this project and edit this shared draft. Texture adoption can create assets immediately. Saving requires separate approval.','Enable access',()=>request('agent',{enable:true,port}));break;
    }
    case 'stopAgent':request('agent',{enable:false});break;
    case 'authorize':{
        const agentRevision=state.agent.revision,activity=state.agent.activities.find(a=>a.mode==='mutating')?.id;
        if(!activity) {showError('This activity has ended.');return;}
        promptBox('Approve agent save',`<div class="formStack"><p>Allow one save of this exact draft within 25 seconds. This creates a recovery record.</p>${pairList({Project:state.source,Revision:agentRevision,Offers:rows.length,Storefronts:focused().length+1})}</div>`,'Authorize save',()=>{
            hidePrompt();request('authorize',{agentRevision,activity});
        });break;
    }
    case 'storeTab':guard(()=>{currentStore=null;storeId=key;render();});break;
    case 'applyStore':if(!conflict)request('store',{id:storeId,name:currentStore.name,binding:!!currentStore.generateTriggerBinding,entries:currentStore.entries});break;
    case 'deleteStore':guard(()=>confirmBox('Delete storefront?','This retires the storefront’s Verse key. Individual offers remain in your catalog.','Delete',()=>request('store',{id:storeId,delete:true},()=>storeId=''),true));break;
    case 'deferCopy':deferredCopies.add(key);$('.resumeDraft')?.remove();$('#main').focus({preventScroll:true});break;
    case 'localReview':guard(()=>request('localReview',{key},compareWork));break;
    case 'localSave':{
       if(state.mode!=='project'){toast('Open a project to keep local drafts. Use Ctrl+S to export a catalog.');break;}
       if(pending||!state.unsynced){toast('Apply an edit before saving a local draft.');break;}
       request('localSave',{},()=>toast('Saved to Recovery · Verse unchanged'));break;
    }
    case 'recoveryReview':case 'restoreFile':guard(()=>request(action,{record:key},recoveryComparison));break;
    case 'recoveryFilter':recoveryFilter=key;render();break;
    case 'shortcuts':promptBox('Keyboard shortcuts',pairList({'Find offers, projects and actions':'Ctrl + K','Change view size':'Ctrl + / −','Reset view size':'Ctrl + 0','Open project or file':'Ctrl + O','New catalog or offer':'Ctrl + N','Search offers or Verse':'Ctrl + F','Move through offers':'↑   ↓','Focus inspector':'Enter','Apply edits':'Ctrl + Enter','Undo draft change':'Ctrl + Z','Export catalog copy':'Ctrl + S','Save local project draft':'Ctrl + Shift + S','Compile saved project':'F7','Close panel or reset':'Esc','Keyboard shortcuts':'F1'}));break;
 }
}
document.addEventListener('input',e=>{
 const field=e.target.dataset.field;
 if(page==='editor'&&Object.hasOwn(editorConfig,field)){editorConfig[field]=e.target.value;invalidateEditor();}
 if(field==='config'){clientType=e.target.value;$('#agentConfig').textContent=agentConfig();$('#routeHint').textContent=routeHint();}
 if(field==='binding')request('binding');
 if(field==='retainDraft')request('retainDraft',{enabled:e.target.checked},()=>requestAnimationFrame(()=>$('#i_retainDraft')?.focus({preventScroll:true})));
 if(field==='workflowSetting')request('workflowSetting',{enabled:e.target.checked},()=>requestAnimationFrame(()=>$('#i_workflowSetting')?.focus({preventScroll:true})));
});

