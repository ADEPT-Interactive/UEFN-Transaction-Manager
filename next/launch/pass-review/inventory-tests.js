// Frontend-only fixtures for the isolated patch. No UTM instance, engine or transaction.
const browser=typeof document.querySelector==='function';
if(!browser)globalThis.requestAnimationFrame=()=>{};
let casePage=false, testRun=null, matrixPane='all', pendingReplay=null;
page='bench';matrixOpen=true;
let tests=0;
function check(ok,why){if(!ok)throw Error(why);tests++;}
function sample(id,stock,granted,reasons=[],options={}){
  const scenario={age:18,platform:'Windows',country:'CA',delivery:'direct',offerId:id,outcome:'success'};
  if(stock)scenario.inventory=stock;
  const capacity=options.capacity===true;
  const blocked=!!reasons.length;
  return {offerId:id,scenario,case:capacity?'capacity':'success',granted,reasons,
          checkMatched:true,exercised:capacity||!blocked,passed:capacity||!blocked,state:blocked?'blocked':'completed'};
}
function stockCases(id,inventory=null){
  return [sample(id,inventory,inventory?0:1,inventory?['already_owned']:[]),
          sample(id,{expedition_pass:1},0,['already_owned'],{capacity:true})];
}
const pass=stockCases('expedition_pass');
const owner=stockCases('weekend',{expedition_pass:1});
const multi=[sample('base_camp',{trail_crate:8},2),
             sample('base_camp',{north_compass:1,trail_crate:10},0,['already_owned','at_capacity'],{capacity:true})];
const failure=[sample('trail_crate',{trail_crate:9},1),
               sample('trail_crate',{trail_crate:10},1,[],{capacity:true})];
