// The core resolves membership, eligibility, prices, inventory and all events.
// A synthetic actor lives for this workspace only. Rendering never calls a payment API.
const outcomes=[
 ['success','Successful purchase'],['cancel','Cancel prompt'],['duplicate','Concurrent prompt'],
 ['restore','Restore ownership'],['error','Request error'],['missing_delta','Missing inventory change'],
 ['delta_first','Inventory changes first'],['removed','External removal'],['consume_failed','Consumption fails']
];
const reasonLabels={
 country_blocked:'Unavailable in this region',platform_blocked:'Unavailable on this platform',
 country_required:'Choose a country',platform_required:'Choose a platform',age_required:'Set the test age',age_below_minimum:'Below the minimum age',
 already_owned:'Already owned',at_capacity:'Inventory full',insufficient_capacity:'Not enough inventory space',
 exceeds_item_maximum:'Quantity exceeds the item limit',empty_offer:'No items to grant',missing_reference:'Missing catalog reference',
 nested_runtime_bundle:'Nested bundle needs runtime inputs',invalid_price:'Invalid price',direct_only:'Direct purchase helper only',
 runtime_quantity_required:'Set runtime quantities',runtime_price_required:'Set a runtime price'
};
const traceLabels={
 AcquirePrompt:'Acquire the marketplace prompt',ConcurrentPromptSuppressed:'Second prompt suppressed',
 ReleasePrompt:'Release the prompt',BuyOfferTrue:'BuyOffer returned true',BuyOfferFalse:'BuyOffer returned false',
 AwaitAuthoritativeChange:'Wait for an inventory change',Reconciled:'Read current ownership',GetPurchasedEntitlements:'Read purchased entitlements',
 OwnershipConfirmed:'Ownership confirmed',Granted:'Grant signaled',Success:'Success binding triggered',Increase:'Inventory increased',
 Decrease:'Inventory decreased',Removed:'Removal signaled',RequestConsume:'Request consumption',ConsumeTrue:'Consume returned true',
 ConsumeFalse:'Consume returned false',Consumed:'Consumption confirmed',Unavailable:'Local checks blocked this request'
};
const stateLabels={blocked:'Unavailable',reconciled:'Reconciled',removed:'Removal tested',awaiting_delta:'Awaiting inventory',completed:'Completed',not_completed:'Not completed',consume_failed:'Consume failed'};
const testName=mode=>mode==='capacity'?'Inventory at capacity':outcomes.find(o=>o[0]===mode)?.[1]||mode;
// 'success' is the requested input, even when no prompt was allowed.
// Use the observed result for a replay or expectation. Leave the picker unchanged.
const testResultName=(mode,result)=>mode==='success'&&
 (result.state!=='completed'||result.checkMatched===false||result.exercised===false||result.passed===false)
 ?'Buy attempt':testName(mode);
