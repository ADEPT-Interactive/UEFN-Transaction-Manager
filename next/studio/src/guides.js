// Guide setup stays separate from MCP authorization and client configuration.
const guideClients=[['codex','Codex'],['claude','Claude Code'],['cursor','Cursor']];
const guideActions={
 install:['Install skill','Create a new UTM guide in this client’s skills directory.'],
 update:['Update skill','Keep the verified guide in a recovery folder before installing this version.'],
 restore:['Restore previous skill','Reinstate the verified earlier guide. Any newer copy stays in the recovery folder.'],
 remove:['Remove skill','Move this copy outside the client’s skills directory. Keep all its files in recovery.']
};
const guideNames={
 'SKILL.md':'Getting started','agent-setup.md':'Connection','catalog-workflow.md':'Catalog edits',
 'tool-discovery.md':'Permissions','new-project-workflow.md':'First save','asset-adoption.md':'Icons',
 'transaction-semantics.md':'Player scenarios','verification.md':'Verification',
 'dynamic-transactions.md':'Runtime pricing','existing-project-adoption.md':'Migration'
};
let guideView=null,guideDocument=null;
function guideCard(){
 return `<section class="devBox guideCard">
  <div class="guideEmblem" aria-hidden="true">${icon('guide',24)}</div>
  <div><h3>Agent skill</h3><p>Give Codex, Claude Code or Cursor a local guide to your catalog and its Verse workflow.</p></div>
  <div class="line wrap">${btn('guideStart','Set up skill','layers','secondary')}${btn('guideBrowse','Read guide','guide','quiet')}</div>
 </section>`;
}
function guidePopup(title,content,label='',run=null,style='primary'){
 const el=$('#prompt');
 el.classList.add('guideDialog');
 promptBox(title,content,label,run,style);
 el.querySelector('.dialogBody').scrollTop=0;
}
function setupGuide(v){
 guideView=v;
 const tabs=pillBar('guideInspect',guideClients,v?.client);
 const lead=`<p class="guideIntro">This skill teaches an agent how to check the active project, test offers and review a change before saving. You control the project connection separately.</p>`;
 if(!v){
   guidePopup('Choose an agent',lead+`<div class="guidePick">${guideClients.map(([key,title])=>btn('guideInspect',title,'right','secondary',key)).join('')}</div>
   <p>Choose a client to check its local UTM folder. You’ll see the destination and files before anything changes.</p>`);
   $('#prompt [data-do="guideInspect"]')?.focus();
   return;
 }
 const labels={absent:'No skill installed',legacy:'4.x installed',earlier:'Earlier version',current:'Up to date',protected:'Custom folder'};
 const action=guideActions[v.action];
 const protectedFolder=!action||v.state==='protected'||v.backup==='protected';
 const copy=(v.state==='current'?'Reload the client to use these instructions. Enabling MCP access is a separate step.':
              v.state==='legacy'?'UTM recognized your original skill and can restore it after the update.':
              v.state==='earlier'?(v.backup==='legacy'?'Update your guide and keep both the original 4.x guide and your earlier version. You can restore 4.x at any time after the update.':'An earlier UTM guide is installed. You can restore it after updating.'):
              ['legacy','earlier'].includes(v.backup)?'The old guide is safe in recovery. Restore it before trying another update.':
              'Only this client’s UTM skill folder will be added. Your MCP configuration stays as it is.');
 const message=protectedFolder?notice('Local changes, extra files or an unfamiliar recovery folder were found. UTM will leave them untouched. You can still read and copy the bundled instructions.','warn'):
  `<p>${esc(copy)}</p>`;
 const receipt=v.changed?`<div class="guideResult" role="status">${icon('check',17)}${esc(v.state==='absent'?'Skill moved to recovery':['legacy','earlier'].includes(v.state)?'Previous skill restored':'Guide installed and verified')}</div>`:'';
 const pathLine=(label,p)=>`<div class="guidePath"><b>${esc(label)}</b><code tabindex="0">${esc(p.replace(/^.*?([\\/]\.(?:agents|claude|cursor)[\\/])/,'~$1'))}</code>${tool('guideCopyPath','Copy '+label.toLowerCase(),'copy',label)}</div>`;
 guidePopup('Agent skill',`${tabs}${receipt}<div class="guideStatus">
  <div class="line spread"><strong>${esc(v.label)}</strong>${badge(labels[v.state],v.upToDate?'good':'blue')}</div>
  ${message}${pathLine('Client folder',v.targetPath)}
  ${(['legacy','earlier'].includes(v.backup)||v.retained)?pathLine('Recovery folder',v.recoveryPath):''}
 </div><div class="line wrap">
  ${btn('guideBrowse','Read guide','guide','secondary')}
  ${v.installed?btn('guideShow','Open folder','folder','quiet'):''}
 </div>`,
 action&&!protectedFolder?action[0]+'…':'',()=>reviewGuide(v),v.action==='remove'?'secondary':'primary');
 $('#prompt [aria-pressed="true"]')?.focus();
}
function reviewGuide(v){
 const [title,summary]=v.action==='restore'&&v.backup==='legacy'?['Restore 4.x','Reinstate the original 4.x skill and retain any newer version in recovery.']:guideActions[v.action];
 const install=['update','install'].includes(v.action);
 const files=install?`<details><summary>${v.files.length} Markdown files and a verification record</summary>
   <ul>${v.files.map(f=>`<li><code>${esc(f.path)}</code></li>`).join('')}</ul></details>`:'';
 const content=`<div class="guideStatus"><strong>${esc(v.label)}</strong><p>${esc(summary)}</p>
  <code class="guideDestination">${esc(v.targetPath)}</code>${files}</div>
  <p>Only the UTM instructions change. Project files and MCP access stay as they are.</p>`;
 guidePopup(title+'?',content,title,()=>{
    request('guideChange',{client:v.client,action:v.action,review:v.review},result=>{
      if($('#prompt').open)setupGuide(result);
      else toast('Agent skill updated');
    });
 },v.action==='remove'?'danger':'primary');
}
function guideArticle(body){
 // This renderer only receives the reviewed, embedded Markdown documents.
 const words=line=>esc(line)
  .replace(/\x60([^\x60]+)\x60/g,'<code>$1</code>')
  .replace(/\[([^\]]+)\]\((references\/[a-z-]+\.md)\)/g,'<button class="guideCross" data-do="guideRead" data-k="$2">$1</button>');
 const content=body.replace(/^---\r?\n[\s\S]*?\r?\n---\r?\n/,'').trim();
 return content.split(/\n\s*\n/).map(block=>{
  const items=block.trim().split('\n');
  if(block.startsWith('# '))return `<h3>${words(block.slice(2))}</h3>`;
  if(items.every(s=>/^\d+\. /.test(s)))return '<ol>'+items.map(s=>'<li>'+words(s.replace(/^\d+\. /,''))+'</li>').join('')+'</ol>';
  if(items.every(s=>s.startsWith('- ')))return '<ul>'+items.map(s=>'<li>'+words(s.slice(2))+'</li>').join('')+'</ul>';
  if(items.every(s=>s.startsWith('|')))return '<dl>'+items.slice(2).map(s=>{
   const [,op,details]=s.split('|');return `<dt>${words(op.trim())}</dt><dd>${words(details.trim())}</dd>`;
  }).join('')+'</dl>';
  return `<p>${words(block)}</p>`;
 }).join('');
}
function readGuide(document){
 request('guideRead',{document},r=>{
    if(!$('#prompt').open)return;
    guideDocument=r.body;
    const pages=Object.entries(guideNames).map(([file,label])=>[file==='SKILL.md'?file:'references/'+file,label]);
    const index=pages.findIndex(([k])=>k===document);
    const pageButtons=pages.map(([k,l])=>`<button data-do="guideRead" data-k="${esc(k)}" aria-current="${k===document?'page':'false'}">${esc(l)}</button>`).join('');
    guidePopup('UTM agent guide',`<div class="guideLibrary"><nav aria-label="Guide topics">${pageButtons}</nav>
    <div class="guideDocument">
     <div class="line spread"><b>${esc(pages[index][1])}</b>${btn('guideCopy','Copy text','copy','quiet')}</div>
     <article tabindex="0" aria-label="Guide text">${guideArticle(r.body)}</article>
    </div></div>`);
    const active=$('#prompt [aria-current="page"]');active?.focus({preventScroll:true});active?.scrollIntoView({block:'nearest',inline:'nearest'});
 });
}
function guideAction(action,key){
 switch(action){
  case 'guideStart':setupGuide(null);break;
  case 'guideInspect':request('guideStatus',{client:key},v=>{if($('#prompt').open)setupGuide(v);});break;
  case 'guideBrowse':if(!$('#prompt').open)guidePopup('UTM agent guide','<p>Opening guide…</p>');readGuide('SKILL.md');break;
  case 'guideRead':readGuide(key);break;
  case 'guideCopy':if(guideDocument)copyText(guideDocument);break;
  case 'guideCopyPath':if(guideView)copyText(key==='Client folder'?guideView.targetPath:guideView.recoveryPath);break;
  case 'guideShow':if(guideView?.installed)request('guideReveal',{client:guideView.client,review:guideView.review});break;
  default:return false;
 }
 return true;
}
