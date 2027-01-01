// Compare by stable ID. Only a revision-bound, reviewed transaction can reach the draft.
let review=null,reviewImpact=null,reviewTab='catalog',reviewFromOpen=false;
function resetChanges(switched){
 review=null;reviewImpact=null;
 if(switched){reviewTab='catalog';reviewFromOpen=false;}
}
function loadChanges(){
 if(page==='changes'&&!job&&(!review||reviewTab==='verse'&&!review.verse)){
    request('changes',{fromOpen:reviewFromOpen,includeVerse:reviewTab==='verse'},v=>{
       // Keep local test labels out of copied reports and agent proposals.
       const {checkImpact,...changes}=v;review=changes;reviewImpact=checkImpact;
    });
 }
}
const fieldsHuman={priceVBucks:'Price (V-Bucks)',verseKey:'Verse key',shortDescription:'Short description',durationDescription:'Duration',generateStorefrontBinding:'Generate storefront button binding',iconTexture:'Texture',offerRestrictions:'Purchase restrictions'};
const namesHuman={entitlements:'Entitlement',alternateOffers:'Alternate',bundles:'Bundle',focused:'Storefront',allOffers:'Storefront',project:'Project'};
const fieldLabel=k=>fieldsHuman[k]||k.replaceAll('.',' / ').replace(/([a-z])([A-Z])/g,'$1 $2').replace(/^./,s=>s.toUpperCase());
function entryValue(value,present){
 if(!present)return '<i>Absent</i>';
 if(value===null)return '<i>null</i>';
 if(value===true||value===false)return value?'On':'Off';
 if(Array.isArray(value)&&value.every(i=>i?.entitlementId||i?.bundleId)){
    return value.map(i=>{
       const row=fromRef(i);
       const id=i.offerVerseKey||i.entitlementId||i.bundleId;
       return `<span class="refValue">${esc(row?.name||id)} ${i.quantityBehavior&&i.quantityBehavior!=='fixed'?esc(i.quantityBehavior):i.quantity?'× '+esc(i.quantity):''}<small>${esc(id)}</small></span>`;
    }).join('')||'<i>Empty</i>';
 }
 if(value==='')return '<i>Empty</i>';
 if(typeof value==='object')return '<code>'+esc(JSON.stringify(value,null,2))+'</code>';
 return esc(String(value));
}
function changeCards(delta,preview=false){
 if(!delta?.changes?.length)return blank('done',preview?'No changes to apply':'No changes to review',preview?'This file already matches the draft.':'Applied edits and shared agent activity appear here. Save a copy to share a catalog without syncing Verse.',preview?'':btn('navigate','Edit offers','arrow','secondary','offers'));
 if(delta.changes.length>1&&delta.changes.every(g=>g.changes.length===1&&g.changes[0].field==='priceVBucks'&&Number.isFinite(g.changes[0].before)&&Number.isFinite(g.changes[0].after)))return priceComparison(delta.changes,preview);
 return `<div class="changeSet">${delta.changes.map((group,i)=>{
    const row=itemById(group.id),store=['focused','allOffers'].includes(group.group);
    const severity=group.action==='removed'?'gold':group.action==='added'?'green':'blue';
    const jump=preview?'':store?tool('auditStore','Open storefront','arrow',group.group==='focused'?group.id:''):row?tool('fix','Open listing','arrow',row.id):'';
    return `<article class="diffItem"><div class="diffItemHead">
     ${row?art(row):icon(store?'store':group.group==='project'?'settings':'file',21)}
     <div class="grow"><b>${esc(group.name)}</b><small>${esc(namesHuman[group.group])} · ${esc(group.id)}</small></div>
     ${badge(group.action,severity)}${jump}</div>
     <details ${i<8?'open':''}><summary>${group.changes.length} field${group.changes.length===1?'':'s'} changed</summary>
     <div class="diffField diffLabels"><span>Field</span><span>Before</span><span>After</span></div>
     ${group.changes.map(f=>`<div class="diffField"><b>${esc(fieldLabel(f.field))}</b><div>${entryValue(f.before,f.wasPresent)}</div><div>${entryValue(f.after,f.isPresent)}</div></div>`).join('')}</details>
     </article>`;
 }).join('')}</div>`;
}
function deltaStats(delta){
 return `<div class="deltaStats"><span>${icon('plus',14)}${delta.added} added</span><span>${icon('pen',14)}${delta.modified} edited</span><span>${icon('minus',14)}${delta.removed} removed</span></div>`;
}
function codeChanges(){
 const v=review.verse;
 if(!v)return notice('Comparing generated Verse…');
 return `<section class="reviewCode"><div class="line wrap spread">
    <div class="line wrap">${badge('+'+v.added+(v.added===1?' line':' lines'),'green')}${badge('−'+v.removed+(v.removed===1?' line':' lines'),'gold')}${v.metadataChanged?badge('Manifest changed','blue'):''}${v.lineEndingsChanged?badge('Line endings changed','gold'):''}</div>${btn('navigate','Full Verse','code','small secondary','verse')}</div>
    <p>${review.actualFile?'Saved source compared with the next generated file.':'Generated code at opening compared with the current draft.'} Line numbers fold the embedded manifest.</p>
    ${v.truncated?notice('The first part of the diff is shown. Export the full source before review.','warn'):''}
    ${v.hunks.length?`<div class="hunkList">${v.hunks.map(h=>`<div class="hunkHead">@@ −${h.old} +${h.new} @@</div>${h.lines.map(l=>`<div class="diffLine ${l.kind==='+'?'add':'remove'}"><span>${l.line}</span><strong>${l.kind}</strong><code>${esc(l.text)||' '}</code></div>`).join('')}`).join('')}</div>`:blank('code','No code changes',v.metadataChanged?'Only the embedded catalog changed.':'No visible source lines changed.')}
 </section>`;
}
const operationNames={update_entitlement:'Edited entitlement',update_alternate_offer:'Edited alternate offer',update_bundle:'Edited bundle',update_storefront:'Edited storefront',apply_catalog_patch:'Applied catalog patch',apply:'Edited listing',applyBatch:'Applied batch',applyPreset:'Imported catalog',sync:'Synced managed Verse',create:'Created record',remove:'Removed listing',store:'Edited storefront',restore:'Restored backup',restoreFile:'Restored file',modules:'Changed generator names',undo:'Undid draft edit',redo:'Restored draft edit',binding:'Changed button binding',import:'Adopted texture',save_catalog:'Saved catalog'};
function activityHistory(){
 if(!review.timeline.length)return blank('history','No edits yet','The most recent 100 changes in this window appear here. Project backups are kept separately.',btn('navigate','Project backups','history','secondary','history'));
 return `<div class="journal"><p>Last 100 edits in this window. Sync and restore start a fresh undo history.</p>
 ${[...review.timeline].reverse().map(entry=>`<article class="journalItem"><span class="journalMark ${entry.actor==='agent'?'automated':''}">${icon(entry.actor==='agent'?'agent':'person',18)}</span>
  <div class="grow"><div class="line wrap"><b>${esc(operationNames[entry.operation]||entry.operation.replaceAll('_',' '))}</b>${badge(entry.actor==='agent'?'MCP agent':'You',entry.actor==='agent'?'gold':'blue')}</div>
  ${entry.affected.map(c=>`<div class="operation"><b>${esc(c.name)}</b> <span>${esc(c.fields.map(fieldLabel).join(', '))}</span></div>`).join('')}
  ${entry.count>entry.affected.length?`<small>And ${entry.count-entry.affected.length} more</small>`:''}</div>
  <div class="journalTime">Edit ${entry.revision}<small>${new Date(entry.at).toLocaleTimeString()}</small></div>
 </article>`).join('')}</div>`;
}
// Compare the saved expectation to both sides of the proposed edit. A
// projected result cannot be recovered by opening the currently applied draft.
const impactGroups={introduced:'New difference',revised:'Changed again',resolved:'Restored',existing:'Already different'};
const impactDescription={
    introduced:'This check passes in your draft. It would stop matching after the edit.',
    revised:'This check already differs from its saved result. The proposed edit changes it further.',
    resolved:'This check would match its saved result again.',
    existing:'This check already differs. This edit leaves its result unchanged.'
};
function projectionRow(item,change){
 const kind=change.kind,price=change.values.find(v=>v.field==='price');
 const amount=price&&Number.isFinite(price.current)&&Number.isFinite(price.proposed)&&price.current!==price.proposed?
    `<b class="impactAmount">${price.current.toLocaleString()} → ${price.proposed.toLocaleString()} <span>V-Bucks</span></b>`:'';
 const fields=change.fields.map(k=>factLabels[k]||k);
 const title=change.to==='unavailable'?'Cannot run':fields.join(' · ')||caseLabels[change.to];
 const cells=change.values.map(v=>{
   const show=(value,status)=>status==='unavailable'?'Cannot run':typeof value==='number'?value.toLocaleString():caseFact(v.field,value);
   return `<tr><th scope="row">${esc(factLabels[v.field])}</th><td>${esc(show(v.expected))}</td><td>${esc(show(v.current,change.from))}</td><td>${esc(show(v.proposed,change.to))}</td></tr>`;
 }).join('');
 return `<details class="impactRow" data-kind="${kind}">
    <summary><span class="impactIdentity"><span class="impactState">${icon(kind==='resolved'?'done':kind==='introduced'?'warning':'split',14)}${impactGroups[kind]}</span><strong>${esc(item.label)}</strong></span>
       <span class="impactResult">${amount}<span>${esc(title)}</span></span>${icon('right',15)}</summary>
    <div class="impactDetail">
       <p>${impactDescription[kind]}</p>
       ${item.reason?`<p>${esc(item.reason)}</p>`:''}
       <table><caption class="srOnly">Comparison for ${esc(item.label)}</caption>
        <thead><tr><th scope="col">Result</th><th scope="col">Saved</th><th scope="col">Draft</th><th scope="col">Proposed</th></tr></thead>
        <tbody><tr><th scope="row">Status</th><td>Matched</td><td>${caseLabels[change.from]}</td><td>${caseLabels[change.to]}</td></tr>${cells}</tbody>
       </table>
    </div>
 </details>`;
}
function projectedResults(result){
 const transitions=result.projection.transitions;
 if(!transitions.length)return '';
 const byIndex=new Map(result.examples.map(row=>[row.index,row]));
 const byGroup=Object.keys(impactGroups).map(k=>[k,transitions.filter(row=>row.kind===k)]).filter(([,rows])=>rows.length);
 const chip=(key,name,n,active)=>`<button type="button" data-do="filterImpact" data-k="${key}" aria-pressed="${active}">${name} <b>${n}</b></button>`;
 const menu=byGroup.length>1?`<div class="impactFilters" role="group" aria-label="Filter proposed results">
     ${chip('all','All',transitions.length,true)}
     ${byGroup.map(([k,rows])=>chip(k,({introduced:'New',revised:'Changed again',resolved:'Restored',existing:'Existing'})[k],rows.length,false)).join('')}
     <span role="status" class="srOnly"></span></div>`:'';
 return `<div class="impactList">${menu}
   <div class="impactRows">${byGroup.flatMap(([,rows])=>rows.map(row=>projectionRow(byIndex.get(row.index),row))).join('')}</div>
 </div>`;
}
function filterImpact(el,key){
 const region=el.closest('.impactList');
 if(!region)return;
 const entries=Array.from(region.querySelectorAll('.impactRow'));
 for(const button of region.querySelectorAll('button'))button.setAttribute('aria-pressed',String(button===el));
 for(const row of entries)row.hidden=key!=='all'&&key!==row.dataset.kind;
 const visible=entries.filter(row=>!row.hidden).length;
 region.querySelector('[role="status"]').textContent=`Showing ${visible} of ${entries.length} results`;
 region.querySelector('.impactRows').scrollTop=0;
}