const itemById=id=>rows.find(r=>r.id===id);
const reasonName=r=>reasonLabels[r]||r.replaceAll('_',' ');
const newActor=()=>({age:18,country:'CA',platform:'Windows',inventory:{},prices:{},quantities:{}});
const namesFor=items=>items.map(x=>[x.id,x.name]);
const labPage=()=>['shop','bench','audit'].includes(page);
let benchRoute='direct';
let actor=newActor(),shop=null,report=null,testRun=null,trace=null,traceInput=null,labSelected='',labStore='',delivery='store',hideBlocked=false,labMode='success',labPane='all',matrixPane='all',auditTab='issues',graphKey='',storeDetail=false,scopeOne=false;
function resetLab(switched){
 resetSaved(switched);
 shop=null;report=null;trace=null;traceInput=null;resetMatrix(switched);
 if(switched){
    benchRoute='direct';actor=newActor();labSelected='';labStore='';delivery='store';labMode='success';graphKey='';auditTab='issues';labPane='all';matrixPane='all';hideBlocked=false;storeDetail=false;scopeOne=false;
 }else{
    // Preserve unaffected test inputs after catalog edits. Drop retired keys and re-check bounds.
    if(benchRoute.startsWith('s:')&&!focused().some(r=>r.id===benchRoute.slice(2)))benchRoute='direct';
    if(labStore&&!focused().some(r=>r.id===labStore))labStore='';
    if(!itemById(labSelected))labSelected='';
    const ent=state.catalog.entitlements||[];
    const pairs=(entries,filter)=>Object.fromEntries(Object.entries(entries).filter(filter));
    actor.inventory=pairs(actor.inventory,([key,n])=>ent.some(r=>r.id===key&&n<=r.maxCount));
    actor.prices=pairs(actor.prices,([key])=>itemById(key)?.dynamicOffer?.priceBehavior==='runtime');
    actor.quantities=pairs(actor.quantities,([key])=>itemById(key)?.items);
    for(const [k,entries] of Object.entries(actor.quantities)){
       actor.quantities[k]=pairs(entries,([id,n])=>itemById(k).items.some(x=>x.entitlementId===id&&x.quantityBehavior==='runtime')&&n<=itemById(id)?.maxCount);
    }
 }
}
function scenario(){return {...actor,delivery,storefront:labStore};}
function labCall(action,input,after){
 request('lab',{action,scenario:input},after);
}
function refreshLab(){
 if(!labPage()||job)return;
 if(page==='bench'&&casePage&&!caseBook&&!isReview()){fetchChecks();return;}
 if(page==='shop'&&!shop)labCall('preview',scenario(),v=>{shop=v;});
 if(page==='audit'&&!report)labCall('audit',{},v=>{report=v;});
 if(page==='bench'&&!labSelected&&rows.length){labSelected=chosen||rows[0].id;render();}
}
function labRefresh(focusId){
 const saved=remember();render();restore(saved);if(focusId)document.getElementById(focusId)?.focus({preventScroll:true});
}
function applyScenario(next){
 const previous=actor;
 const done=v=>{actor=next;trace=null;traceInput=null;resetMatrix();shop=v;};
 if(page==='shop')labCall('preview',{...next,delivery,storefront:labStore},done);
 else if(page==='bench'){actor=next;hidePrompt();done(null);labRefresh();}
 else actor=previous;
}
function routeKey(s){
 return s.delivery==='direct'?'direct':s.storefront?'s:'+s.storefront:'all';
}
function benchScenario(){
 return {...actor,delivery:benchRoute==='direct'?'direct':'store',storefront:benchRoute.startsWith('s:')?benchRoute.slice(2):''};
}
function replayScenario(s){
 const input=clone(s);
 // Optional player attributes must remain absent. An unknown age or country
 // can produce a different eligibility result from a default test player.
 actor={inventory:{},prices:{},quantities:{}};
 for(const k of Object.keys(newActor()))if(input[k]!=null)actor[k]=input[k];
 labMode=input.outcome||'success';labSelected=input.offerId;benchRoute=routeKey(input);
 casePage=false;matrixOpen=false;shop=null;runSimulation(input);
}
function channelPicker(bench=false){
 return selectField('Source',bench?'benchRoute':'labRoute',[['all','All Offers'],...focused().map(s=>['s:'+s.id,s.name]),['direct','Direct Verse helpers']],bench?benchRoute:routeKey(scenario()));
}
function labRibbon(label='Simulation only'){
 return `<span class="localOnly">${icon('tube',15)}${esc(label)}</span>`;
}
function actorButton(){
 const total=Object.values(actor.inventory||{}).reduce((a,b)=>a+b,0);
 return `<button data-do="labActor" class="player" title="Edit synthetic player and inventory">${icon('person',18)}<span>${esc(actor.platform||'No platform')} · ${esc(actor.country||'No country')} · ${actor.age==null?'No age':'Age '+actor.age}</span><i></i>${icon('bag',16)}<b>${total}</b>${icon('down',14)}</button>`;
}
function actorDialog(){
 const ent=state.catalog.entitlements||[];
 const age=field('Test age','mockAge',actor.age,{type:'number',placeholder:'Not set',extra:'min="0" max="130"'});
 const region=selectField('Country','mockCountry',[['','Not set'],...regions().map(({code,name})=>[code,code+' · '+name])],actor.country||'');
 const platform=selectField('Platform','mockPlatform',[['','Not set'],...state.platforms.map(p=>[p,p])],actor.platform||'');
 const contents=ent.map((r,i)=>`<div class="line loadout">${art(r)}<div class="grow"><b class="cut">${esc(r.name)}</b><small>${r.itemType==='durable'?'Durable':'Maximum '+Number(r.maxCount).toLocaleString()}</small></div>
 ${r.itemType==='durable'?toggle('Owned','held'+i,!!actor.inventory[r.id]):field('Held','held'+i,actor.inventory[r.id]||0,{type:'number',extra:'min="0" max="'+Number(r.maxCount)+'" required'})}</div>`).join('');
 promptBox('Test player',`<div class="formStack"><p>Use fictional values. Leave a field blank to check how a missing detail affects eligibility. Saving a check includes these inputs.</p>${region}<div class="pair">${platform}${age}</div><div class="line spread"><h3>Starting inventory</h3>${btn('clearActor','Reset player','undo','small')}</div><div id="loadout">${contents||'<p>No entitlements yet.</p>'}</div></div>`,'Use player',()=>{
    const invalid=$('#prompt :invalid');
    if(invalid){invalid.reportValidity();return;}
    const pairs=ent.map((r,i)=>{
       const el=$('#i_held'+i);return [r.id,el.type==='checkbox'?Number(el.checked):el.valueAsNumber];
    }).filter(p=>p[1]>0);
    const next={...actor,inventory:Object.fromEntries(pairs)};
    for(const [key,id] of [['country','mockCountry'],['platform','mockPlatform'],['age','mockAge']]){
       const el=$('#i_'+id);
       if(el.value==='')delete next[key];else next[key]=key==='age'?el.valueAsNumber:el.value;
    }
    applyScenario(next);
 });
}
function runtimeInputs(r){
 if(!r)return '';
 const price=r.dynamicOffer?.priceBehavior==='runtime';
 const qty=(r.items||[]).filter(i=>i.quantityBehavior==='runtime');
 const fill=(r.items||[]).filter(i=>r.dynamicRemaining||i.quantityBehavior==='fill-to-max');
 if(!price&&!qty.length&&!fill.length)return '';
 if((page==='bench'?benchRoute:delivery)!=='direct')return notice('Store listings use catalog values. Choose Direct Verse helpers to test runtime inputs.');
 const fields=qty.map((i,k)=>field(itemById(i.entitlementId)?.name+' units','runtimeQty'+k,actor.quantities[r.id]?.[i.entitlementId]??1,{type:'number',extra:'min="0" max="'+Number(itemById(i.entitlementId)?.maxCount)+'" required'})).join('');
 return `<div id="runtime" class="formStack">
 <div class="line">${icon('bolt',16)}<b>Runtime inputs</b></div>
 ${price?field('Price in V-Bucks','runtimePrice',actor.prices[r.id]??r.priceVBucks,{type:'number',extra:'min="50" step="50" max="5000" required'}):''}
 ${fields}${fill.map(i=>`<small>${esc(itemById(i.entitlementId)?.name)} fills to the ownership limit.</small>`).join('')}
 ${price||qty.length?`<div class="line wrap">${btn('labRuntime','Set inputs','check','secondary small')}${btn('resetRuntime','Reset','undo','small quiet')}</div>`:''}</div>`;
}
function readRuntime(){
 const r=itemById(labSelected);
 const invalid=$('#runtime :invalid');
 if(invalid){invalid.reportValidity();return;}
 const price=$('#i_runtimePrice');
 const quantities=(r.items||[]).filter(i=>i.quantityBehavior==='runtime').map((x,i)=>[x.entitlementId,$('#i_runtimeQty'+i).valueAsNumber]);
 const next=clone(actor);
 if(price)next.prices={...next.prices,[r.id]:price.valueAsNumber};
 if(quantities.length)next.quantities={...next.quantities,[r.id]:Object.fromEntries(quantities)};
 applyScenario(next);
}
function shelfArt(row){
 if(!row.items)return art(row);
 const included=row.items.map(i=>fromRef(i)).filter(Boolean).slice(0,3);
 if(thumbnail(row)||!included.length)return art(row);
 return `<span class="packageArt">${included.map(x=>art(x)).join('')}</span>`;
}
function mockPrice(offer){
 return offer.price==null?`<span class="money">${icon('bolt',15)} Runtime</span>`:money({priceVBucks:offer.price});
}
function shelfTile(offer){
 const row=itemById(offer.id),current=offer.id===labSelected;
 const saving=offer.comparison?.difference;
 return `<button class="shelfTile ${offer.available?'':'unavailable'}" data-do="labSelect" data-k="${esc(row.id)}" aria-pressed="${current}">
  <span class="shelfArt">${shelfArt(row)}${saving>0?`<span class="saving">Save ${saving.toLocaleString()}</span>`:''}</span>
  <span class="shelfName"><b class="cut">${esc(row.name)}</b><small class="cut">${esc(row.shortDescription)}</small></span>
  <span class="shelfPrice">${offer.available?mockPrice(offer):`<span title="${esc(offer.reasons.map(reasonName).join(', '))}">${icon('lock',14)}<span class="cut">${esc(reasonName(offer.reasons[0]))}</span></span>`}${icon('right',16)}</span>
 </button>`;
}
function mockDetails(offer){
 if(!offer)return '';
 const r=itemById(offer.id);
 const canRun=offer.available||['restore','removed'].includes(labMode);
 const disclosure=offer.items.filter(i=>i.paidRandom).map(i=>notice(i.name+' · Paid random item. Odds: '+(i.odds||'Missing disclosure.'),'warn')).join('');
 return `<div class="previewDetail" data-scroll="playerView">
 <div class="line spread previewDetailHeader"><span class="upper">Listing details</span><div class="line">
 ${tool('fix','Edit this listing','pen',r.id)}${tool('labBack','Back to listings','exit')}</div></div>
 <div class="previewTitle">${art(r,true)}<div class="grow"><h2>${esc(r.name)}</h2>${mockPrice(offer)}</div></div>
 <div class="description"><p>${esc(r.description)}</p>${r.durationDescription?`<small>${esc(r.durationDescription)}</small>`:''}</div>
 ${disclosure}
 <div class="contents"><div class="line spread"><h3>Includes</h3><small>Owned / max</small></div>
 ${offer.items.map(i=>`<div class="line gift">${art(itemById(i.id))}<span class="grow"><b class="cut">${esc(i.name)}</b><small>${i.quantity} × ${i.autoConsume?'Auto-consume':esc(i.type)}</small></span><strong>${i.owned} <small>/ ${i.limit}</small></strong></div>`).join('')||'<small>Set the quantities below to review contents.</small>'}
 </div>
 ${offer.comparison?`<div class="compareText">${esc(valueText(offer.comparison))}</div>`:''}
 ${runtimeInputs(r)}
 ${offer.reasons.length?notice(offer.reasons.map(reasonName).join(' · '),'warn'):''}
 ${selectField('Simulated outcome','labMode',outcomes.filter(([id])=>id!=='consume_failed'||offer.items.some(i=>i.autoConsume)),labMode)}
 <div class="actionsRow">${btn('labRun','Run simulation','play','primary','',canRun?'':'disabled')}${tool('labToBench','Open in test bench','tube')}</div>
 ${trace?.id===r.id?resultCard(trace):''}
 <p class="footnote">A local approximation of the listing. UTM cannot check live eligibility, balances or regional policies. No purchase is made.</p>
 </div>`;
}
function shopPage(){
 if(!shop)return pageLayout('Store preview','Reading your applied catalog…',btn('labRetry','Refresh','refresh'));
 const items=shop.listings.filter(i=>!hideBlocked||i.available);
 if(!items.some(r=>r.id===labSelected))labSelected=items[0]?.id||'';
 const selected=items.find(r=>r.id===labSelected);
 const store=delivery==='direct'?'Direct Verse helpers':focused().find(s=>s.id===labStore)?.name||'All Offers';
 const available=shop.listings.filter(o=>o.available).length;
 return `<div class="shop ${storeDetail&&selected?'withDetails':''} ${selected?'':'emptyShop'}">
 <section class="shopWorkspace" aria-label="Store preview">
 <div class="labToolbar"><div class="line"><h1>Store preview</h1>${labRibbon()}</div>${actorButton()}</div>
 <div class="storeCanvas" data-scroll="storeCanvas">
  <div class="shelfScene"><div class="vista">${scene()}</div>
    <div class="bannerName"><span>${icon('store',17)}${esc(state.label)}</span><h2>${esc(store)}</h2></div>
  </div>
  <div class="shelfOptions">${channelPicker()}<div class="line"><span class="stockSummary">${available} of ${shop.listings.length} available</span>${toggle('Available only','eligibleOnly',hideBlocked)}</div></div>
  ${shop.directOnly.length?notice(shop.directOnly.length+' dynamic bundles require a direct helper.'):''}
  ${items.length?`<div class="shelf">${items.map(shelfTile).join('')}</div>`:blank('store',hideBlocked?'No matching offers':'No listings here',hideBlocked?'Show unavailable offers or change the test player.':'Choose a different source or add items to this storefront.',btn(hideBlocked?'labActor':'navigate',hideBlocked?'Edit player':'Edit storefronts',hideBlocked?'person':'store','secondary','stores'))}
  <p class="footnote">${icon('image',16)} Category artwork stands in for textures without a local preview. In-game presentation may differ.</p>
 </div></section>
 ${selected?mockDetails(selected):''}</div>`;
}

