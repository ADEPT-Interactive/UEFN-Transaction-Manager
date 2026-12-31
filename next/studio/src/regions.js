// ISO codes come from the exact same table as Rust validation and the simulator.
let regional=null,regionList=null;
function regions(){
 if(regionList)return regionList;
 let names;
 try{names=new Intl.DisplayNames(['en'],{type:'region'});}catch{}
 const list=state.countries.trim().split(/\s+/).map(code=>({code,name:names?.of(code)||code}));
 return regionList=list.sort((a,b)=>a.name.localeCompare(b.name,'en'));
}
function regionSummary(key,rules){
 const codes=Array.isArray(rules.blockedCountryCodes)?rules.blockedCountryCodes:[];
 const known=regions().filter(r=>codes.includes(r.code));
 const extras=Array.from(new Set(codes)).filter(c=>!known.some(r=>r.code===c));
 const names=known.map(r=>r.name).concat(extras);
 return `<div id="regionSummary" class="regionSummary">
   <div class="line spread wrap"><b>${names.length?names.length+' blocked':'No countries blocked'}</b>${btn('regions','Choose countries','world','secondary small',key)}</div>
   ${names.length?`<p>${esc(names.slice(0,4).join(', '))}${names.length>4?' and '+(names.length-4)+' more':''}</p>`:''}
   ${known.length?`<div class="regionTest">${btn('regionTest','Test in '+known[0].name,'eye','quiet small',known[0].code)}<small>Local preview</small></div>`:''}
 </div>`;
}
function regionText(value){
 return String(value).toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g,'').replace(/[^a-z0-9]+/g,'');
}
function renderRegions(focusCode){
 const r=regional;
 if(!r||!$('#regionQuery'))return;
 const query=regionText($('#regionQuery').value);
 const items=regions().filter(row=>(!r.selected||r.blocked.has(row.code))&&(!query||regionText(row.name).includes(query)||row.code.toLowerCase().includes(query)));
 items.sort((a,b)=>Number(b.code.toLowerCase()===query)-Number(a.code.toLowerCase()===query));
 const target=$('#regionList'),before=target.scrollTop;
 const initial=items.find(row=>row.code===focusCode)?.code||items[0]?.code;
 target.innerHTML=items.map(({code,name})=>{
   const pressed=r.blocked.has(code);
   return `<button class="regionOption" data-do="regionPick" data-k="${code}" aria-label="${esc(name)} (${code})" aria-pressed="${pressed}" tabindex="${code===initial?0:-1}">
     <b aria-hidden="true">${code}</b><span>${esc(name)}</span><i>${pressed?icon('check',16):''}</i></button>`;
 }).join('')||`<div class="regionNone">${r.selected&&!r.blocked.size?'No countries blocked. Choose All to add one.':'No matching countries. Try a two-letter code or a shorter name.'}</div>`;
 $('#regionInfo').textContent=items.length+' shown';
 $('#regionCount').textContent='Blocked · '+r.blocked.size;
 $('#regionClear').disabled=!r.blocked.size&&!r.extras.length;
 $('#regionUnknown').innerHTML=r.extras.length?notice('Unrecognized codes will stay in your draft until you remove them. '+r.extras.join(', '),'warn')+btn('regionRemoveUnknown','Remove unrecognized codes','','quiet small'):'';
 if(focusCode){
    target.scrollTop=before;
    const focus=target.querySelector('button[tabindex="0"]')||$('#regionQuery');
    focus.focus({preventScroll:true});focus.scrollIntoView({block:'nearest'});
 }else target.scrollTop=0;
}
function regionKey(e){
 if(!$('#regionQuery'))return false;
 const target=e.target,query=$('#regionQuery'),all=$$('#regionList .regionOption');
 if(target===query){
   if(e.key==='Enter'||e.key==='ArrowDown'){
      e.preventDefault();
      if(e.key==='Enter')all[0]?.click();
      else all[0]?.focus();
      return true;
   }
   return false;
 }
 if(!target.matches('.regionOption'))return false;
 const index=all.indexOf(target);
 const step=all.length>1&&all[1].offsetTop===all[0].offsetTop?2:1;
 const dest={ArrowUp:index-step,ArrowDown:index+step,ArrowRight:index+1,ArrowLeft:index-1,Home:0,End:all.length-1}[e.key];
 if(dest===undefined)return false;
 e.preventDefault();
 if(dest<0){query.focus();return true;}
 const button=all[Math.min(dest,all.length-1)];
 target.tabIndex=-1;button.tabIndex=0;button.focus();return true;
}
function showRegions(key){
 const input=document.getElementById(safeId(key+'.blockedCountryCodes'));
 if(!input||isReview()||!selected())return;
 const original=input.value,chosenId=chosen;
 const raw=original.toUpperCase().split(/[\s,]+/).filter(Boolean);
 const known=new Set(regions().map(r=>r.code));
 regional={blocked:new Set(raw.filter(c=>known.has(c))),extras:raw.filter(c=>!known.has(c)),selected:false};
 $('#prompt').classList.add('regionDialog');
 promptBox('Blocked countries',`<div class="regionTop"><p>Choose where this offer is unavailable. The settings apply to this purchase path.</p>
   <label class="regionSearch">${icon('search',18)}<input aria-label="Search countries by name or code" id="regionQuery" type="search" placeholder="Search by country or ISO code" autocomplete="off" autofocus></label>
   <div class="line spread wrap"><div class="pillBar">
    <button aria-pressed="true" data-do="regionFilter" data-k="all">All · ${regions().length}</button>
    <button aria-pressed="false" id="regionCount" data-do="regionFilter" data-k="blocked">Blocked</button></div>
    <span id="regionInfo" role="status"></span>${btn('regionClear','Clear all','','quiet small','','id="regionClear"')}
   </div><div id="regionUnknown"></div></div>
   <div id="regionList" role="group" aria-label="Countries and territories"></div>
   <small class="regionKeys">Use the arrow keys to move and Space to select. Apply in the inspector to update your draft.</small>`,
   'Use selection',()=>{
     if(conflict||chosenId!==chosen||!input.isConnected||input.value!==original){showError('The offer changed. Close this selection and check the current draft.');return;}
     const value=[...regional.blocked,...regional.extras].join(', ');
     hidePrompt();
     if(value!==original){
        input.value=value;
        input.dispatchEvent(new Event('input',{bubbles:true}));
        $('[data-do=regions]')?.focus({preventScroll:true});
     }
   });
 $('#regionQuery').oninput=()=>renderRegions();
 renderRegions();
}
function regionAction(action,key){
 switch(action){
   case 'regions':showRegions(key);break;
   case 'regionPick':{
     const r=regional.blocked;
     if(r.has(key))r.delete(key);else r.add(key);
     const search=document.activeElement?.id==='regionQuery';
     renderRegions(search?null:key);
     break;
   }
   case 'regionFilter':
     regional.selected=key==='blocked';
     $$('[data-do=regionFilter]').forEach(el=>el.setAttribute('aria-pressed',String(el.dataset.k===key)));
     renderRegions();break;
   case 'regionClear':regional.blocked.clear();regional.extras=[];renderRegions();$('#regionQuery').focus();break;
   case 'regionRemoveUnknown':regional.extras=[];renderRegions();$('#regionQuery').focus();break;
   case 'regionTest':
     if(conflict||pending){showError('Apply the restriction changes first. Store preview follows your applied draft.');break;}
     actor={...actor,country:key};resetMatrix(true);openDirect(chosen);break;
   default:return false;
 }
 return true;
}
