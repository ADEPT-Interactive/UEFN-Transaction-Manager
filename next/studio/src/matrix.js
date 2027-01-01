// A run is immutable. Inspect its replay in a separate trace until the creator
// explicitly chooses to load the fixture into the editable scenario.
let matrixPlayer=null,matrixScopeId='',matrixApproval=null;
const matrixOffer=()=>itemById(matrixScopeId)?matrixScopeId:labSelected;
let matrixOpen=false,matrixReplay=null,matrixQuery='',matrixPage=0,matrixCursor=-1;
const matrixLimit=12;
const matrixNames={success:'Buy',cancel:'Cancel',duplicate:'Second prompt',restore:'Restore',error:'Error',
 missing_delta:'Missing grant',delta_first:'Early grant',removed:'Removal',consume_failed:'Consume fails',capacity:'Capacity'};
const matrixStates={passed:['Passed','done'],held:['Blocked','lock'],failed:['Failed','warning']};
const matrixState=c=>c.checkMatched===false?'failed':!c.exercised?'held':c.passed?'passed':'failed';
const matrixActive=()=>page==='bench'&&!casePage&&matrixOpen;
function visibleRun(){
 if(matrixActive())return matrixReplay;
 return trace&&traceInput?{trace,scenario:traceInput,mode:trace.outcome}:null;
}
function resetMatrix(close=false){
 testRun=null;matrixPlayer=null;matrixReplay=null;matrixQuery='';matrixPage=0;matrixPane='all';matrixCursor=-1;
 if(close){matrixOpen=false;matrixScopeId='';}
}
function labInputsReady(){
 const changed=$('#runtime[data-changed]');
 if(!changed)return true;
 showError('Choose Set inputs to apply these values, or Reset to discard your changes.');
 changed.querySelector('[data-do=labRuntime]')?.focus();
 return false;
}
function previewFromScenario(){
 if(!labInputsReady()||!labSelected)return;
 const requested=labSelected;
 const input=benchScenario();
 if(input.delivery==='direct'){openDirect(requested);return;}
 labCall('preview',input,v=>{
   if(!v.listings.some(o=>o.id===requested)){
      const name=itemById(requested)?.name||'This listing';
      const route=focused().find(s=>s.id===input.storefront)?.name||'All Offers';
      promptBox('Listing outside this storefront',`<p>${esc(name)} is not in ${esc(route)}. You can inspect it using its direct Verse helper without changing store membership.</p>`,
        'Preview directly',()=>{hidePrompt();openDirect(requested);});
      return;
   }
   delivery='store';labStore=input.storefront;shop=v;hideBlocked=false;storeDetail=true;
   resetTrace();navigate('shop');
 });
}
function matrixLaunch(){
 const previous=scopeOne&&testRun?itemById(matrixPlayer?.offerId)?.name:'';
 const sameTarget=!scopeOne||matrixPlayer?.offerId===labSelected;
 const info=testRun?`${previous?previous+' · ':''}${testRun.passed} passed · ${testRun.blocked} blocked · ${testRun.failed} failed`:
   'Run direct helpers against cancellation, duplicate prompts, inventory limits and restore.';
 return `<div class="matrixInvite"><div class="line">${icon('grid',19)}<b>${testRun?'Last run':'Compare scenarios'}</b></div>
   <p>${esc(info)}</p><div class="line wrap">${btn('matrixRun',testRun&&sameTarget?'Rerun matrix':scopeOne?'Run selected listing':'Run matrix','play','secondary')}
   ${testRun?btn('matrixOpen','View results','right','quiet'):''}</div></div>`;
}
function matrixHeader(){
 const item=itemById(matrixOffer());
 const title=scopeOne&&item?item.name:rows.length+' '+(rows.length===1?'listing':'listings');
 return `<div class="matrixTools"><div class="matrixTarget"><span>${icon('layers',18)}</span>
   <div class="grow">${scopeOne?selectField('Test one listing','matrixItem',namesFor(rows),matrixOffer()):`<b class="cut" title="${esc(title)}">${esc(title)}</b><small>Direct Verse helpers</small>`}</div></div>
   <div class="line wrap">${toggle('Selected listing only','scopeOne',scopeOne)}
    ${testRun?tool('labCopyReport','Copy results as JSON','copy'):''}
    ${btn('matrixRun',testRun?'Rerun matrix':'Run matrix','play','primary')}</div></div>`;
}
function matrixOverview(){
 const m=testRun;
 if(!m)return `<div class="matrixIntro">${icon('grid',28)}<h2>Test the catalog</h2>
    <p>Compare each listing across the same purchase scenarios. Inspect a result to see the simulated events or save it for future edits.</p>
    <div class="matrixGuide">${[['bag','Ownership','Restore, removal and capacity use a full inventory.'],['split','Timing','Try missing and out-of-order inventory changes.'],['tube','Runtime inputs','Unset values use the catalog price and one unit.']].map(([glyph,name,note])=>`<div>${icon(glyph,20)}<b>${name}</b><p>${note}</p></div>`).join('')}</div></div>`;
 const layout=matrixSelection();
 const metrics=[['all','All cases',m.total,'grid'],['passed','Passed',m.passed,'done'],['held','Blocked',m.blocked,'lock'],['failed','Failed',m.failed,'warning']];
 return `<div class="matrixMetrics" role="group" aria-label="Filter matrix results">${metrics.map(([id,name,value,glyph])=>
    `<button data-do="matrixFilter" data-k="${id}" aria-pressed="${matrixPane===id}" class="matrixMetric ${id}"><span>${icon(glyph,15)}${name}</span><b>${value.toLocaleString()}</b></button>`).join('')}</div>
 <div class="matrixActions">
   <label class="matrixSearch">${icon('search',16)}<input type="search" id="matrixSearch" aria-label="Search tested listings" placeholder="Find a listing or Verse key" value="${esc(matrixQuery)}" maxlength="120" autocomplete="off" spellcheck="false"></label>
   <div class="line wrap"><span id="matrixSummary" role="status">${esc(layout.summary)}</span>
   ${isReview()?'':btn('matrixSave','Save cases','save','secondary small','',matrixCandidates(layout).length?'':'disabled')}</div>
 </div>
 <div id="matrixTable">${matrixGrid(layout)}</div>
 <div class="matrixNotes"><p>${icon('info',15)}Blocked cases did not exercise the requested outcome. A dash means the case does not apply.</p>
 <p id="matrixHelp">Select Buy or Capacity to compare inventory. Use arrow keys to move, Page Up or Page Down to change pages, and Enter to replay.</p>
 <p>Restore, removal and capacity start with full inventory. Unset runtime inputs use the catalog price and one unit.</p></div>`;
}
function matrixSelection(){
 // Resolve labels from the applied catalog. A result index always refers to
 // the original Rust response even when the display is filtered or sorted.
 const listings=new Map(rows.map(row=>[row.id,row]));
 const byOffer=new Map(),kinds=new Set(),q=matrixQuery.trim().toLowerCase();
 const include=c=>matrixPane==='all'||matrixState(c)===matrixPane;
 let total=0;
 testRun.cases.forEach((c,index)=>{
    kinds.add(c.case);
    let group=byOffer.get(c.offerId);
    if(!group){
       const row=listings.get(c.offerId);
       group={row,cells:new Map(),matches:0,search:!q||[row?.name,row?.verseKey,c.offerId].some(v=>String(v||'').toLowerCase().includes(q))};
       byOffer.set(c.offerId,group);
    }
    const shown=include(c)&&group.search;
    if(shown){group.matches++;total++;}
    group.cells.set(c.case,{c,index,shown});
 });
 const groups=[...byOffer.values()].filter(g=>g.matches);
 const columns=[...Object.keys(matrixNames).filter(k=>kinds.has(k)),...[...kinds].filter(k=>!Object.hasOwn(matrixNames,k))];
 const pages=Math.max(1,Math.ceil(groups.length/matrixLimit));
 matrixPage=Math.min(pages-1,Math.max(0,matrixPage));
 const start=matrixPage*matrixLimit;
 const shown=groups.slice(start,start+matrixLimit);
 const summary=total+' '+(total===1?'case':'cases')+' · '+groups.length+' '+(groups.length===1?'listing':'listings')+
    (pages>1?' · Page '+(matrixPage+1)+' of '+pages:'');
 return {shown,summary,columns,pages,start,groups};
}
function matrixGrid(layout){
 const {shown,columns,pages,start,groups}=layout;
 if(!shown.length)return blank('search','No results in this view','Change the search or show all results. The run is still here.',btn('matrixReset','Show all results','refresh','secondary'));
 const visible=shown.flatMap(g=>columns.map(k=>g.cells.get(k)).filter(cell=>cell?.shown));
 if(!visible.some(cell=>cell.index===matrixCursor))matrixCursor=visible[0].index;
 const cell=(group,k,column)=>{
    const entry=group.cells.get(k);
    if(!entry?.shown)return `<div role="gridcell" aria-colindex="${column+2}" class="matrixGap" title="${entry?'Filtered out':'Not applicable'}"><span>${esc(matrixNames[k]||k)}</span>${entry?'·':'–'}</div>`;
    const {c,index}=entry;
    const state=matrixState(c),[label,glyph]=matrixStates[state];
    const outcome=testResultName(k,c);
    const detail=k==='success'||k==='capacity'?[...c.reasons.map(reasonName),c.granted+' granted']:state==='held'?c.reasons.map(reasonName):[];
    const name=[group.row?.name||c.offerId,outcome,label,...detail].join(' · ');
    return `<div role="gridcell" aria-colindex="${column+2}"><button class="matrixCell ${state}" data-do="matrixPlay" data-k="${index}" tabindex="${index===matrixCursor?0:-1}" title="${esc(name)}" aria-label="${esc(name)}">
       ${icon(glyph,16)}<span>${esc(matrixNames[k]||k)}</span></button></div>`;
 };
 return `<div role="grid" aria-rowcount="${groups.length+1}" aria-colcount="${columns.length+1}" aria-label="Simulated purchase cases" aria-describedby="matrixHelp" class="matrixGrid" style="--tests:${columns.length}">
   <div role="row" aria-rowindex="1" class="matrixHead"><span role="columnheader">Listing</span>${columns.map(k=>`<span role="columnheader" title="${esc(k==='success'?'Buy':testName(k))}">${esc(matrixNames[k]||k)}</span>`).join('')}</div>
   ${shown.map((g,i)=>`<div role="row" aria-rowindex="${start+i+2}" class="matrixRow"><div role="rowheader" aria-colindex="1" class="matrixListing">${art(g.row)}
     <div class="grow"><b class="cut">${esc(g.row?.name)}</b><small class="cut">${esc(g.row?.verseKey||g.row?.id)}</small></div></div>
     ${columns.map((k,j)=>cell(g,k,j)).join('')}</div>`).join('')}
 </div>
 ${pages>1?`<div class="line spread matrixPages" data-pages="${pages}"><small>Listings ${start+1}–${start+shown.length} of ${groups.length}</small>
    <div class="line">${btn('matrixFlip','Previous','left','small secondary','-1',matrixPage?'':'disabled')}
    ${btn('matrixFlip','Next','right','small secondary','1',matrixPage+1<pages?'':'disabled')}</div></div>`:''}`;
}
// Pair two Rust results, never the editable actor or another listing's trace.
// Capacity uses the same direct helper with each relevant item at its limit.
function inventoryPair(cases,selected){
 if(!selected||!['success','capacity'].includes(selected.case))return null;
 const pair={};
 for(const [index,c] of cases.entries()){
    if(c.offerId!==selected.offerId||!['success','capacity'].includes(c.case))continue;
    if(pair[c.case]||c.scenario?.offerId!==c.offerId||c.scenario.delivery!=='direct'||
       c.scenario.outcome!=='success'||!Number.isSafeInteger(c.granted)||c.granted<0||!Array.isArray(c.reasons))return null;
    pair[c.case]={c,index};
 }
 if(!pair.success||!pair.capacity||pair[selected.case].c!==selected)return null;
 const buy=pair.success.c,limit=pair.capacity.c;
 const {inventory:held={},...first}=buy.scenario;
 const {inventory:full,...second}=limit.scenario;
 if(!held||!full||typeof held!=='object'||typeof full!=='object'||Array.isArray(held)||Array.isArray(full)||
    JSON.stringify(first)!==JSON.stringify(second))return null;
 const ids=Object.keys(full);
 if(!ids.length||Object.keys(held).some(id=>!Object.hasOwn(full,id)))return null;
 const listing=itemById(selected.offerId);
 if(!listing||(!listing.items&&(ids.length!==1||ids[0]!==(listing.parent||listing.id))))return null;
 const items=[];
 for(const id of ids){
   const row=itemById(id), start=Object.hasOwn(held,id)?held[id]:0;
   if(!row||!Number.isSafeInteger(full[id])||full[id]<1||full[id]!==row.maxCount||
      !Number.isSafeInteger(start)||start<0||start>full[id])return null;
   items.push({name:row.name||id,start,max:full[id]});
 }
 return {buy:pair.success,full:pair.capacity,items};
}
function inventoryCompare(pair,mode){
 if(!pair)return '';
 const {buy,full,items}=pair;
 const listing=itemById(buy.c.offerId);
 const shared=listing?.parent&&items.length===1;
 const extra=[...buy.c.reasons,...full.c.reasons].some(r=>!['already_owned','at_capacity','insufficient_capacity'].includes(r));
 const same=items.every(item=>item.start===item.max);
 const cell=({c,index},label,capacity)=>{
    const code=matrixState(c),[status,glyph]=matrixStates[code];
    const result=c.reasons.length?c.reasons.map(reasonName).join(' · '):stateLabels[c.state]||c.state;
    const held=items.length===1?(capacity?items[0].max:items[0].start)+' of '+items[0].max+' held':'';
    const accessible=[label,status,held,result,c.granted+' granted','Replay events'].filter(Boolean).join(' · ');
    return `<button type="button" data-do="matrixPlay" data-k="${index}" class="invTrial ${code}"
         aria-pressed="${mode===c.case}" aria-label="${esc(accessible)}">
       <b>${label}</b><span class="invStatus">${icon(glyph,14)}${status}</span>
       ${held?`<span>${held}</span>`:''}<strong>${c.granted} granted</strong><span>${esc(result)}</span></button>`;
 };
 const stock=items.length===1?`<span class="invItem">${shared?`Shared item · ${esc(items[0].name)}`:esc(items[0].name)}</span>`:
    `<details><summary>Starting inventory for ${items.length} items</summary>
       <table><thead><tr><th scope="col">Item</th><th scope="col">Buy</th><th scope="col">Full</th></tr></thead>
       <tbody>${items.map(it=>`<tr><th scope="row">${esc(it.name)}</th><td>${it.start}</td><td>${it.max}</td></tr>`).join('')}</tbody></table>
     </details>`;
 const note=matrixState(full.c)==='failed'?'The full inventory check failed. Inspect its event trace.':
    extra?'Another rule also prevents a grant. Review the reasons for each result.':
    same?'The test player is already at the limit. Both checks start with the same inventory.':
    'At the limit, blocking an extra grant is the expected result.';
 return `<section class="invCompare" aria-label="Compare starting inventory">
      <h3>${shared?esc(listing.name):'Inventory check'}</h3>${stock}
      <div class="invTrials">${cell(buy,'Buy',false)}${cell(full,'Capacity',true)}</div>
      <p id="invHint">${note}</p></section>`;
}
function matrixDetail(){
 const {scenario:s,trace:t,mode}=matrixReplay;
 const selected=testRun.cases[matrixCursor];
 const row=itemById(selected.offerId);
 const pair=inventoryPair(testRun.cases,selected);
 const status=matrixState(selected);
 const [label,glyph]=matrixStates[status];
 const outcomes=testRun.cases.flatMap((item,i)=>{
    if(item.offerId!==selected.offerId||pair&&(item===pair.buy.c||item===pair.full.c))return [];
    const code=matrixState(item),[mark,symbol]=matrixStates[code],name=testResultName(item.case,item);
    return [`<button data-do="matrixPlay" data-k="${i}" aria-pressed="${i===matrixCursor}" class="resultLink ${code}"
       aria-label="${esc(name)} · ${mark}">${icon(symbol,16)}<span class="grow">${esc(name)}</span>${icon('right',14)}</button>`];
 }).join('');
 const inventory=Object.entries(s.inventory||{}).filter(([,n])=>n>0);
 const before=inventory.map(([id,n])=>`<li><span>${esc(itemById(id)?.name||id)}</span><b>× ${Number(n)}</b></li>`).join('');
 const facts=[['Player',[s.platform,s.country,s.age!=null?'Age '+s.age:null].filter(Boolean).join(' · ')||'No profile restrictions supplied'],
    ['Route','Direct Verse helper'],['Starting inventory',inventory.length?'':'Empty']];
 const runtime=s.prices?.[selected.offerId];
 if(runtime!=null)facts.push(['Runtime price',Number(runtime).toLocaleString()+' V-Bucks']);
 for(const [key,n] of Object.entries(s.quantities?.[selected.offerId]||{}))facts.push([itemById(key)?.name||key,String(n)+' units']);
 const title=testResultName(mode,selected);
 const why=status==='held'&&selected.reasons.length?selected.reasons.map(reasonName).join(' · ')+'. This case could not run.':
    status==='held'?'Player or listing rules prevented this case from running.':
    status==='failed'?'The trace did not satisfy this check. Inspect the events below.':
    mode==='capacity'?'A full inventory should prevent another grant.':
    mode==='cancel'||mode==='error'?'No additional inventory or simulated spend was expected.':
    'The simulated events matched this case.';
 return `<div class="resultNav line spread wrap">${btn('matrixBack','All results','left','secondary')}
   ${btn('matrixEdit','Load in scenarios','pen','secondary')}</div>
 <div class="matrixSplit"><section class="fixture" aria-label="Replayed case">
   <div class="fixtureIntro"><div class="statusMark ${status}">${icon(glyph,18)}${label}</div>
     <h2 id="matrixTitle" tabindex="-1"${pair?' aria-describedby="invHint"':''}>${esc(title)}</h2><p>${esc(why)}</p>
     <dl>${facts.map(([k,v])=>`<div><dt>${esc(k)}</dt><dd>${esc(v)}</dd></div>`).join('')}</dl>
     ${before?`<ul class="fixtureItems">${before}</ul>`:''}
   </div>
   ${inventoryCompare(pair,mode)}
   <div class="resultOther"><h3>${esc(row?.name||selected.offerId)}</h3>${outcomes}</div>
 </section><section class="traceSide" id="traceSide" aria-label="Simulated event trace" tabindex="-1">${tracePanel(t,s,mode)}</section></div>`;
}
function matrixPageBody(){
 return `<div class="pageBody bench matrixPage" data-scroll="${matrixReplay?'matrixReplay':'matrixOverview'}"><div class="content">
    <div class="labToolbar"><div class="line wrap"><h1>Test bench</h1>${labRibbon()}</div>${matrixReplay?'':actorButton()}</div>
    ${isReview()?btn('matrixExit','Scenarios','left','secondary'):benchTabs()}${matrixReplay?matrixDetail():matrixHeader()+matrixOverview()}
 </div></div>`;
}
function matrixFocus(selector,initial=false){
 requestAnimationFrame(()=>{
    const spot=$(selector);
    if(!spot)return;
    if(initial)spot.closest('.pageBody').scrollTop=0;
    spot.focus({preventScroll:true});spot.scrollIntoView({block:'nearest'});
 });
}
function matrixSearchResults(){
 const target=$('#matrixTable');
 if(!target||!testRun)return;
 const layout=matrixSelection();target.innerHTML=matrixGrid(layout);
 $('#matrixSummary').textContent=layout.summary;
 const save=$('[data-do=matrixSave]');if(save)save.disabled=!matrixCandidates(layout).length;
}
function updateMatrixCursor(cell){
 const active=$('.matrixCell[tabindex="0"]');
 if(active&&active!==cell)active.tabIndex=-1;
 cell.tabIndex=0;matrixCursor=Number(cell.dataset.k);
}
// The grid chooses coordinates only. Rust reconstructs their expected results
// from this draft and keeps the reviewed suite private until confirmation.
function matrixCandidates(layout){
 return layout.groups.map(group=>({row:group.row,cases:[...group.cells.values()]
    .filter(cell=>cell.shown&&matrixState(cell.c)==='passed').map(({c})=>c)})).filter(g=>g.cases.length);
}
function dismissMatrixReview(){
 const token=matrixApproval;
 matrixApproval=null;
 if(token)post('benchDismiss',{review:token});
}
function matrixSave(prior=null){
 if(!testRun||!matrixActive()||isReview())return;
 const snapshot=testRun;
 const layout=matrixSelection();
 const groups=matrixCandidates(layout);
 if(!groups.length){toast('Choose a view with passing cases.');return;}
 fetchChecks(()=>{
    if(snapshot!==testRun||!matrixActive()||!caseBook||job)return;
    const modes=layout.columns.filter(k=>groups.some(group=>group.cases.some(c=>c.case===k)));
    const countFor=k=>groups.reduce((n,g)=>n+Number(g.cases.some(c=>c.case===k)),0);
    const initial=modes.includes('success')?'success':modes[0];
    const option=(mode,n)=>`<label class="pickMode">
      <input type="checkbox" id="matrixPick_${esc(mode)}" value="${esc(mode)}" ${(prior?prior.modes.has(mode):mode===initial)?'checked':''}>
      <span>${esc(testName(mode))}</span><small aria-label="${n} eligible">${n}</small></label>`;
    const limited=layout.pages>1;
    const scope=matrixQuery.trim()?` matching “${esc(matrixQuery.trim())}”`:'';
    promptBox('Save cases as checks',`<div class="matrixPicker">
      <p>Choose passing cases to compare after an edit. Existing expectations stay unchanged.</p>
      <fieldset class="pickModes"><legend>Outcomes</legend>${modes.map(k=>option(k,countFor(k))).join('')}</fieldset>
      <details class="pickListings" ${prior?.expanded?'open':''}><summary><span>Listings${scope}</span><b id="pickTotal"></b></summary>
        <div class="pickLinks"><button type="button" id="pickAll" aria-label="All matching listings">All matching</button>
         ${limited?'<button type="button" id="pickPage" aria-label="This page of listings only">This page</button>':''}<button type="button" id="pickNone" aria-label="Clear listing selection">Clear</button></div>
        <div class="pickItems">${groups.map(({row},i)=>`<label><input type="checkbox" value="${i}" ${(prior?prior.listings.has(row.id):!limited||layout.shown.some(g=>g.row===row))?'checked':''}>
          ${art(row)}<span class="grow"><b class="cut">${esc(row.name)}</b><small class="cut">${esc(row.verseKey||row.id)}</small></span></label>`).join('')}</div>
      </details>
      <div class="pickSummary" role="status" id="pickSummary"></div>
    </div>`,'Review checks',()=>{
       const cases=selected();
       if(!cases.length||cases.length>64||!caseBook||snapshot!==testRun)return;
       const selection={scenario:matrixPlayer,cases};
       const current={
          modes:new Set($$('.pickModes input:checked').map(el=>el.value)),
          listings:new Set(listings.filter(el=>el.checked).map(el=>groups[Number(el.value)].row.id)),
          expanded:$('.pickListings').open
       };
       const head=caseBook.head;
       request('benchMatrix',{head,selection},v=>{
          if(!caseBook||head!==caseBook.head||snapshot!==testRun){
             if(v.review)post('benchDismiss',{review:v.review});
             return;
          }
          matrixConfirm(v,head,current);
       });
    });
    $('#prompt .dialogFoot').prepend($('#pickSummary'));
    const listings=$$('.pickItems input');
    const selected=()=>{
       const modes=new Set($$('.pickModes input:checked').map(el=>el.value));
       return listings.filter(el=>el.checked).flatMap(el=>groups[Number(el.value)].cases)
          .filter(c=>modes.has(c.case)).map(c=>({offerId:c.offerId,case:c.case}));
    };
    const update=()=>{
       clearError();const n=selected().length;
       const checked=listings.filter(el=>el.checked),count=checked.length;
       for(const option of $$('.pickMode')){
          const kind=option.querySelector('input').value;
          const hits=checked.filter(el=>groups[Number(el.value)].cases.some(c=>c.case===kind)).length;
          const label=option.querySelector('small');label.textContent=hits;label.setAttribute('aria-label',hits+' applicable');
       }
       $('#pickTotal').textContent=(limited&&count<groups.length?'This selection · ':'')+count+' of '+groups.length;
       const valid=n>0&&n<=64;
       $('#prompt [data-do=confirm]').disabled=!valid;
       const status=$('#pickSummary');
       status.classList.toggle('invalid',!valid);
       const used=caseBook.report.total;
       status.textContent=n>64?'Select up to 64 cases. Remove '+(n-64)+'.':
         n? n+(n===1?' case selected':' cases selected')+' · '+used+' of 64 saved':'Select at least one outcome and listing.';
    };
    for(const input of $$('.matrixPicker input'))input.addEventListener('change',update);
    for(const id of ['pickAll','pickPage','pickNone']){
       const button=$('#'+id);
       if(button)button.addEventListener('click',()=>{
          for(const el of listings)el.checked=id==='pickAll'||(id==='pickPage'&&layout.shown.some(g=>g.row===groups[Number(el.value)].row));
          update();
       });
    }
    update();focusChangeReview();
 });
}
function matrixConfirm(plan,head,selection){
 const revise=()=>{
    const foot=$('#prompt .dialogFoot');
    foot.insertAdjacentHTML('afterbegin',btn('matrixRevise','Back to cases','left','quiet'));
    const back=foot.querySelector('[data-do=matrixRevise]');
    back.addEventListener('click',e=>{
       e.stopPropagation();
       if(job)return;
       hidePrompt();matrixSave(selection);
    });
    focusChangeReview();
 };
 const n=plan.additions.length;
 if(!n){
    promptBox('Already saved',`<div class="caseDialog"><p>${plan.kept===1?'This scenario is':'All '+plan.kept+' selected scenarios are'} already in this set. No expectations changed.</p>
     <p>Open Saved checks to compare the current results with the originals.</p></div>`,'View saved checks',()=>{hidePrompt();caseAction('casePage','checks');});
    revise();return;
 }
 const row=entry=>{
    const expected=entry.expected;
    const status=[Number.isInteger(expected.price)?'Price '+expected.price.toLocaleString()+' V-Bucks':'No price',
        expected.simulatedVBucks?'Spent '+expected.simulatedVBucks.toLocaleString():'No spend',expected.granted+' granted'];
    if(expected.removed>expected.consumed)status.push((expected.removed-expected.consumed)+' removed');
    if(expected.consumed)status.push(expected.consumed+' consumed');
    return `<li><details><summary>${art(itemById(entry.scenario.offerId))}<span class="grow"><b>${esc(entry.label)}</b>
      <small>${esc(status.join(' · '))}</small></span>${icon('right',16)}</summary>${checkExpectations(entry)}</details></li>`;
 };
 const kept=plan.kept?plan.kept+(plan.kept===1?' existing scenario kept. ':' existing scenarios kept. '):'';
 const storage=plan.sessionOnly?'This set lasts for this workspace session. Export to keep a copy.':'These checks stay on this computer. Undo change restores the previous set.';
 promptBox('Review new checks',`<div class="matrixPicker">
    <div class="reviewCount"><span>Saved checks</span><b>${plan.before} ${icon('right',16)} ${plan.total}</b></div>
    <p>${esc(kept+storage)}</p>
    <ul class="pickReview" aria-label="New expected results">${plan.additions.map(row).join('')}</ul>
 </div>`,'Add '+n+(n===1?' check':' checks'),()=>{
    if(caseBook?.head!==head){showError('These checks changed. Refresh the matrix and review again.');return;}
    editChecks({change:'matrix',review:plan.review},n+(n===1?' check added':' checks added'),plan.before);
 });
 matrixApproval=plan.review;
 revise();
}