function resultCard(t,fromMatrix=false){
 const good=['completed','reconciled','removed'].includes(t.state);
 const changed=JSON.stringify(t.before)!==JSON.stringify(t.after);
 return `<div class="traceSummary ${good?'pass':'hold'}" role="status">
 <div class="line">${icon(good?'done':'info',17)}<b>${esc(stateLabels[t.state])}</b></div>
 ${t.reasons.length?`<p>${esc(t.reasons.map(reasonName).join(' · '))}</p>`:''}
 <div>${t.granted} granted · ${t.removed} removed · ${t.consumed} consumed</div>
 <div class="line wrap">${page==='shop'?btn('labTrace','View events','activity','small secondary'):''}${changed&&!fromMatrix?btn('labCarry','Use final inventory','bag','small secondary'):''}</div>
 </div>`;
}
function tracePanel(t,input=traceInput,mode=null){
 if(!t)return `<div class="traceEmpty">${blank('activity','No scenario running','Choose a listing and an outcome, then run a local simulation. Select any matrix result to replay its events.')}</div>`;
 const e=t.offer;
 const helper=(t.buyOfferResult===true?'true':t.buyOfferResult===false?'false':'Skipped');
 const buy=input.delivery==='direct'?'Direct helper':'Store listing';
 return `<div class="tracePanel">
 <div class="line spread wrap"><h2>Event trace</h2><div class="line wrap">${tool('labCopyInput','Copy scenario','copy')}${isReview()?'':btn('caseKeep','Save check','save','small secondary')}</div></div>
 <div class="traceHeader">${art(itemById(t.id),true)}<span class="grow"><b>${esc(itemById(t.id).name)}</b><small>${esc(buy)} · ${esc(testResultName(mode||t.outcome,t))}</small></span>${mockPrice(e)}</div>
 ${resultCard(t,mode!=null)}
 <div class="exchange"><span>BuyOffer result <code>${helper}</code></span><span>Simulated cost <b>${t.simulatedVBucks.toLocaleString()}</b></span></div>
 ${t.state==='not_completed'?notice('Cancellation and failure are injected test conditions. BuyOffer returns false in either case.'):''}
 ${t.state==='awaiting_delta'?notice('A successful response alone does not grant an entitlement. Wait for the authoritative change event.','warn'):''}
 ${t.outcome==='duplicate'?notice('This exercises the generated device’s guard against a concurrent purchase prompt.'):''}
 <ol class="traceList">${t.events.map((x,i)=>`<li class="step ${esc(x.stage)}"><span class="stepNo">${String(i+1).padStart(2,'0')}</span><span class="marker"></span><div class="grow"><b>${esc(traceLabels[x.event]||x.event)}</b><small>${esc(itemById(x.id)?.name)}${x.quantity?' · '+x.quantity+' unit'+(x.quantity===1?'':'s'):''}</small></div>${badge(x.stage)}</li>`).join('')}</ol>
 ${e.items.length?`<div class="line spread"><h3>Inventory</h3><small>Before → After</small></div><div>${e.items.map(i=>`<div class="line gift">${art(itemById(i.id))}<span class="grow cut">${esc(i.name)}</span><b>${Number(t.before[i.id]||0)}</b>${icon('arrow',15)}<b>${Number(t.after[i.id]||0)}</b></div>`).join('')}</div>`:''}
 <p class="footnote">This sequence models the generated device. It is not an editor log or a purchase receipt.</p>
 </div>`;
}
function benchPage(){
 if(casePage&&!isReview())return `<div class="pageBody bench" data-scroll="casePage"><div class="content">
    <div class="labToolbar"><div class="line wrap"><h1>Test bench</h1>${labRibbon()}</div></div>
    ${benchTabs()}${savedChecksPage()}</div></div>`;
 if(!rows.length)return pageLayout('Test bench','Local simulations',benchTabs()+blank('tube','Create a listing first','Use an offer from your own catalog to test a purchase.',btn('navigate','Go to offers','offers','primary','offers')));
 if(!itemById(labSelected))labSelected=rows[0]?.id;
 if(matrixActive())return matrixPageBody();
 const selected=itemById(labSelected);
 return `<div class="pageBody bench" data-scroll="bench"><div class="content">
  <div class="labToolbar"><div class="line wrap"><h1>Test bench</h1>${labRibbon()}</div>${actorButton()}</div>
  ${benchTabs()}
  <p class="benchIntro">Try the generated purchase flow locally. No accounts, payments or editor calls.</p>
  <div class="benchColumns">
   <div class="benchControls">
   ${block('Single scenario',`${channelPicker(true)}${selectField('Listing','labItem',namesFor(rows),labSelected)}
   ${runtimeInputs(selected)}
   ${selectField('Simulated outcome','labMode',outcomes,labMode)}
   <div class="line wrap">${btn('labRun','Run scenario','play','primary')}${btn('labShowStore','Preview listing','eye','quiet')}</div>`,benchRoute==='direct'?'Call a generated Verse helper.':'Check membership and catalog pricing for this storefront.')}
   ${block('Test matrix',`${toggle('Selected listing only','scopeOne',scopeOne)}
   ${matrixLaunch()}`)}
   </div><section class="traceSide" id="traceSide" aria-label="Simulated event trace" tabindex="-1">${tracePanel(trace)}</section>
  </div></div></div>`;
}
function runSimulation(a){
 labCall('simulate',a,v=>{
    trace=v;traceInput=clone(a);
    if(page==='shop')requestAnimationFrame(()=>$('.traceSummary')?.scrollIntoView({block:'nearest'}));
    if(page==='bench')requestAnimationFrame(()=>{const el=$('#traceSide');if(el){el.scrollIntoView({block:'nearest'});el.focus({preventScroll:true});}});
 });
}


