// Offline harness for the Studio controls. No native host, customer data or store calls.
// Insertion points below bring in both exact acceptance sequences, including their selectors.
let testRun=null,matrixPane='all',actor=newActor(),traceInput=null;
let presented=0,delayed=null,deferNext=false;
const box=$('#exercise'),stats=$('#stats');
box.before(stats);
$('#controls').hidden=true;
$('#controls').style.display='none';
box.insertAdjacentHTML('beforebegin','<dialog id="prompt"></dialog><dialog id="navigator"></dialog>');
window.addEventListener('error',e=>stats.textContent='FAIL '+e.message);
function check(ok,why){if(!ok)throw Error(why);presented++;}
function art(){return '';}
// Captures belong to the native driver. This DOM-only harness checks the
// corresponding control at each cue and never emits a screenshot receipt.
async function capture(label){
 const expected={'matrix-available':'Successful purchase','matrix-owned':'Buy attempt'};
 if(!expected[label]||$('#matrixTitle').textContent!==expected[label])throw Error('Wrong view at '+label);
}
function request(){throw Error('No IPC permitted');}
function field(label,key,value){return '<input id="caseName" value="'+esc(value)+'">';}
function promptBox(title,html){
 const prompt=$('#prompt');
 prompt.innerHTML=html+btn('cancel','Cancel');
 prompt.showModal();
}
function labRefresh(){
 box.innerHTML=matrixReplay?matrixDetail():matrixGrid(matrixSelection());
}
function labCall(action,scenario,after){
 if(action!=='simulate')throw Error('Unexpected action '+action);
 const c=testRun.cases.find(item=>item.scenario===scenario);
 const row=itemById(c.offerId),before=clone(scenario.inventory||{}),inventory=clone(before);
 const id=row.items?.[0]?.entitlementId||row.parent||row.id;
 if(c.granted)inventory[id]=(inventory[id]||0)+c.granted;
 const held=c.state==='blocked';
 const event=held?'Unavailable':c.state==='completed'?'BuyOfferTrue':'BuyOfferFalse';
 const replay={id:c.offerId,state:c.state,outcome:scenario.outcome,reasons:c.reasons,
   before,after:inventory,granted:c.granted,removed:0,consumed:0,
   buyOfferResult:held?null:c.state==='completed',simulatedVBucks:c.granted?row.priceVBucks:0,
   events:[{stage:'check',event,id:c.offerId,quantity:c.granted}],
   offer:{id:row.id,price:row.priceVBucks,items:[{id,name:itemById(id).name}]}};
 const respond=()=>{after(replay);labRefresh();};
 if(deferNext){deferNext=false;delayed=respond;}else respond();
}
document.addEventListener('click',e=>{
 const b=e.target.closest('button[data-do]');
 if(!b)return;
 if(b.dataset.do==='caseKeep')keepScenario();
 else if(b.dataset.do==='cancel'){$('#prompt').close();$('#prompt').replaceChildren();}
 else matrixAction(b.dataset.do,b.dataset.k);
});
function show(cases,pane='all'){
 matrixOpen=true;matrixReplay=null;matrixCursor=-1;matrixPage=0;matrixQuery='';
 matrixPane=pane;testRun={cases};labRefresh();
}
// IPC replies in this fixture are synchronous. Wait for the real focus frame on
// grid return and when explicitly checking the replay heading, not after each click.
const frame=()=>new Promise(done=>requestAnimationFrame(done));
const idle=()=>matrixReplay?Promise.resolve():frame();
function key(k){
 const event=new KeyboardEvent('keydown',{key:k,bubbles:true,cancelable:true});
 document.activeElement.dispatchEvent(event);
 check(event.defaultPrevented,'Key not handled: '+k);
}
async function flow(){
 const rev=state.revision='synthetic',catalog=JSON.stringify(state.catalog);
 page='bench';caseBook={sessionOnly:true};
 const retainedPlayer=JSON.stringify(actor),retainedTrace=JSON.stringify(traceInput);
 /* CLICK */
 show(pass);
 $('.matrixCell').focus();
 key('ArrowRight');check(document.activeElement.dataset.k==='1','Right to Capacity');
 key('Home');check(document.activeElement.dataset.k==='0','Home to Buy');
 key('End');check(document.activeElement.dataset.k==='1','End to Capacity');
 key('ArrowLeft');check(document.activeElement.dataset.k==='0','Left to Buy');
 /* CAPACITY */
 await choose('matrixBack');
 check(document.activeElement.dataset.k===String(capacityIndex),'Capacity is the origin');
 Object.assign(actor,{inventory:{expedition_pass:1}});
 const ownedSnapshot=JSON.stringify(actor);
 const primary=stockCases('expedition_pass',{expedition_pass:1});
 show([...primary,...owner],'held');
 const first=$('.matrixCell');first.focus();
 key('ArrowDown');check(document.activeElement.dataset.k==='2','Skip hidden cases');
 /* HELD */
 check(document.activeElement.dataset.k==='2'&&$$('.matrixCell[tabindex="0"]').length===1,'Preserve one tab stop');
 check(ownedSnapshot===JSON.stringify(actor),'Replay mutated the actor');

 // Both blocked Buy cells use the same inventory. Check that a different requested
 // outcome cannot turn a hidden sibling into "Successful purchase" either.
 const cancelBlocked=clone(owner[0]);cancelBlocked.case=cancelBlocked.scenario.outcome='cancel';
 show([...owner,cancelBlocked]);
 await choose('matrixPlay','2');
 await frame();
 check(document.activeElement.id==='matrixTitle','Replay heading receives focus');
 check($('.resultLink[data-k="0"]').textContent.includes('Buy attempt'),'Blocked sibling uses result label');
 check(!$('.resultOther').textContent.includes('Successful purchase'),'Sibling heading is honest');
 await choose('matrixPlay','0');
 check($('.traceHeader').textContent.includes('Buy attempt')&&!$('.traceHeader').textContent.includes('Successful purchase'),'No false completion');
 check($('.exchange').textContent.includes('Skipped')&&$('.traceSummary').textContent.includes('0 granted'),'Skipped prompt');
 const f={...matrixReplay.trace,inventory:matrixReplay.trace.after,items:[],price:550,verseKey:'weekend_pass'};
 const row={index:0,label:'Saved by a creator',offerId:'weekend',differences:[],status:'matched'};
 caseBook={suite:{checks:[{scenario:matrixReplay.scenario,expected:f}]},report:{checks:[row]}};
 check(caseDetail(row).includes('Buy attempt')&&caseDetail(row).includes(row.label),'Saved result retains user label');
 caseQuery='buy attempt';check(filterChecks().row===row,'Find blocked check');
 caseQuery='successful purchase';check(!filterChecks().row,'No false success search match');
 caseQuery='';
 await choose('matrixPlay','1');
 key('Escape');await idle();
 check(document.activeElement.dataset.k==='2'&&!matrixReplay,'Escape returns to original cancellation cell');
 await choose('matrixPlay','0');
 deferNext=true;
 $('.invTrial:last-child').click();
 key('Escape');delayed();await idle();
 check(!matrixReplay&&matrixCursor===0,'Late sibling reply must not reopen replay');
 check(!inventoryPair([pass[0],sample('expedition_pass',{summit_badge:1},0,['already_owned'],{capacity:true})],pass[0]),'Do not borrow a different durable');
 check(!inventoryPair([owner[0],sample('weekend',{summit_badge:1},0,['already_owned'],{capacity:true})],owner[0]),'Alternate must retain its own item');
 const malformed=clone(pass);malformed[0].scenario.inventory=[];
 check(!inventoryPair(malformed,malformed[0]),'Reject malformed inventory');

 // Authored outcomes use Rust field names and published reason codes. No simulator is run.
 const age={minimumPurchaseAge:18},country={blockedCountryCodes:['US']},platform={blockedPlatformFamilies:['Xbox']};
 const scenarios=[
  ['country_blocked','Unavailable in this region',{country:'US'},country],
  ['age_below_minimum','Below the minimum age',{age:14},age],
  ['platform_blocked','Unavailable on this platform',{platform:'Xbox'},platform],
  ['age_required','Set the test age',{age:undefined},age],
  ['country_required','Choose a country',{country:undefined},country],
  ['platform_required','Choose a platform',{platform:undefined},platform],
 ];
 for(const [reason,label,attrs,offerRestrictions] of scenarios){
    // Use an explicitly restricted fixture row without editing the sample catalog.
    rows=rows.map(r=>r.id==='expedition_pass'?{...r,offerRestrictions}:r);
    const restricted=clone(pass);
    for(const entry of restricted){
       entry.scenario=clone({...entry.scenario,...attrs});
       entry.reasons.unshift(reason);entry.state='blocked';entry.granted=0;
    }
    Object.assign(restricted[0],{passed:false,exercised:false});
    show(restricted);
    $('.matrixCell').click();
    check($('#matrixTitle').textContent==='Buy attempt'&&$('.traceHeader').textContent.includes('Buy attempt'),reason+' name');
    check($('.invTrial').textContent.includes(label)&&$('.traceSummary').textContent.includes(label),reason+' reason');
    check($('#invHint').textContent.includes('Another rule'),reason+' eligibility');
 }
 // Nine crates leave room for a single unit. Only the two-unit bundle should be refused.
 rows.push({id:'pair',name:'Crate pair',priceVBucks:200,items:[{entitlementId:'trail_crate',quantity:2}]});
 for(const [id,reason,count,label] of [['trail_crate','at_capacity',10,'Inventory full'],['pair','insufficient_capacity',9,'Not enough inventory space']]){
    const group=[sample(id,{trail_crate:count},0,[reason]),sample(id,{trail_crate:10},0,['at_capacity'],{capacity:true})];
    show(group);$('.matrixCell').click();
    check($('.invTrial').textContent.includes(count+' of 10 held')&&$('.invTrial').textContent.includes(label),reason);
    check($('.traceSummary').textContent.includes('0 granted')&&$('.invTrial:last-child').textContent.includes('Passed'),'Expected guard: '+reason);
 }
 rebuild();
 const single=[sample('trail_crate',{trail_crate:9},1),sample('trail_crate',{trail_crate:10},0,['at_capacity'],{capacity:true})];
 show(single);$('.matrixCell').click();
 check($('.invTrial').textContent.includes('9 of 10 held')&&$('.invTrial').textContent.includes('1 granted'),'One remaining slot permits one crate');
 show(pass);await choose('matrixPlay','0');
 check($('#matrixTitle').textContent==='Successful purchase'&&$('.traceHeader').textContent.includes('Successful purchase'),'Completed Buy keeps success wording');
 check($('.traceSummary').textContent.includes('1 granted')&&!$('.traceHeader').textContent.includes('attempt'),'Real completion wording');
 check(state.revision===rev&&catalog===JSON.stringify(state.catalog)&&JSON.stringify(actor)===ownedSnapshot,'No input or catalog writes');
 stats.textContent='PASS '+presented+' flow assertions · synthetic inputs';
 console.info(stats.textContent);
}
flow().catch(e=>{stats.textContent='FAIL '+e.message;console.error(e.stack);});
