// The Rust core owns observations and comparisons. The renderer holds only
// the last response for this draft and never supplies file paths or expected data.
let caseQuery='',casePage=false,caseBook=null,caseIndex=0,caseFilter='all',caseMessage='';
const caseLabels={matched:'Matched',changed:'Changed',unavailable:'Cannot run'};
const factLabels={price:'Listing price',pricing:'Price source',state:'Scenario result',buyOfferResult:'BuyOffer result',available:'Eligible',events:'Event order',
 granted:'Units granted',consumed:'Units consumed',removed:'Units removed',reasons:'Eligibility',comparison:'Bundle value',inventory:'Final inventory',
 items:'Included items',verseKey:'Public Verse key',simulatedVBucks:'Simulated spend'};
function resetSaved(switched){
 caseBook=null;caseMessage='';
 if(switched){caseQuery='';casePage=false;caseIndex=0;caseFilter='all';}
}
function benchTabs(){
 if(isReview())return '';
 return `<nav class="caseTabs" aria-label="Test bench views">
  <button data-do="casePage" data-k="run" aria-pressed="${!casePage&&!matrixOpen}">${icon('play',15)} Scenarios</button>
  <button data-do="matrixOpen" aria-pressed="${matrixActive()}">${icon('grid',15)} Matrix</button>
  <button data-do="casePage" data-k="checks" aria-label="Saved checks" aria-pressed="${casePage}">${icon('check',16)} Saved checks ${caseBook?.report.total?count(caseBook.report.total):''}</button>
 </nav>`;
}
function fetchChecks(after){
 request('benchList',{},v=>{
    caseBook=v;caseMessage='';
    if(!v.report.checks[caseIndex])caseIndex=0;
    if(after)requestAnimationFrame(after);
 });
}
function focusCase(selector){
 requestAnimationFrame(()=>{const el=$(selector);if(!el)return;el.scrollIntoView({block:'nearest'});el.focus({preventScroll:true});});
}
function editChecks(data,message,startAt=caseIndex){
 request('benchChange',{head:caseBook.head,...data},v=>{
    caseBook=v;caseFilter='all';caseQuery='';casePage=true;matrixOpen=false;resetChanges(false);
    caseIndex=Math.max(0,Math.min(v.report.total-1,data.change==='add'?v.report.total-1:startAt));
    caseMessage=message;focusCase(v.report.total?'#caseDetail':'[data-do=caseImport]');
 });
}
function keepScenario(){
 const run=visibleRun();
 if(!run||isReview()||!labInputsReady())return;
 const {trace,scenario:traceInput,mode}=run;
 if(!caseBook){fetchChecks(keepScenario);return;}
 const item=itemById(trace.id),name=testResultName(mode,trace),label=`${item?.name||trace.id} · ${name}`;
 const text=caseBook.sessionOnly?'These checks last until you switch catalogs or close UTM. Export a JSON file to keep them.':
    'Saved on this computer. Export as JSON to share with a teammate or coding agent.';
 promptBox('Save this result as a check',`<div class="caseDialog"><div class="savePreview">${art(item,true)}<div class="grow"><b>${esc(item?.name)}</b><p>${esc(name)} · ${trace.granted} granted · ${trace.simulatedVBucks} V-Bucks simulated</p></div></div>
    ${field('Check name','caseName',label.slice(0,80),{id:'caseName',extra:'maxlength="80" required autofocus'})}
    <p>Reuse this test player to catch changes in price, grants, eligibility and event order.</p>
    <p class="caseNote">${text}</p></div>`,'Save check',()=>{
        const value=$('#caseName').value.trim();
        if(!value){showError('Give this check a name.');$('#caseName').focus();return;}
        editChecks({change:'add',label:value,scenario:traceInput},'Check saved');
    });
}
function caseFact(key,value){
 if(value==null)return 'None';
 if(key==='price'||key==='simulatedVBucks')return Number(value).toLocaleString()+' V-Bucks';
 if(typeof value==='boolean')return value?'Yes':'No';
 if(key==='reasons')return value.map(v=>reasonLabels[v]||v).join(' · ')||'No restrictions';
 if(key==='inventory')return Object.entries(value).map(([id,n])=>(itemById(id)?.name||id)+' × '+n).join('\n')||'Empty';
 if(key==='events')return value.map((e,i)=>`${i+1}. ${traceLabels[e.event]||e.event} · ${e.id} · ${e.quantity}`).join('\n')||'No events';
 if(key==='items')return value.map(x=>`${x.quantity} × ${x.verseKey||x.id} · ${x.type} · max ${x.limit}${x.autoConsume?' · auto-consume':''}${x.paidRandom?' · random':''}${x.odds?' · '+x.odds:''}`).join('\n')||'Empty';
 if(key==='comparison')return `Separate ${value.standalone} · difference ${value.difference}`;
 return String(value).replaceAll('_',' ');
}
function caseDiff(rows){
 return `<div class="caseCompare"><div class="caseValues"><strong>Saved</strong><strong>Current draft</strong></div>${rows.map(d=>{
    let prev=caseFact(d.field,d.expected),now=caseFact(d.field,d.actual);
    // Show exact values whenever shorthand would conceal the difference.
    if(prev===now){prev=JSON.stringify(d.expected,null,2);now=JSON.stringify(d.actual,null,2);}
    return `<section><b>${esc(factLabels[d.field]||d.field)}</b><div class="caseValues"><span><span class="srOnly">Saved </span>${esc(prev)}</span><span><span class="srOnly">Current draft </span>${esc(now)}</span></div></section>`;
 }).join('')}</div>`;
}
function checkExpectations(test){
 const {scenario:s,expected:f}=test;
 const player=[s.platform||'Any platform',s.country||'Any region',s.age!=null?'Age '+s.age:'Age unset'].join(' · ');
 const fields=[['Public Verse key',f.verseKey],['Player',player],['Starting inventory',caseFact('inventory',s.inventory||{})]];
 if(s.prices?.[s.offerId]!=null)fields.push(['Runtime price',caseFact('price',s.prices[s.offerId])]);
 if(s.quantities?.[s.offerId])fields.push(['Runtime units',caseFact('inventory',s.quantities[s.offerId])]);
 fields.push(['Eligibility',caseFact('reasons',f.reasons)],['Included items',caseFact('items',f.items)],
     ['BuyOffer result',f.buyOfferResult==null?'Skipped':String(f.buyOfferResult)],
     ['Final inventory',caseFact('inventory',f.inventory)],['Expected events',caseFact('events',f.events)]);
 return `<dl class="checkExpectations">${fields.map(([k,v])=>`<div><dt>${esc(k)}</dt><dd>${esc(v)}</dd></div>`).join('')}</dl>`;
}
function caseDetail(row){
 if(!row&&caseQuery)return blank('search','No matching checks','Try a different name, Verse key or changed field.',btn('caseClearSearch','Clear search','refresh','secondary'));
 if(!row)return blank('filter','No checks in this group','Choose another group or run your checks again.');
 const test=caseBook.suite.checks[row.index],s=test.scenario,f=test.expected,item=itemById(row.offerId);
 const line=[s.platform||'No platform',s.country||'No country',s.age!=null?'Age '+s.age:'No age',s.delivery==='direct'?'Direct helper':s.storefront?(focused().find(x=>x.id===s.storefront)?.name||s.storefront):'All Offers'].filter(Boolean);
 const diff=row.differences;
 return `<header class="caseTitle">${item?art(item,true):icon('warning',27)}<div class="grow"><small>${esc(item?.name||row.offerId)}</small><h2>${esc(row.label)}</h2></div>
   ${tool('caseRemove','Remove check','trash')}</header>
 <div class="casePlayer">${icon('person',16)}<span>${esc(line.join(' · '))}</span></div>
 ${row.status==='unavailable'?notice(row.reason,'warn'):diff.length?caseDiff(diff):
   `<div class="caseSame">${icon('done',21)}<div><b>Matches the saved result</b><p>${esc(testResultName(s.outcome||'success',f))} · ${esc(caseFact('state',f.state))}</p></div></div>`}
 <dl class="caseMetrics">${[['Saved price',f.price??'—'],['Granted',f.granted],['Consumed',f.consumed],['Events',f.events.length]].map(([k,v])=>`<div><dt>${k}</dt><dd>${esc(v)}</dd></div>`).join('')}</dl>
 <details><summary>Synthetic inputs and expected result</summary>${checkExpectations(test)}<details><summary>Check JSON</summary><pre tabindex="0">${esc(JSON.stringify(test,null,2))}</pre></details></details>
 <div class="line wrap caseFoot">${item?btn('fix','Inspect listing','pen','small secondary',row.offerId,'data-field="priceVBucks"'):''}
 ${row.status!=='unavailable'?btn('caseReplay','Replay','play','small secondary'):''}
 ${diff.length?btn('caseAccept','Use current result','done','small primary'):''}</div>`;
}
// Filtering changes only the view. Every action retains the stable index in
// the current book even when earlier rows are hidden or no longer runnable.
function filterChecks(){
 const query=caseQuery.trim().toLowerCase();
 const matches=caseBook.report.checks.filter(row=>caseFilter==='all'||row.status===caseFilter);
 const filtered=matches.filter(row=>{
    if(!query)return true;
    const {scenario:s,expected:f}=caseBook.suite.checks[row.index];
    const item=itemById(row.offerId);
    return [row.label,row.offerId,item?.name,item?.verseKey,f.verseKey,testResultName(s.outcome||'success',f),
       s.country,s.platform,s.storefront,caseLabels[row.status],...row.differences.map(d=>factLabels[d.field])]
       .some(v=>v!=null&&String(v).toLowerCase().includes(query));
 });
 const row=filtered.find(x=>x.index===caseIndex)||filtered[0];
 if(row)caseIndex=row.index;
 return {filtered,row,total:matches.length};
}
function checkCards(view){
 const {filtered,row}=view;
 return filtered.map(x=>{
    const title=itemById(x.offerId)?.name||x.offerId;
    const prev=caseBook.suite.checks[x.index];
    const fields=x.differences.map(d=>factLabels[d.field]||d.field);
    const detail=fields.length?fields[0]+(fields.length>1?' +'+(fields.length-1):''):
        x.label.startsWith(title+' · ')?prev.expected.verseKey:title;
    return `<button class="caseRow ${x.status}" data-do="caseSelect" data-k="${x.index}" aria-pressed="${x===row}"
       tabindex="${x===row?0:-1}" aria-controls="caseDetail" title="${esc(x.label+' · '+prev.expected.verseKey)}">
       <span class="caseFlag">${icon(x.status==='matched'?'done':x.status==='changed'?'split':'warning',18)}</span>
       <span class="grow cut"><b class="cut">${esc(x.label)}</b><small class="cut">${esc(detail)} · ${caseLabels[x.status]}</small></span>${icon('right',14)}</button>`;
 }).join('')||'<p class="caseNone">No matching checks</p>';
}
function keepCheckInView(){
 const button=$('.caseRow[aria-pressed=true]'),list=$('.testShelf');
 if(!button||!list)return;
 const box=button.getBoundingClientRect(),shelf=list.getBoundingClientRect();
 if(box.top<shelf.top+4)list.scrollTop-=shelf.top-box.top+4;
 else if(box.bottom>shelf.bottom-4)list.scrollTop+=box.bottom-shelf.bottom+4;
}
function matchCount(view){
 return view.filtered.length+' of '+view.total;
}
function searchSavedChecks(value){
 caseQuery=value;
 const view=filterChecks();
 $('#checkCount').textContent=matchCount(view);
 $('.testShelf').innerHTML=checkCards(view);
 $('#caseDetail').innerHTML=caseDetail(view.row);
 keepCheckInView();
}
function selectCheck(button,open){
 const index=Number(button?.dataset.k);
 const row=caseBook?.report.checks[index];
 if(!button||!row)return;
 const previous=$('.caseRow[aria-pressed=true]');
 if(previous){previous.tabIndex=-1;previous.setAttribute('aria-pressed','false');}
 caseIndex=index;button.tabIndex=0;button.setAttribute('aria-pressed','true');
 $('#caseDetail').innerHTML=caseDetail(row);
 keepCheckInView();
 if(open)focusCase('#caseDetail');else{button.focus({preventScroll:true});button.scrollIntoView({block:'nearest'});}
}
document.addEventListener('input',e=>{
 if(e.target.id==='checkSearch'&&caseBook&&casePage)searchSavedChecks(e.target.value);
});
document.addEventListener('keydown',e=>{
 if(e.defaultPrevented||page!=='bench'||!casePage||!caseBook||job||$('#prompt').open||$('#navigator').open||e.isComposing||e.altKey||e.metaKey)return;
 const button=e.target.closest('.caseRow'),search=e.target.id==='checkSearch';
 if(!button&&!search)return;
 if(e.key==='Escape'&&caseQuery){
    e.preventDefault();$('#checkSearch').value='';searchSavedChecks('');$('#checkSearch').focus();return;
 }
 const visible=$$('.caseRow');
 if(!visible.length)return;
 if(search){
    if(e.key==='ArrowDown'||e.key==='Enter'){
       e.preventDefault();
       selectCheck($('.caseRow[aria-pressed=true]')||visible[0],e.key==='Enter');
    }
    return;
 }
 const at=visible.indexOf(button);
 const step=Math.max(1,Math.floor($('.testShelf').clientHeight/Math.max(1,button.offsetHeight+6)));
 const target={ArrowUp:at-1,ArrowDown:at+1,Home:0,End:visible.length-1,PageUp:at-step,PageDown:at+step}[e.key];
 if(target==null)return;
 e.preventDefault();selectCheck(visible[Math.max(0,Math.min(visible.length-1,target))],false);
});
function savedChecksPage(){
 if(!caseBook)return `<section class="caseWrap">${blank('check','Saved checks','Compare previous results with the applied draft.',btn('caseRefresh','Load checks','refresh','secondary'))}</section>`;
 const b=caseBook.report;
 const menu=`<div class="line wrap caseMenu">${btn('caseImport','Import JSON','folder','small secondary')}${b.total?btn('caseExport','Export JSON','export','small secondary'):''}
    ${caseBook.canUndo?btn('caseUndo','Undo change','undo','small quiet'):''}${btn('caseRefresh','Run again','refresh','small secondary')}</div>`;
 const helper=caseBook.sessionOnly?'Checks in this untitled draft are temporary. Export before closing or switching projects.':
   'Saved locally for this catalog. The comparison uses your applied draft.';
 if(!b.total)return `<div class="line wrap spread caseTools"><p>${caseMessage?`<strong class="caseNotice" role="status">${esc(caseMessage)}. </strong>`:''}${helper}</p>${menu}</div>
    <div class="emptyTests">${blank('tube','Keep a result to compare later','Run a purchase scenario and choose Save check. UTM will flag changes to eligibility, pricing and inventory when you edit your catalog.',
       btn('casePage','Start a scenario','play','primary','run'))}</div>`;
 const view=filterChecks();
 requestAnimationFrame(keepCheckInView);
 const tile=(key,name,n)=>`<button class="caseStat ${key}" data-do="caseFilter" data-k="${key}" aria-pressed="${caseFilter===key}"><b>${n}</b><span>${name}</span></button>`;
 return `<div class="line wrap spread caseTools"><p>${caseMessage?`<strong class="caseNotice" role="status">${esc(caseMessage)}. </strong>`:''}${helper}</p>${menu}</div>
  <div class="caseTotals" role="group" aria-label="Filter saved checks">${tile('all','All checks',b.total)}${tile('matched','Matched',b.matched)}${tile('changed','Changed',b.changed)}${tile('unavailable','Cannot run',b.unavailable)}</div>
  <div class="caseSplit"><div class="caseBrowser">
   <label class="matrixSearch caseSearch">${icon('search',16)}<input type="search" id="checkSearch" aria-label="Search saved checks" aria-controls="checkResults" value="${esc(caseQuery)}" placeholder="Find a check or Verse key" autocomplete="off" maxlength="120" spellcheck="false"></label>
   <div class="caseSearchCount"><span id="checkCount" role="status">${matchCount(view)}</span><span>↑ ↓ to browse</span></div>
   <div class="testShelf" id="checkResults" role="group" aria-label="Saved scenarios" data-scroll="savedList">${checkCards(view)}</div></div>
   <section id="caseDetail" tabindex="-1" aria-label="Saved result comparison">${caseDetail(view.row)}</section></div>`;
}
function caseAction(action,key){
 if(isReview()||page!=='bench'||!action.startsWith('case'))return false;
 const selected=caseBook?.suite.checks[caseIndex],row=caseBook?.report.checks[caseIndex];
 if(!selected&&['caseRemove','caseReplay','caseAccept'].includes(action))return true;
 switch(action){
    case 'casePage':
      if(!labInputsReady())break;
      casePage=key==='checks';caseQuery='';matrixOpen=false;caseFilter='all';labRefresh();if(casePage)fetchChecks();break;
    case 'caseRefresh':fetchChecks(()=>toast('Checks compared with the current draft'));break;
    case 'caseKeep':keepScenario();break;
    case 'caseSelect':selectCheck($$('.caseRow').find(b=>b.dataset.k===key),true);break;
    case 'caseClearSearch':$('#checkSearch').value='';searchSavedChecks('');$('#checkSearch').focus();break;
    case 'caseFilter':caseFilter=key;caseMessage='';labRefresh();break;
    case 'caseReplay':{
        if(!selected)return true;
        resetMatrix(true);replayScenario(selected.scenario);break;
    }
    case 'caseRemove':confirmBox('Remove this saved check?',selected.label+' will leave this set. You can undo the most recent change.','Remove check',()=>editChecks({change:'remove',index:caseIndex},'Check removed'),true);break;
    case 'caseAccept':
        promptBox('Use the current result?',`<div class="caseDialog"><p>Update the expected result for <b>${esc(selected.label)}</b> using this draft. This does not change the catalog.</p>${caseDiff(row.differences)}</div>`,
            'Update check',()=>editChecks({change:'accept',index:caseIndex},'Expected result updated'));break;
    case 'caseUndo':editChecks({change:'undo'},'Previous checks restored');break;
    case 'caseExport':request('benchExport',{head:caseBook.head},()=>toast('Saved a portable JSON file'));break;
    case 'caseImport':request('benchOpen',{head:caseBook.head},plan=>{
        const added=plan.report.checks.slice(-plan.added);
        const msg=added.map(x=>`<li>${esc(x.label)} · ${caseLabels[x.status]}</li>`).join('');
        promptBox('Review imported checks',`<div class="caseDialog"><p>${plan.added===1?'One new check':plan.added+' new checks'} will join this catalog. Existing results stay in place.</p><ul class="caseImport">${msg}</ul>
          <p>Only synthetic inputs and expected results are stored. A changed result does not edit your catalog.</p></div>`,
          'Add checks',()=>editChecks({change:'merge',review:plan.review},'Imported checks added'));
    });break;
    default:return false;
 }
 return true;
}