function testImpact(result,projected=false){
 if(!result||isReview())return '';
 const open=projected?'':btn('showImpacted','View checks','tube','small secondary');
 if(result.incomplete)return `<div class="line wrap savedImpact caution">${icon('warning',19)}
   <div class="grow"><b>Saved checks could not run</b><p>Open Test bench to inspect the saved file. This comparison is incomplete.</p></div>${open}</div>`;
 const n=result.total,p=result.projection,issues=result.changed+result.unavailable;
 const headline=issues?(issues===1?'One saved check needs review':`${issues} saved checks need review`):
   n===1?'The saved check matches':`All ${n} saved checks match`;
 const detail=[issues?result.matched+' of '+n+' matched':'',result.changed&&result.changed!==p?.newlyAffected?result.changed+' changed':'',result.unavailable?result.unavailable+' cannot run':'',
    p?.newlyAffected?p.newlyAffected+' newly affected':'',p?.resolved?p.resolved+' restored':''].filter(Boolean).join(' · ');
 const samples=projected?'':result.examples.map(s=>`<li><button type="button" data-do="showImpacted" data-k="${s.index}">${esc(s.label)} ${icon('right',13)}</button>
    <span>${s.status==='unavailable'?'Cannot run':esc(s.fields.map(k=>factLabels[k]||k).join(', '))}${s.price?`<small>Saved ${s.price[0].toLocaleString()} → ${s.price[1].toLocaleString()} V-Bucks</small>`:''}</span></li>`).join('');
 return `<section aria-label="Saved checks" class="savedImpact ${issues?'caution':''}">
  <div class="line wrap">${icon(issues?'tube':'done',20)}
   <div class="grow"><small>${projected?'With the proposed edits':'Applied draft'}</small><h3>${headline}</h3>
     ${detail?`<p>${detail}</p>`:''}</div>${open}
  </div>
  ${projected?projectedResults(result):''}
  ${samples?`<details><summary>Compare with saved results</summary>
    <ul>${samples}</ul>${issues>result.examples.length?`<small>Open Test bench for the remaining ${issues-result.examples.length}.</small>`:''}</details>`:''}
 </section>`;
}
function changesPage(){
 const buttons=isReview()?'':(state.mode==='project'&&state.unsynced?btn('localSave','Save draft','download','secondary'):'')+btn('openImport','Import','download','secondary')+btn('batchPrices','Edit prices','offers','primary','',rows.length?'':'disabled');
 const tabs=[['catalog','Fields','split'],['verse','Verse diff','code'],['timeline','Activity','history']];
 const caption=state.managed?'Review the shared draft before saving it to your project.':'Compare the applied draft with the catalog you opened.';
 return pageLayout('Changes',caption,
 `<div class="changeTools"><div class="line wrap">
 ${!isReview()?tool('undo','Undo · Ctrl+Z','undo','',state.canUndo?'':'disabled')+tool('redo','Redo · Ctrl+Y','redo','',state.canRedo?'':'disabled')+'<span class="hair"></span>':''}
 ${state.managed?selectField('Compare with','reviewSource',[['saved','Last saved'],['opening','When opened']],reviewFromOpen?'opening':'saved'):'<small>Since opening</small>'}</div>
 ${review?deltaStats(review):''}
 <div class="line">${tool('copyReview','Copy change report','copy','',review?'':'disabled')}${tool('reloadReview','Refresh changes','refresh')}</div></div>
 ${review&&reviewTab==='catalog'?testImpact(reviewImpact):''}
 <div class="auditTabs">${tabs.map(([k,label,glyph])=>`<button data-do="reviewTab" data-k="${k}" aria-pressed="${reviewTab===k}">${icon(glyph,17)}${label}</button>`).join('')}</div>
 ${!review?notice('Reading the draft…'):reviewTab==='catalog'?changeCards(review):reviewTab==='verse'?codeChanges():activityHistory()}`,buttons,'changes');
}
function focusChangeReview(){
 $('#prompt').classList.add('reviewDialog');
 const heading=$('#question');
 heading.tabIndex=-1;
 heading.focus({preventScroll:true});
}
function presetReview(v){
 promptBox('Review catalog import',`<div class="formStack"><p class="selectable">${esc(fileName(v.file))} · ${v.before} → ${v.after} listings · ${v.storefronts} focused storefronts</p>
  ${deltaStats(v.diff)}${notice('This replaces the draft. Removed keys stay retired. Syncing is a separate step.',v.removed?'warn':'')}
  ${v.settings?.targetVerseFileName?`<p>Preset file <code>${esc(v.settings.targetVerseFileName)}</code>. ${state.mode==='project'?'Your project keeps '+esc(state.targetFile)+' and its local compile settings.':'Open this preset on its own to keep its file settings.'}</p>`:''}
  ${testImpact(v.checkImpact,true)}${changeCards(v.diff,true)}</div>`,v.diff.changes.length?'Apply to draft':'',()=>request('applyPreset',{reviewed:v.revision,proposal:v.proposal},()=>{page='changes';reviewTab='catalog';}));
 focusChangeReview();
}
function priceSelection(previous=null){
 const chosenPrices=new Set(previous?previous.plan.ids:[chosen]);
 const all=rows.map((r,i)=>`<label class="choosePrice" data-kind="${r.kind}" data-index="${i}"><input type="checkbox" value="${esc(r.id)}" ${chosenPrices.has(r.id)?'checked':''}>${art(r)}
    <span class="grow"><b class="cut">${esc(r.name)}</b><small class="cut">${esc(r.verseKey)}${r.dynamicOffer?.priceBehavior==='runtime'?' · Fallback':''}</small></span>
    <span class="batchPrices">${money(r)}<span class="proposedPrice"></span></span></label>`).join('');
 promptBox('Edit prices',`<div class="formStack priceEdit">
  <p>Adjust selected listings together. For runtime offers, this changes the catalog fallback.</p>
  <div class="pair">${selectField('Change','batchAction',[['adjust','Add or subtract'],['set','Set a price']],'adjust')}
  ${field('V-Bucks','batchAmount',50,{type:'number',extra:'min="-5000" max="5000" step="50" aria-describedby="priceGuidance" required'})}</div>
  <div class="priceGuidance" id="priceGuidance" role="status"></div>
  <label class="batchSearch search">${icon('search',17)}<input type="search" autocomplete="off" id="batchSearch" aria-label="Filter listings" placeholder="Filter by name or Verse key"></label>
  <div class="line wrap spread"><b id="selectedPriceCount"></b><div class="line">${btn('selectPrices','Select all','','small','all')}${btn('selectPrices','Clear','','small','none')}</div></div>
  <div class="priceChoices">${all}</div>
  <p class="batchEmpty" hidden>No listings match this filter. Try another name or Verse key.</p>
 </div>`,'Review changes',()=>{
   if(!$('#i_batchAmount').reportValidity())return;
   const ids=$$('.choosePrice input:checked').map(el=>el.value);
   if(ids.length<1||ids.length>256)return;
   const plan={ids,action:$('#i_batchAction').value,amount:$('#i_batchAmount').valueAsNumber};
   const query=$('#batchSearch').value;
   request('pricePlan',{plan},v=>previewBatch(v,{plan,query}));
 });
 $('#prompt').classList.add('reviewDialog');
 const filter=$('#batchSearch');
 if(previous){
   $('#i_batchAction').value=previous.plan.action;
   $('#i_batchAmount').value=previous.plan.amount;
   filter.value=previous.query;
   $('#i_batchAmount').focus();
 }
 filter.addEventListener('keydown',e=>{
    if(e.key==='Enter'){e.preventDefault();e.stopPropagation();}
    if(e.key==='Escape'&&filter.value){e.preventDefault();e.stopPropagation();filter.value='';priceCount(false);}
 });
 filter.addEventListener('input',()=>priceCount(false));
 $('#i_batchAmount').addEventListener('input',()=>priceCount(true));
 $('#i_batchAction').addEventListener('change',()=>priceCount(true));
 priceCount(false);
}
function priceCount(changed=true){
 const input=$('#i_batchAmount'),mode=$('#i_batchAction').value;
 const needle=$('#batchSearch').value.trim().toLowerCase(),amount=input.valueAsNumber;
 const complete=Number.isInteger(amount)&&input.validity.valid;
 const error=$('#promptError');
 if(changed&&error.dataset.errorField==='pricePlan'&&!conflict)error.replaceChildren();
 let n=0,visible=0,offscreen=0,low=Infinity,high=-Infinity,outside=0,edited=0;
 for(const card of $$('.choosePrice')){
    const row=rows[Number(card.dataset.index)],old=row.priceVBucks;
    const selected=card.querySelector('input').checked;
    card.hidden=!!needle&&![row.name,row.verseKey,row.id].some(t=>String(t||'').toLowerCase().includes(needle));
    if(!card.hidden)visible++;
    const next=mode==='set'?amount:old+amount;
    const invalid=complete&&selected&&(!Number.isInteger(next)||next<50||next>5000||next%50!==0);
    card.classList.toggle('outside',invalid);
    const change=card.querySelector('.proposedPrice');
    change.textContent=selected&&complete?(invalid?'Out of range':old===next?'Unchanged':'→ '+next.toLocaleString()):'';
    if(!selected)continue;
    n++;if(card.hidden)offscreen++;
    if(invalid)outside++;
    if(next!==old)edited++;
    low=Math.min(low,old);high=Math.max(high,old);
 }
 $('#selectedPriceCount').textContent=n+' selected'+(offscreen?' · '+offscreen+' hidden by filter':'');
 $('.batchEmpty').hidden=visible!==0;
 for(const button of $$('[data-do="selectPrices"]')){
   const label=button.dataset.k==='all'?(needle?'Select shown':'Select all'):(needle?'Clear shown':'Clear');
   button.querySelector('span').textContent=label;button.setAttribute('aria-label',label);
   button.disabled=!visible;
 }
 const guide=$('#priceGuidance');
 const show=n=>n>0?'+'+n.toLocaleString():n.toLocaleString().replace('-','−');
 const hint=mode==='adjust'&&n&&Number.isFinite(low)&&Number.isFinite(high)?
   `Allowed change for this selection  ·  ${show(50-low)} to ${show(5000-high)} V-Bucks`:'Use 50 to 5,000 V-Bucks in steps of 50.';
 guide.classList.toggle('attention',outside>0||n>256||!complete);
 guide.textContent=n>256?'Choose up to 256 listings per batch.':!complete?'Enter a multiple of 50 between −5,000 and 5,000.':
    outside?(outside===1?'One price is':outside+' prices are')+' out of range. '+hint:
    n&&!edited?'These prices already match.':hint;
 $('#prompt [data-do=confirm]').disabled=n<1||n>256;
}
function previewBatch(v,selection=null){
 promptBox('Review batch',`<div class="formStack">${deltaStats(v)}${notice('Nothing has been written. Apply these changes as one reversible draft edit.',!!v.removed?'warn':'')}
 ${testImpact(v.checkImpact,true)}${changeCards(v,true)}</div>`,'Apply to draft',()=>request('applyBatch',{reviewed:v.revision,proposal:v.proposal},()=>{page='changes';reviewTab='catalog';}));
 focusChangeReview();
 // Bind these inputs only to this specific preview. An imported JSON
 // proposal is never turned into a price plan.
 if(selection){
    const foot=$('#prompt .dialogFoot');
    foot.insertAdjacentHTML('afterbegin',btn('revisePrices','Back to prices','back','secondary'));
    foot.firstElementChild.addEventListener('click',event=>{
       event.stopPropagation();
       if(job)return;
       if(conflict||state.revision!==v.revision){showError('The shared draft changed. Reload it before editing prices.');return;}
       priceSelection(selection);
    });
 }
}
function reviewAction(action,key,el){
 switch(action){
   case 'filterImpact':filterImpact(el,key);break;
   case 'showImpacted':
       casePage=true;caseQuery='';matrixOpen=false;caseBook=null;caseIndex=key!==''?Number(key):reviewImpact?.examples?.[0]?.index||0;caseFilter='all';caseMessage='';
       navigate('bench');break;
   case 'reviewTab':reviewTab=key;labRefresh();loadChanges();break;
   case 'reloadReview':review=null;loadChanges();break;
   case 'copyReview':copyText(JSON.stringify(review,null,2));break;
   case 'batchPrices':guard(priceSelection);break;
   case 'selectPrices':for(const e of $$('.choosePrice:not([hidden]) input'))e.checked=key==='all';priceCount();break;
   case 'openImport':guard(()=>promptBox('Import changes',`<div class="choiceList">${dataLine('layers','Replace draft','Review a UTM JSON preset or a catalog exported by an agent.',btn('selectImport','Choose file','folder','secondary small','preset'))}${dataLine('split','Apply operations','Review a JSON array from a patch or batch proposal.',btn('selectImport','Choose file','folder','secondary small','patchPlan'))}</div>`));break;
   case 'selectImport':hidePrompt();if(key==='preset')pageAction('preset');else request('patchPlan',{},previewBatch);break;
   default:return false;
 }
 return true;
}
document.addEventListener('change',e=>{
 if(e.target.matches('.choosePrice input'))priceCount();
 if(e.target.id==='i_reviewSource'){reviewFromOpen=e.target.value==='opening';review=null;loadChanges();}
});