function matrixAction(action,key){
 if(page!=='bench'||!action.startsWith('matrix'))return false;
 switch(action){
  case 'matrixExit':matrixOpen=false;matrixReplay=null;labRefresh();matrixFocus('[data-do=labRun]',true);break;
  case 'matrixOpen':
   if(!labInputsReady())break;
   matrixOpen=true;casePage=false;matrixReplay=null;labRefresh();
   matrixFocus(testRun?'#matrixSearch':'[data-do=matrixRun]',true);break;
  case 'matrixSave':matrixSave();break;
  case 'matrixRun':{
   if(!labInputsReady())break;
   const target=matrixActive()?matrixOffer():labSelected;
   const player={...clone(actor),...(scopeOne?{offerId:target}:{})};
   labCall('matrix',player,v=>{
      resetMatrix();testRun=v;matrixPlayer=player;matrixScopeId=scopeOne?target:'';matrixOpen=true;casePage=false;
      matrixFocus('.matrixMetric.all',true);
   });break;
  }
  case 'matrixPlay':{
    const index=Number(key),c=testRun?.cases[index];
    if(!c||!matrixActive())break;
    const snapshot=testRun,previous=matrixReplay;
    labCall('simulate',c.scenario,t=>{
       if(snapshot!==testRun||!matrixActive()||matrixReplay!==previous)return;
       matrixCursor=index;
       matrixReplay={trace:t,scenario:clone(c.scenario),mode:c.case,origin:previous?.origin??index};
       matrixFocus('#matrixTitle',true);
    });break;
  }
  case 'matrixEdit':{
    if(!matrixReplay)break;
    const input=clone(matrixReplay.scenario);
    promptBox('Load this test player?',`<p>This replaces the inputs in Scenarios with the player, inventory and runtime values shown here. Your catalog and saved checks stay unchanged.</p>`,
       'Load scenario',()=>{hidePrompt();resetMatrix(true);replayScenario(input);});
    break;
  }
  case 'matrixBack':
    if(!matrixReplay)break;
    // A sibling case may be outside the active results filter. Return to the opening cell.
    matrixCursor=matrixReplay.origin??matrixCursor;
    matrixReplay=null;labRefresh();
    matrixFocus('.matrixCell[tabindex="0"]');break;
  case 'matrixReset':
    matrixQuery='';matrixPage=0;matrixPane='all';labRefresh();matrixFocus('#matrixSearch');break;
  case 'matrixFlip':
    matrixPage+=Number(key);matrixCursor=-1;matrixSearchResults();matrixFocus('.matrixCell[tabindex="0"]');break;
  case 'matrixFilter':
    matrixPane=key;matrixPage=0;matrixCursor=-1;labRefresh();break;
  default:return false;
 }
 return true;
}
document.addEventListener('input',e=>{
 if(e.target.id!=='matrixSearch')return;
 matrixQuery=e.target.value;matrixPage=0;matrixCursor=-1;matrixSearchResults();
});
document.addEventListener('focusin',e=>{
 if(e.target.matches('.matrixCell'))updateMatrixCursor(e.target);
});
document.addEventListener('keydown',e=>{
 if(e.defaultPrevented||!matrixActive()||job||$('#prompt').open||$('#navigator').open||e.isComposing||e.altKey||e.metaKey)return;
 if(e.key==='Escape'&&matrixReplay){e.preventDefault();matrixAction('matrixBack');return;}
 if(!e.target.matches('.matrixCell'))return;
 const cell=e.target;
 const rows=$$('.matrixRow'),group=cell.closest('.matrixRow');
 const siblings=[...group.querySelectorAll('.matrixCell')],i=siblings.indexOf(cell),position=rows.indexOf(group);
 let next;
 const column=cell.parentElement.getAttribute('aria-colindex');
 const jump=(r,dir)=>{
    if(!r)return;
    const options=[...r.querySelectorAll('.matrixCell')];
    return options.find(x=>x.parentElement.getAttribute('aria-colindex')===column)||options[dir>0?0:options.length-1];
 };
 const lastPage=Number($('.matrixPages')?.dataset.pages||1)-1;
 // Preserve the tested outcome across a page boundary whenever it applies.
 // Sparse filters and optional consumption cases can leave holes in a row.
 const across=(page,fromEnd,extreme=false)=>{
    if(page<0||page>lastPage)return;
    if(page!==matrixPage){matrixPage=page;matrixCursor=-1;matrixSearchResults();}
    const group=$$('.matrixRow').at(fromEnd?-1:0);
    return extreme?[...group.querySelectorAll('.matrixCell')].at(fromEnd?-1:0):jump(group,fromEnd?-1:1);
 };
 switch(e.key){
  case 'ArrowRight':next=siblings[i+1];break;
  case 'ArrowLeft':next=siblings[i-1];break;
  case 'ArrowUp':case 'ArrowDown':{
    const dir=e.key==='ArrowUp'?-1:1;
    const x=cell.getBoundingClientRect();
    // Compact cards can wrap into multiple lines. Prefer the closest
    // available cell on the adjacent visual line in the same listing.
    const options=siblings.map(el=>({el,b:el.getBoundingClientRect()})).filter(v=>dir*(v.b.top-x.top)>5)
       .sort((a,b)=>Math.abs(a.b.top-x.top)-Math.abs(b.b.top-x.top)||Math.abs(a.b.left-x.left)-Math.abs(b.b.left-x.left));
    next=options[0]?.el||jump(rows[position+dir],dir)||across(matrixPage+dir,dir<0);break;
  }
  case 'Home':next=e.ctrlKey?across(0,false,true):siblings[0];break;
  case 'End':next=e.ctrlKey?across(lastPage,true,true):siblings.at(-1);break;
  case 'PageUp':next=across(matrixPage-1,true);break;
  case 'PageDown':next=across(matrixPage+1,false);break;
  default:return;
 }
 e.preventDefault();if(next){updateMatrixCursor(next);next.focus({preventScroll:true});next.scrollIntoView({block:'nearest'});}
});