function valueText(item){
 const d=item.difference;
 if(d==null)return 'Runtime values required';
 return d===0?'Matches individual prices':Math.abs(d).toLocaleString()+' V-Bucks '+(d>0?'below':'above')+' list value';
}
function auditIssues(){
 const missing=(report.assets?.references||[]).filter(x=>!x.present);
 const items=report.issues.concat(missing.flatMap(x=>rows.filter(r=>r.iconTexture===x.expression).map(r=>({id:r.id,severity:'warning',code:'missing_icon',field:'iconTexture',message:'Missing local package for '+x.expression+'. Adopt an existing texture or correct the reference.'}))));
 const wanted=items.filter(x=>labPane==='all'||x.severity===labPane);
 const choices=[['all','All'],['error','Errors'],['warning','Warnings'],['info','Review']];
 return `<div class="issueFilters line filters">${choices.map(([id,name])=>`<button data-do="labFilter" data-k="${id}" aria-pressed="${labPane===id}">${name} ${count(id==='all'?items.length:items.filter(x=>x.severity===id).length)}</button>`).join('')}</div>
 <div class="auditList">${wanted.map(x=>{
    const row=itemById(x.id);
    const source=row?.name||focused().find(s=>s.id===x.id)?.name||(!x.id&&x.field==='entries'?'All Offers':'Catalog');
    const field=x.field==='entries'?'Placement':x.field;
    const jump=x.field==='entries'?btn('auditStore','Open store','store','small secondary',row?'':x.id):row?btn('fix','Inspect','right','small secondary',row.id,`data-field="${esc(x.field)}"`):btn('navigate','Inspect','right','small secondary',x.field==='modules'?'settings':'checks');
    return `<div class="finding ${esc(x.severity)}"><div class="findingIcon" title="${esc(x.severity)}">${icon(x.severity==='info'?'info':'warning',18)}</div><div class="grow"><b>${esc(source)}</b> <small> / ${esc(field)}</small><p>${esc(ruleText[x.code]||x.message)}</p></div>${jump}</div>`;
 }).join('')||blank('done','No findings here','Repeat the audit after changing prices, placement or bundle contents.')}</div>
 <p class="assetScope">${icon('image',16)}${esc(report.assets?report.assets.references.length+' local texture packages checked. Only UEFN can verify the asset class.':report.assetError||'Open a managed project to check local icon packages.')}</p>`;
}
function valueChart(){
 if(!report.comparisons.length)return blank('box','No bundles yet','Group items to compare their bundle price with the cost of the included offers.',btn('navigate','Bundles','arrow','secondary','bundles'));
 const max=Math.max(1,...report.comparisons.flatMap(r=>[r.price||0,r.standalone||0]));
 const bar=(v,cls)=>`<div class="valueLine"><span><i class="${cls}" style="width:${Math.min(100,100*v/max)}%"></i></span><b>${v.toLocaleString()}</b></div>`;
 return `<div class="valueReport"><div class="line wrap spread"><h2>Bundle value</h2><div class="legend"><i></i> Bundle price <i></i> Individually</div></div>
 <p>${esc(report.comparisonBasis)} All values in V-Bucks.</p>
 ${report.comparisons.map(b=>{
    const row=itemById(b.id);
    const inputs=b.type==='runtime';
    return `<article class="valueRow">
     <div class="line">${art(row)}<span class="grow"><b class="cut">${esc(row.name)}</b>
     <small class="cut">${inputs?'Dynamic bundle':Object.entries(b.quantities).map(([id,n])=>n+' × '+esc(itemById(id)?.name)).join(', ')}</small></span>${tool('fix','Edit bundle','pen',row.id)}</div>
     ${inputs?'':bar(b.price,'priceBar')+bar(b.standalone,'retailBar')}
     <div class="line wrap spread">${badge(valueText(b),b.difference>0?'green':b.difference<0?'gold':'blue')}${btn('previewDirect',inputs?'Set test inputs':'Try bundle','eye','small',row.id)}</div></article>`;
 }).join('')}</div>`;
}
const routeLabels={listed:'Listed',bundle:'In a listed bundle',binding:'Input binding',code_only:'Code only'};
function graphView(){
 const graph=report.graph;
 const keys=new Map(graph.nodes.map(n=>[n.key,n]));
 if(!keys.has(graphKey))graphKey=keys.has('offer:'+chosen)?'offer:'+chosen:graph.nodes[0]?.key;
 const current=keys.get(graphKey);
 const incoming=graph.edges.filter(e=>e.to===graphKey);
 const outgoing=graph.edges.filter(e=>e.from===graphKey);
 const node=(n,edge)=>{
    const row=n.type==='store'?null:itemById(n.id);
    const note=edge?({lists:'Lists',shares_ownership:'Same ownership',includes:edge.behavior==='runtime'?'Runtime units':edge.behavior==='fill-to-max'?'Fill to max':'Includes × '+edge.quantity})[edge.type]:routeLabels[n.route]||'Storefront';
    return `<button class="graphNode" data-do="graphNode" data-k="${esc(n.key)}" aria-pressed="${n.key===graphKey}">${row?art(row):`<span class="storeGlyph">${icon('store',21)}</span>`}<span class="grow"><b>${esc(n.name)}</b><small>${esc(note)}</small></span></button>`;
 };
 const group=(edges,prop)=>`<div class="graphBranch ${prop}">${edges.map(e=>node(keys.get(e[prop]),e)).join('')||'<small>No connections</small>'}</div>`;
 const disconnected=graph.nodes.filter(n=>n.route==='code_only');
 return `<div class="graphView"><div class="graphControls"><div><h2>Dependency explorer</h2><p>Follow a connection in either direction.</p></div>${selectField('Focus','graphFocus',graph.nodes.map(n=>[n.key,n.name+' · '+n.type]),graphKey)}</div>
 <div class="graphPaper">
 <div class="graphLabels"><span>Referenced by</span><span>Selection</span><span>References</span></div>
 <div class="relationMap"><svg class="routeLines" aria-hidden="true"></svg>${group(incoming,'from')}<div class="graphCenter">${node(current)}
 ${current.type==='store'?btn('auditStore','View store','arrow','small',current.id):btn('fix','Inspect','arrow','small',current.id)}</div>${group(outgoing,'to')}</div></div>
 <div class="line spread"><h3>Only reachable through code</h3>${count(disconnected.length)}</div>
 <p>No visible store, listed bundle or generated input binding. Your own Verse may still call these helpers.</p>
 <div class="line wrap">${disconnected.map(n=>btn('graphNode',n.name,'link','small secondary',n.key)).join('')}</div></div>`;
}
function auditPage(){
 if(!report)return pageLayout('Economy audit','Checking your draft…',btn('labRetry','Refresh','refresh'));
 const c=report.coverage;
 const flow=report.graph.nodes.filter(n=>n.type!=='store');
 const counts=['listed','bundle','binding','code_only'].map(k=>flow.filter(n=>n.route===k).length);
 const tabs=[['issues','Findings','shield'],['value','Bundle value','bars'],['graph','Dependencies','route']];
 return pageLayout('Economy audit','Review pricing, placement and ownership in the applied draft.',
 `<section class="reach">
 <div class="reachFigure"><strong>${c.storeReachable}</strong><span>/ ${c.offers}</span><small>Store reachable</small></div>
 <div class="grow"><div class="coverageBar">${counts.map(n=>`<i style="width:${100*n/(c.offers||1)}%"></i>`).join('')}</div>
 <div class="coverageLegend">${counts.map((n,i)=>`<span><i></i>${['Listed','In bundle','Input only','Code only'][i]} <b>${n}</b></span>`).join('')}</div></div></section>
 <div class="auditTabs">${tabs.map(([id,title,glyph])=>`<button data-do="auditTab" data-k="${id}" aria-pressed="${auditTab===id}">${icon(glyph,17)}${title}</button>`).join('')}</div>
 ${auditTab==='issues'?auditIssues():auditTab==='value'?valueChart():graphView()}`,
 btn('labCopyReport','Copy report','copy','secondary')+tool('labRetry','Recheck files','refresh'),'audit');
}