function priceComparison(changes,preview){
 const ceiling=Math.max(...changes.flatMap(change=>[change.changes[0].before,change.changes[0].after]));
 return `<div class="pricesCompared"><table><caption>Catalog prices in V-Bucks</caption>
 <thead><tr><th scope="col">Listing</th><th scope="col">Before</th><th scope="col">After</th><th scope="col">Change</th></tr></thead>
 <tbody>${changes.map(c=>{
    const {before,after}=c.changes[0],diff=after-before;
    const row=itemById(c.id);
    const label=`${row?art(row):''}<span class="grow"><b class="cut">${esc(c.name)}</b><small>${esc(row?.kind||namesHuman[c.group])}${row?.dynamicOffer?.priceBehavior==='runtime'?' · Fallback':''}</small></span>`;
    return `<tr><th scope="row">${preview||!row?`<div class="line">${label}</div>`:`<button data-do="fix" class="line" data-k="${esc(c.id)}" data-field="priceVBucks">${label}${icon('right',14)}</button>`}</th>
    <td>${before.toLocaleString()}</td><td><b>${after.toLocaleString()}</b></td>
    <td><span class="delta ${diff>0?'higher':'lower'}">${diff>0?'+':''}${diff.toLocaleString()}</span>
      <span class="deltaMeter" aria-hidden="true"><i style="width:${100*after/ceiling}%"></i><b style="left:${100*before/ceiling}%"></b></span></td></tr>`;
 }).join('')}</tbody></table></div>`;
}

