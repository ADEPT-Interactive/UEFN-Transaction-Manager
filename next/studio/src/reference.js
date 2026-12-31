// API help is populated solely from Rust's integration contract for this draft.
let apiSelected='',apiQuery='',foldMetadata=true;
function apiRecords(){
 const c=code?.contract;if(!c)return [];
 return ['entitlements','alternateOffers','bundles','storefronts'].flatMap(group=>c[group].map(item=>{
    const display=rows.find(r=>r.id===item.stableId)||focused().find(r=>r.id===item.stableId);
    const searchable=JSON.stringify(item).toLowerCase();
    return {item,display,name:display?.name||item.verseKey,searchable};
 }));
}
function managerSnippet(){
 const name=code?.contract?.generatedDeviceClass;
 if(!name)return '';
 return `@editable\nTransactions : ${name} = ${name}{}\n\n# In a player-driven callback\nTransactions.OpenAllOffersStore(Player)`;
}
function setupView(){
 const contract=code?.contract;
 if(!contract)return notice('Generate a complete device before viewing setup instructions.');
 const {editableFields:fields}=contract;
 const connections=[...fields.entitlementBindings,...fields.storefrontBindings].flatMap(({stableId,...roles})=>{
   const name=rows.find(r=>r.id===stableId)?.name||focused().find(r=>r.id===stableId)?.name||'All Offers';
   return Object.values(roles).filter(Boolean).map(text=>[text,name]);
 });
 return `<div class="apiBody" data-scroll="setup">
 ${dataLine('plug','Prepare the editor','Open the matching island in UEFN. Enable Python Editor Scripting in Project Settings under Beta Access for texture operations. Check the Workflow connection in Editor.',isReview()?'':btn('navigate','Editor','right','small','editor'),'lilac')}
 ${dataLine('code','Sync and compile','Sync the reviewed draft, then compile the saved project. Place one '+contract.generatedDeviceClass+' device in the level.','','lilac')}
 ${dataLine('link','Connect your gameplay','Use the manager reference in your Verse device and assign the placed instance to Transactions in its Details panel.',btn('copyText','Copy reference','copy','small','manager'),'lilac')}
 <pre class="textBox">${esc(managerSnippet())}</pre>
 <h3>Device wiring</h3><p>Assign Trigger or Button devices to these generated arrays in the manager’s Details panel.</p>
 ${connections.length?pairList(Object.fromEntries(connections)):'<p>No device arrays are enabled. Use the Verse tab on an offer or the storefront binding in Settings.</p>'}
 <h3>Imports used by this device</h3><pre class="textBox">${esc(contract.requiredImports.map(s=>'using { '+s+' }').join('\n'))}</pre>
 </div>`;
}
function referenceShell(){
 return `<div class="reference">
   <aside><label class="search">${icon('search')}<input type="search" id="apiSearch" aria-label="Search the API" value="${esc(apiQuery)}" placeholder="Find a function or item"></label>
   <div id="apiList" data-scroll="apiList"></div></aside>
   <div id="apiDetail" data-scroll="apiDetail"></div>
 </div>`;
}
function renderReference(){
 const c=code?.contract;const list=$('#apiList');if(!list)return;
 const query=apiQuery.trim().toLowerCase();
 const results=apiRecords().filter(r=>r.searchable.includes(query)||r.name.toLowerCase().includes(query));
 if(!results.some(r=>r.item.stableId===apiSelected))apiSelected=results[0]?.item.stableId||'';
 list.innerHTML=results.map(({item,display,name})=>`<button data-do="apiItem" data-k="${esc(item.stableId)}" aria-pressed="${apiSelected===item.stableId}">
   ${display?.kind?art(display):icon('store')}<span class="grow cut"><b class="cut">${esc(name)}</b><small class="cut">${esc(item.verseKey)}</small></span></button>`).join('');
 const match=results.find(r=>r.item.stableId===apiSelected),el=$('#apiDetail');
 if(!match){el.innerHTML=blank('search','No matching functions','Search by name, generated method or Verse key.');return;}
 const {item:r,name}=match;
 const primary=r.primaryPurchaseHelper;
 const helper=primary?.name||r.purchaseHelper||r.openHelper;
 const sample=c.examples.find(s=>s.startsWith('Transactions.'+helper+'('))||'Transactions.'+helper+'(Player)';
 const callback=c.callbackExamples.find(s=>Object.values(r.callbackEvents||{}).some(fn=>s.includes('.'+fn+'(')));
 const methods={};
 const labels={ownershipHelper:'Ownership',countHelper:'Count',grantHelper:'Grant',consumeHelper:'Consume',reconciliationHelper:'Reconcile',showHelper:'Show offers',dynamicOfferFactory:'Runtime factory'};
 for(const [field,title] of Object.entries(labels))if(r[field])methods[title]=r[field];
 const events=(data,title)=>{
    const entries=Object.entries(data||{}).filter(([k])=>k!=='signature');
    return entries.length?`<h3>${title}</h3>${pairList(Object.fromEntries(entries))}`:'';
 };
 const codeTile=(text,key)=>`<div class="copyCode"><pre class="textBox" id="${key}">${esc(text)}</pre>${tool('copyText','Copy example','copy',key)}</div>`;
 el.innerHTML=`<div class="line spread wrap"><h2>${esc(name)}</h2>${badge(r.objectType.replaceAll('_',' '),'purple')}</div>
 <p>Use the placed <code>${esc(c.generatedDeviceClass)}</code> manager. Call suspending functions in a suspending Verse context.</p>
 <h3>${esc(helper)}</h3>${codeTile(sample,'apiExample')}
 ${(primary?.signature||r.signature)?pairList({Signature:primary?.signature||r.signature}):''}
 ${r.runtimeOptionsType?notice('Runtime options required. Supply '+r.runtimeOptionsFields.join(', ')+' when opening this purchase.','warn')+pairList({Type:r.runtimeOptionsType}):''}
 ${Object.keys(methods).length?'<h3>Methods</h3>'+pairList(methods):''}
 ${events(r.editableFields,'Device wiring')}
 ${events(r.awaitEvents,'Await events')}
 ${events(r.callbackEvents,'Subscriptions')}
 ${callback?`<p>Subscribe in OnBegin and keep the result to cancel in OnEnd. An initial reconciliation is separate from future events.</p>${codeTile(callback,'apiCallback')}`:''}
 <details><summary>Generated identity</summary>${pairList({'Verse key':r.verseKey,'Stable ID':r.stableId,'API stem':r.publicIdentity?.apiStem})}
 <pre class="textBox">${esc(JSON.stringify(r.publicIdentity,null,2))}</pre></details>`;
 el.scrollTop=0;
}
function sourceLines(source,query){
 const lines=source.split('\n');
 let start=-1,end=-1;
 const projected=lines.map((text,index)=>({text,n:index+1}));
 if(codeView!=='source'||!foldMetadata||query)return projected;
 start=lines.findIndex(s=>s.trim()==='# UEFN_ENTITLEMENT_MANAGER_DATA_BEGIN');
 end=lines.findIndex(s=>s.trim()==='# UEFN_ENTITLEMENT_MANAGER_DATA_END');
 if(start>=0&&end>start){
    projected.splice(start,end-start+1,{n:start+1,text:'#  '+(end-start+1)+' catalog metadata lines folded · export and copy include every line',folded:true});
 }
 return projected;
}
document.addEventListener('input',e=>{
 if(e.target.id==='apiSearch'){apiQuery=e.target.value;renderReference();}
});