function resetTrace(){trace=null;traceInput=null;labMode='success';}
function openDirect(id,detail=true){
 resetTrace();labSelected=id;labStore='';delivery='direct';hideBlocked=false;storeDetail=detail;shop=null;
 if(page==='shop')refreshLab();else navigate('shop');
}
function labAction(action,key){
 if(matrixAction(action,key)||caseAction(action,key))return true;
 switch(action){
   case 'labRetry':shop=null;report=null;refreshLab();break;
   case 'labSelect':{if(!labInputsReady())break;const y=$('.storeCanvas')?.scrollTop||0;labSelected=key;resetTrace();storeDetail=true;render();$('.storeCanvas').scrollTop=y;}
      if(matchMedia('(max-width:950px)').matches)$('[data-do=labBack]')?.focus();
      else $$('.shelfTile').find(e=>e.dataset.k===key)?.focus({preventScroll:true});break;
   case 'labBack':if(!labInputsReady())break;storeDetail=false;render();$$('.shelfTile').find(el=>el.dataset.k===labSelected)?.focus();break;
   case 'labActor':if(labInputsReady())actorDialog();break;
   case 'clearActor':applyScenario(newActor());break;
   case 'labRuntime':readRuntime();break;
   case 'resetRuntime':resetRuntimeInputs();$('#runtime input')?.focus();toast('Runtime values restored');break;
   case 'labRun':if(!labInputsReady())return true;runSimulation({...(page==='bench'?benchScenario():scenario()),offerId:labSelected,outcome:labMode});break;
   case 'labCarry':if(trace&&labInputsReady()){applyScenario({...actor,inventory:{...actor.inventory,...trace.after}});toast('Final inventory loaded for the next test');}break;
   case 'labToBench':case 'labTrace':if(!labInputsReady())return true;casePage=false;matrixOpen=false;benchRoute=routeKey(traceInput||scenario());navigate('bench');break;
   case 'previewDirect':openDirect(key);break;
   case 'labShowStore':previewFromScenario();break;
   case 'labCopyInput':if(visibleRun())copyText(JSON.stringify(visibleRun().scenario,null,2));break;
   case 'labCopyReport':copyText(JSON.stringify(page==='audit'?report:testRun,null,2));break;
   case 'auditTab':auditTab=key;labRefresh();break;
   case 'labFilter':labPane=key;labRefresh();break;
   case 'auditStore':storeId=key;navigate('stores');break;
   case 'graphNode':graphKey=key;labRefresh();$('.graphCenter button')?.focus();break;
   default:return false;
 }
 return true;
}
document.addEventListener('change',e=>{
 const el=e.target;
 if(!labPage()||job)return;
 if($('#runtime[data-changed]')){
    const values={i_labRoute:routeKey(scenario()),i_benchRoute:benchRoute,i_labMode:labMode,i_labItem:labSelected};
    if(Object.hasOwn(values,el.id)){el.value=values[el.id];labInputsReady();return;}
    if(el.id==='i_scopeOne'||el.id==='i_eligibleOnly'){el.checked=el.id==='i_scopeOne'?scopeOne:hideBlocked;labInputsReady();return;}
 }
 switch(el.id){
   case 'i_labRoute':{
      const next=el.value==='direct'?'direct':'store';
      const target=el.value.startsWith('s:')?el.value.slice(2):'';
      labCall('preview',{...actor,delivery:next,storefront:target},v=>{shop=v;delivery=next;labStore=target;storeDetail=false;resetTrace();});break;
   }
   case 'i_benchRoute':benchRoute=el.value;trace=null;traceInput=null;labRefresh('i_benchRoute');break;
   case 'i_eligibleOnly':hideBlocked=el.checked;resetTrace();labRefresh();break;
   case 'i_labMode':labMode=el.value;trace=null;traceInput=null;labRefresh();break;
   case 'i_matrixItem':matrixScopeId=el.value;resetMatrix();labRefresh(el.id);break;
   case 'i_labItem':labSelected=el.value;resetTrace();labRefresh(el.id);break;
   case 'i_scopeOne':scopeOne=el.checked;matrixScopeId=scopeOne?labSelected:'';resetMatrix();labRefresh(el.id);break;
   case 'i_graphFocus':graphKey=el.value;labRefresh();break;
 }
});
document.addEventListener('keydown',e=>{
 if(job||!state||$('#prompt').open||e.isComposing||page!=='shop')return;
 if(e.key==='Escape'&&storeDetail){e.preventDefault();labAction('labBack');return;}
 if(e.target.matches('.shelfTile')){
    const tiles=$$('.shelfTile'),index=tiles.indexOf(e.target);
    const step=Math.max(1,tiles.filter(t=>t.offsetTop===tiles[0].offsetTop).length);
    const next={ArrowLeft:index-1,ArrowRight:index+1,ArrowUp:index-step,ArrowDown:index+step,Home:0,End:tiles.length-1}[e.key];
    if(next!==undefined){e.preventDefault();tiles[next]?.focus();}
 }
});