failure[1].passed=failure[1].checkMatched=false;
const unrelated=sample('weekend',null,1);
const canceled={...pass[0],case:'cancel',scenario:{...pass[0].scenario,outcome:'cancel'},granted:0,state:'not_completed'};
function art(){return '';}
function tracePanel(){return '';}
function labCall(op,scenario,fn){
  check(op==='simulate','Only the existing simulation path may be used');
  pendingReplay=()=>fn({id:scenario.offerId});
}
function labRefresh(){
  if(!browser)return;
  const root=$('#exercise');
  root.innerHTML=matrixReplay?matrixDetail():matrixGrid(matrixSelection());
}
function requestCase(i){
  matrixAction('matrixPlay',String(i));
  const reply=pendingReplay;
  pendingReplay=null;
  reply();
}
function format(pair,mode='success'){return inventoryCompare(inventoryPair(pair,pair.find(t=>t.case===mode)),mode);}
function assertions(){
  const start=JSON.stringify(state),snapshot=JSON.stringify([pass,owner,multi]);
  const mixed=[unrelated,pass[1],canceled,pass[0]];
  const pair=inventoryPair(mixed,pass[0]);
  check(pair.buy.index===3&&pair.full.index===1,'Resolve indices in the underlying run');
  check(pair.items[0].name==='Expedition Pass'&&pair.items[0].start===0&&pair.items[0].max===1,'Absent inventory is zero');
  const markup=inventoryCompare(pair,'success');
  check(markup.includes('0 of 1 held')&&markup.includes('1 of 1 held'),'Each result shows its own inventory');
  check(markup.includes('1 granted')&&markup.includes('0 granted')&&markup.includes('Already owned'),'Keep both grants and reasons');
  check(markup.includes('data-k="3"')&&markup.includes('data-k="1"')&&!markup.includes('data-k="0"'),'Never cross offers');
  check((markup.match(/aria-pressed="true"/g)||[]).length===1,'One active replay');
  check((markup.match(/aria-label="[^"]+granted[^"]+"/g)||[]).length===2,'Both controls describe the outcome');
  check(format(owner).includes('same inventory')&&format(owner).includes('Expedition Pass'),'Alternate uses its owner');
  check(format(owner).includes('Blocked')&&format(owner).includes('Passed'),'Passed guard is distinct from a blocked Buy');
  check(format(multi).includes('Northstar Compass')&&format(multi).includes('Trail Supply Crate')
        &&format(multi).includes('<td>8</td><td>10</td>')&&!format(multi).includes(' of 11 held'),'Bundle shows separate counts');
  check(format(failure).includes('check failed')&&format(failure).includes('Failed'),'A failed guard cannot look successful');
  const restricted=clone(pass);
  Object.assign(restricted[0],{reasons:['country_blocked'],state:'blocked',passed:false,exercised:false,granted:0});
  check(format(restricted).includes('Unavailable in this region')&&format(restricted).includes('Another rule'),
        'Preserve the actual restriction without attributing every block to inventory');
  const label=rows[0].name;
  rows[0].name='<img src=x onerror=alert(1)>';
  check(!format(pass).includes('<img')&&format(pass).includes('&lt;img'),'Escape catalog names');
  rows[0].name=label;
  check(inventoryPair(mixed,canceled)===null,'A canceled prompt is not an owner');
  check(inventoryPair([pass[0],owner[1]],pass[0])===null,'No pairing by shared inventory alone');
  check(inventoryPair([pass[0],...pass],pass[1])===null,'Reject duplicates');
  for(const change of [
    c=>{delete c.scenario.inventory;}, c=>c.scenario.inventory.expedition_pass=2,
    c=>c.scenario.inventory.expedition_pass='1',c=>c.scenario.inventory={retired:1},
    c=>c.scenario.offerId='weekend',c=>c.scenario.country='US',c=>c.scenario.delivery='store',
    c=>c.scenario.prices={expedition_pass:850},c=>c.scenario.outcome='cancel',
    c=>c.granted=-1,c=>c.reasons=null
  ]){
    const invalid=clone(pass);change(invalid[1]);
    check(!format(invalid),'Do not present incomparable results as a pair');
  }
  const stale=clone(pass);stale[0].scenario.inventory={expedition_pass:2};
  check(!format(stale),'Refuse out-of-bounds holdings');
  const guarded=clone(pass);guarded[1].scenario.inventory=null;
  check(!format(guarded),'Reject a missing maximum');
  matrixPane='held';matrixOpen=true;
  testRun={cases:[...stockCases('expedition_pass',{expedition_pass:1}),...owner]};
  requestCase(2);
  check(matrixDetail().includes('same inventory')&&matrixReplay.origin===2,'Open the second blocked listing');
  check(matrixDetail().includes('>Buy attempt</h2>')&&!matrixDetail().includes('>Successful purchase</h2>'),
        'A blocked Buy is an attempt, never an advertised success');
  check(matrixDetail().includes('Already owned. This case could not run.')&&matrixDetail().includes('Shared item · Expedition Pass'),
        'Explain why the Weekend Pass is blocked');
  requestCase(3);
  check(matrixCursor===3&&matrixReplay.origin===2,'Capacity can be outside the filter');
  matrixAction('matrixBack');
  check(!matrixReplay&&matrixCursor===2&&matrixPane==='held','Restore original filtered cell');
  const grid=matrixGrid(matrixSelection());
  check(grid.includes('data-k="2" tabindex="0"')&&(grid.match(/tabindex="0"/g)||[]).length===1,'One roving grid tab stop');
  check(grid.includes('Weekend Pass · Buy attempt · Blocked · Already owned · 0 granted'),'Expose the reason to keyboard users');
  testRun={cases:mixed};matrixPane='all';
  requestCase(1);
  const detail=matrixDetail();
  check((detail.match(/data-do="matrixPlay"/g)||[]).length===3&&!detail.includes('data-k="0"'),'No duplicate replay buttons');
  check(detail.includes('aria-describedby="invHint"')&&detail.includes('id="invHint"'),'Replay title points at its explanation');
  matrixAction('matrixPlay','3');
  testRun={cases:[...owner]};matrixReplay=null;
  pendingReplay();
  check(matrixReplay===null,'A reply from a replaced run must not reopen a comparison');
  check(JSON.stringify(state)===start&&JSON.stringify([pass,owner,multi])===snapshot,'No catalog or player changes');
  if(!browser)console.log('PASS',tests,'renderer assertions on synthetic data');
}
assertions();
if(browser){
  function loadSample(cases,selected=0){
    matrixPane='all';testRun={cases};matrixReplay=null;requestCase(selected);labRefresh();
  }
  const samples=[pass,owner,multi,failure];
  const host=$('#exercise');
  $('#picker').addEventListener('change',e=>loadSample(samples[Number(e.target.value)]));
  host.addEventListener('click',e=>{
    const b=e.target.closest('button[data-do]');
    if(!b)return;
    if(b.dataset.do==='matrixPlay'){requestCase(b.dataset.k);labRefresh();}
    else if(b.dataset.do==='matrixBack')matrixAction('matrixBack');
  });
  $('#tone').onclick=()=>document.documentElement.dataset.theme=document.documentElement.dataset.theme==='light'?'dark':'light';
  $('#stats').textContent=tests+' offline assertions passed';
  loadSample(pass);
}