const graphObserver=new ResizeObserver(drawGraph);
function observeGraph(){
 graphObserver.disconnect();
 const map=$('.relationMap');if(!map)return;
 graphObserver.observe(map);drawGraph();
}
function drawGraph(){
 const map=$('.relationMap');if(!map)return;
 const {left,top}=map.getBoundingClientRect();
 const center=map.querySelector('.graphCenter button').getBoundingClientRect();
 const targetY=center.top+center.height/2-top;
 const route=(node,inbound)=>{
    const rect=node.getBoundingClientRect();
    const x1=(inbound?rect.right:center.right)-left,x2=(inbound?center.left:rect.left)-left;
    const y=rect.top+rect.height/2-top,y1=inbound?y:targetY,y2=inbound?targetY:y;
    const dx=(x2-x1)*.58;
    return `<path d="M${x1} ${y1} C${x1+dx} ${y1} ${x2-dx} ${y2} ${x2} ${y2}"/><circle r="2.7" cx="${x2-2}" cy="${y2}"/>`;
 };
 map.querySelector('svg.routeLines').innerHTML=$$('.graphBranch.from button').map(el=>route(el,true)).join('')+$$('.graphBranch.to button').map(el=>route(el,false)).join('');
}
function resetRuntimeInputs(){
 const panel=$('#runtime');
 if(!panel)return;
 for(const el of panel.querySelectorAll('input'))el.value=el.defaultValue;
 delete panel.dataset.changed;clearError();
}
document.addEventListener('input',e=>{
 const inputs=e.target.closest('#runtime');
 if(!inputs)return;
 if([...inputs.querySelectorAll('input')].some(el=>el.value!==el.defaultValue))inputs.dataset.changed='true';
 else delete inputs.dataset.changed;
});

