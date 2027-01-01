const safeId=key=>'i_'+key.replaceAll('.','_');
function field(label,key,value='',options={}){
 const {id=safeId(key),limit,type='text',extra='',placeholder='',help='',rows=0}=options;
 const attrs=`id="${id}" data-field="${key}" placeholder="${esc(placeholder)}" autocomplete="off" ${extra}`;
 return `<label class="field" for="${id}"><span>${esc(label)} ${limit?`<small data-length="${key}">${[...String(value||'')].length} / ${limit}</small>`:''}</span>
 ${rows?`<textarea ${attrs} rows="${rows}">${esc(value)}</textarea>`:`<input type="${type}" ${attrs} value="${esc(value)}">`}${help?`<small class="help">${esc(help)}</small>`:''}</label>`;
}
const selectField=(label,key,values,value,extra='')=>`<label class="field"><span>${esc(label)}</span><select id="${safeId(key)}" data-field="${key}" ${extra}>${values.map(([id,title])=>`<option value="${esc(id)}" ${id===value?'selected':''}>${esc(title)}</option>`).join('')}</select></label>`;
function toggle(label,key,value,subtitle='',extra=''){
 return `<label class="toggle"><span><b>${esc(label)}</b>${subtitle?`<small>${esc(subtitle)}</small>`:''}</span><input id="${safeId(key)}" type="checkbox" data-field="${key}" role="switch" ${value?'checked':''} ${extra}></label>`;
}
function priceField(price,prefix='price'){
 return `<div class="field"><label for="${prefix}">Price <small>V-Bucks</small></label><div class="stepper">${buck}<input type="number" id="${prefix}" data-field="priceVBucks" min="50" max="5000" step="50" value="${esc(price)}" required>${tool('adjust','Decrease by 50','minus',prefix+'-')}${tool('adjust','Increase by 50','plus',prefix+'+')}</div></div>`;
}
function runtimeBundle(r){
 return !!(r?.items&&(r.dynamicOffer?.priceBehavior==='runtime'||r.dynamicRemaining||r.items.some(x=>x.quantityBehavior)));
}
function fixedStores(r){
 return [{id:'',name:'All Offers',entries:state.catalog.storefrontMembership?.allOffers||[]},...focused()]
       .filter(g=>g.entries?.some(e=>matches(e,r)));
}
function details(row){
 return `${field('Offer name','name',row.name,{limit:50,id:'offerName',extra:'required'})}
 <div class="pair">${priceField(row.priceVBucks)}${selectField('Pricing','dynamicOffer',[['fixed','Fixed price'],['runtime','Runtime']],row.dynamicOffer?.priceBehavior==='runtime'?'runtime':'fixed')}</div>
 ${field('Short description','shortDescription',row.shortDescription,{limit:100,extra:'required'})}
 ${field('Description','description',row.description,{limit:500,rows:3,extra:'required'})}
 <div id="copyBudget" class="copyBudget" hidden></div>
 ${runtimeBundle(row)?notice('Direct purchase only. A fixed storefront cannot supply runtime values.'):toggle('Show in All Offers','listed',row.listed,'Include in the main storefront.')}
 ${row.dynamicOffer?.priceBehavior==='runtime'?notice('Set the final price through the generated runtime options. The catalog price is the fallback.') :''}
 <div class="divider"></div>
 ${field('Duration','durationDescription',row.durationDescription,{placeholder:'Optional, e.g. One use'})}
 <div class="line spread"><h3>Texture</h3>${canTransfer()?btn('import','Adopt icon','image','small'):''}</div>
 ${isReview()?'':localArtActions(row)}
 ${field('Verse reference','iconTexture',row.iconTexture,{help:'Preview art is local. Check the actual package in Validation.'})}
 ${row.parent?notice('Shares ownership and limits with '+rows.find(r=>r.id===row.parent)?.name+'.'):''}`;
}
function rules(row){
 const primary=!row.parent&&!row.items;
 const flags=row.flags||{};
 const key=primary?'offerRestrictions':'restrictions',rules=row[key]||{};
 return `${primary?`<h3>Ownership</h3>
 ${selectField('Entitlement type','itemType',[['durable','Durable'],['consumable','Consumable']],row.itemType)}
 ${row.itemType==='consumable'?`${field('Maximum held','maxCount',row.maxCount,{type:'number',extra:'min="1" max="10000000" required'})}${toggle('Consume automatically','autoConsume',row.autoConsume)}`:notice('Players can own one copy of a durable entitlement.')}
 <div class="divider"></div><h3>Disclosures</h3>
 ${toggle('Paid area access','flags.paidArea',flags.paidArea)}
 ${toggle('Affects gameplay','flags.consequentialToGameplay',flags.consequentialToGameplay)}
 ${toggle('Paid random item','flags.paidRandomItem',flags.paidRandomItem)}
 ${flags.paidRandomItem||flags.paidRandomItemOdds?field('Odds disclosure','flags.paidRandomItemOdds',flags.paidRandomItemOdds,{rows:2,help:'List each possible result and its actual probability.'}):''}
 <div class="divider"></div>`:''}
 <h3>Purchase restrictions</h3>
 ${field('Minimum age',key+'.minimumPurchaseAge',rules.minimumPurchaseAge??'',{placeholder:'No minimum',type:'number',extra:'min="0" step="1"'})}
 ${field('Blocked countries',key+'.blockedCountryCodes',(Array.isArray(rules.blockedCountryCodes)?rules.blockedCountryCodes:[]).join(', '),{placeholder:'Two-letter country codes',help:'Separate codes with commas. Leave empty to allow all.'})}
 ${regionSummary(key,rules)}
 <fieldset class="platforms"><legend>Blocked platforms</legend>${state.platforms.map(name=>`<label><input type="checkbox" data-field="${key}.blockedPlatformFamilies" value="${name}" ${Array.isArray(rules.blockedPlatformFamilies)&&rules.blockedPlatformFamilies.includes(name)?'checked':''}>${name}</label>`).join('')}</fieldset>`;
}
function bindings(row){
 const triggers=row.triggers||{};
 const labels={generateButtonBinding:'Purchase button',generateTriggerBinding:'Purchase trigger',generateSuccessTriggerBinding:'Success trigger',generateOwnershipConfirmedTriggerBinding:'Ownership confirmed'};
 return `${!row.parent&&!row.items?`<h3>Device bindings</h3><p>Choose which connections appear on the generated Verse device.</p>${Object.entries(labels).map(([key,label])=>toggle(label,'triggers.'+key,triggers[key])).join('')}<div class="divider"></div>`:''}
 <div class="line spread"><h3>Verse identity</h3>${icon('lock',15)}</div>
 <p>Renaming an offer keeps these identifiers intact. Duplicates get new keys.</p>
 <dl>${Object.entries({ID:row.id,'Verse key':row.verseKey,...row.publicIdentity}).map(([k,v])=>`<dt>${esc(k)}</dt><dd>${esc(v)}</dd>`).join('')}</dl>
 ${!row.items&&!row.parent?`<div class="divider"></div><div class="line spread"><h3>Alternate offers</h3>${btn('alternate','Add','plus','small')}</div>
 ${row.alternateOffers?.length?row.alternateOffers.map(alt=>btn('select',alt.name,'branch','quiet',alt.id)).join(''):'<p>Create another price or set of purchase rules for this entitlement.</p>'}`:''}
 ${row.parent?btn('select','Open parent offer','branch','secondary',row.parent):''}`;
}
function members(entries,bundle=false,legacyFill=false){
 return `<div class="members">${entries.map((entry,n)=>{
    const row=fromRef(entry);
    const qty=entry.quantityBehavior||(legacyFill?'fill-to-max':'fixed');
    return `<div class="member">
      <div class="line">${row?art(row):icon('warning')}<div class="grow cut"><b class="cut">${esc(row?.name||'Missing offer')}</b><small>${esc(row?.kind)}</small></div>
        ${tool('moveUp','Move earlier','up',n,n===0?'disabled':'')}${tool('moveDown','Move later','down',n,n===entries.length-1?'disabled':'')}${tool('dropMember','Remove item','exit',n)}
      </div>
      ${bundle?`<div class="pair compact">${field('Quantity','items.'+n+'.quantity',entry.quantity,{type:'number',extra:`min="1" step="1" ${qty==='fill-to-max'?'disabled':''}`})}
      ${row?.items?'':selectField('Behavior','items.'+n+'.quantityBehavior',[['fixed','Fixed'],['runtime','Runtime'],['fill-to-max','Fill to max']],qty)}</div>`:''}
    </div>`;
 }).join('')}</div>`;
}
function contents(row){
 return `<div class="line spread"><h3>Bundle contents ${count(row.items.length)}</h3>${btn('addMember','Add item','plus','small')}</div>
 <p>Reorder items and choose how many copies players receive.</p>
 ${members(row.items,true,row.dynamicRemaining)}
 ${row.dynamicRemaining||row.items.some(x=>x.quantityBehavior==='fill-to-max')?notice('Fill to max grants the remaining quantity up to the player’s limit. Use a single entitlement and a fixed price.'):''}`;
}
function inspector(row){
 if(!buffer||buffer.id!==row.id)buffer={...clone(row),listed:listed(row)};
 const tabs=['Details',...(row.items?['Contents']:[]),'Rules','Verse'];
 if(!tabs.includes(section))section='Details';
 const body=({Details:details,Contents:contents,Rules:rules,Verse:bindings})[section](buffer);
 return `<aside id="inspector" aria-label="Offer inspector">
    <div class="inspectHead">
       <div class="line spread inspectorTitle"><button class="back" id="backToList" data-do="back">${icon('left',16)} Back</button><span>${row.items?'Bundle':'Offer'} inspector</span>
        <div class="line">${isReview()?'':tool('duplicate','Duplicate','copy')+tool('more','More actions','dots')}</div>
       </div>
       <div class="hero">${isReview()?art(row,true):`<button class="heroArt" aria-label="Manage artwork" data-do="artwork">${art(row,true)}<span>${icon('image',14)}</span></button>`}<div class="grow cut"><h2 class="cut" title="${esc(row.name)}">${esc(row.name)}</h2><div class="line">${badge(row.kind,row.kind)}<span class="cut mono">${esc(row.verseKey)}</span></div></div></div>
       <div class="tabs" aria-label="Inspector sections">${tabs.map(t=>`<button data-do="section" data-k="${t}" aria-pressed="${section===t}">${t}</button>`).join('')}</div>
    </div>
    <div class="inspectBody" data-scroll="inspect">
    ${returnToChecks?btn('returnChecks','Back to validation','left','quiet backCheck'):''}
    <div id="rowCheck" class="rowCheck" role="status" hidden></div><fieldset id="offerForm" ${isReview()?'disabled':''}>${body}</fieldset></div>
    <div id="inlineError" role="alert"></div>
    ${isReview()?notice('Read-only snapshot.'):`<div class="editorFoot"><small id="pendingMsg"></small>${btn('reset','Reset','','quiet','','id="reset"')}${btn('apply','Apply','check','primary','','id="apply" title="Apply changes · Ctrl+Enter"')}</div>`}
 </aside>`;
}
function redrawInspector(keep=false){
 const offset=$('.inspectBody').scrollTop, id=document.activeElement?.id;
 $('#inspector').outerHTML=inspector(selected());paintInspectorChecks();
 if(keep){$('.inspectBody').scrollTop=offset;document.getElementById(id)?.focus({preventScroll:true});}
 else $$('.tabs button').find(b=>b.dataset.k===section)?.focus({preventScroll:true});
 updateFooter();
}
function editInput(el){
 const key=el.dataset.field;
 if(!key)return;
 markPending();
 const previousError=$('#inlineError');
 if(previousError?.dataset.errorField===key){
   // Live validation owns the new value. Keep unrelated sync and conflict errors visible.
   previousError.replaceChildren();delete previousError.dataset.errorField;
 }
 let value=el.type==='checkbox'?el.checked:el.type==='number'?el.valueAsNumber:el.value;
 let parent=buffer;
 const path=key.split('.'),prop=path.pop();
 for(const k of path){if(!parent[k])parent[k]={};parent=parent[k];}
 if(prop==='blockedCountryCodes')value=value.toUpperCase().split(/[\s,]+/).filter(Boolean);
 if(prop==='blockedPlatformFamilies')value=$$('input[data-field$="blockedPlatformFamilies"]:checked').map(b=>b.value);
 if(prop==='minimumPurchaseAge'&&!el.value)delete parent[prop];
 else if(prop==='dynamicOffer')parent[prop]=value==='runtime'?{priceBehavior:'runtime'}:null;
 else if(prop==='quantityBehavior'){
   if(value==='fixed')delete parent[prop];else parent[prop]=value;
   if(value==='fill-to-max')parent.quantity=1;
   if(buffer.dynamicRemaining!=null)buffer.dynamicRemaining=null;
 }
 else if(prop==='durationDescription'&&!value)parent[prop]=null;
 else parent[prop]=value;
 if(prop==='blockedCountryCodes'&&$('#regionSummary')){
    $('#regionSummary').outerHTML=regionSummary(key.split('.')[0],parent);
 }
 if(key==='itemType'&&value==='durable'){buffer.autoConsume=false;buffer.maxCount=1;}
 const limit=$('[data-length="'+key+'"]');
 if(limit){
   const max=Number(limit.textContent.split('/').pop()),n=[...el.value].length;
   limit.textContent=n+' / '+max;limit.classList.toggle('invalid',n>max||!el.value.trim());
   el.setAttribute('aria-invalid',String(n>max||!el.value.trim()));
 }
 if(['quantityBehavior','dynamicOffer','itemType','paidRandomItem'].includes(prop))redrawInspector(true);
 scheduleLint();
}
function editedFields(){
 const original=selected(),fields={};
 for(const key of ['name','priceVBucks','shortDescription','description','durationDescription','iconTexture','flags','triggers','itemType','maxCount','autoConsume','restrictions','offerRestrictions','items','dynamicRemaining','dynamicOffer']){
    if(JSON.stringify(buffer[key])!==JSON.stringify(original[key])){
        const value=buffer[key];
        fields[key]=key.toLowerCase().includes('restrictions')&&value&&!value.minimumPurchaseAge&&!value.blockedCountryCodes?.length&&!value.blockedPlatformFamilies?.length&&value.minimumPurchaseAge!==0?null:value;
    }
 }
 return fields;
}
function applyEdit(){
 const fields=editedFields();
 const repair=!state.validation.draftValid;
 for(const [key,limit] of Object.entries({name:50,shortDescription:100,description:500})){
    if(repair&&!(key in fields))continue;
    if(!buffer[key]?.trim()||[...buffer[key]].length>limit){
       section='Details';redrawInspector();$('#offerForm [data-field="'+key+'"]')?.focus();showError('Use 1 to '+limit+' characters.',key);return;
    }
 }
 if((!repair||'priceVBucks' in fields)&&!(buffer.priceVBucks>=50&&buffer.priceVBucks<=5000&&buffer.priceVBucks%50===0)){
   section='Details';redrawInspector();$('#price').focus();showError('Set a price from 50 to 5,000 V-Bucks in steps of 50.','priceVBucks');return;
 }
 const direct=runtimeBundle(buffer),stores=direct?fixedStores(buffer):[];
 const apply=()=>request('apply',{id:chosen,fields,listed:direct?false:buffer.listed,directOnly:direct&&stores.length>0});
 if(stores.length){
    confirmBox('Switch to direct purchase?',`${buffer.name} needs runtime values. It will leave ${stores.map(s=>s.name).join(', ')}. The price, contents and storefront changes can be undone together.`,'Switch and apply',apply);
 }else apply();
}
function createPrompt(kind='durable'){
 if(kind==='durable'){offerComposer();return;}
 const dup=kind==='duplicate',bundle=kind==='bundle',group=kind==='focused',alt=kind==='alternate',row=selected();
 if((bundle||alt)&&!rows.length){toast('Create an entitlement first.');return;}
 const title=group?'New storefront':dup?'Duplicate '+row.name:bundle?'New bundle':alt?'Alternate offer':'New offer';
 const start=dup?[...row.name].slice(0,45).join('')+' copy':'';
 const options=rows.filter(r=>!alt||!r.items&&!r.parent).map(r=>[r.id,r.name+' · '+r.kind]);
 promptBox(title,`<div class="formStack">
 ${field('Name','newName',start,{id:'newName',placeholder:group?'Storefront name':'Player-facing name',extra:'autofocus required'})}
 ${dup?notice('The copy gets fresh Verse keys. The original and its existing storefronts stay intact.'):group?'<p>Choose and order the entries in the next step.</p>':`
 ${selectField(bundle?'First item':'Parent entitlement','firstItem',options,chosen)}
 ${priceField(500,'newPrice')}
 ${field('Texture reference','newIcon','',{placeholder:'Optional · suggested from name'})}`}
 ${group?'':toggle('Show in All Offers','newListed',!dup)}
 </div>`,dup?'Duplicate':'Create',()=>{
   const type=kind;
   const id=$('#i_firstItem')?.value||(type==='alternate'||dup?chosen:'');
   const args={kind:type,id,name:$('#newName').value,price:$('#newPrice')?.valueAsNumber??500,listed:$('#i_newListed')?.checked,icon:$('#i_newIcon')?.value||''};
   if(type==='alternate'&&!id){showError('Choose an existing entitlement first.');return;}
   request('create',args,()=>{
     if(group){page='stores';storeId=state.selection;}
     else {page=selected()?.items?'bundles':'offers';inspected=true;}
   });
 });
}
function memberAction(action,key){
 const store=page==='stores',entries=store?currentStore.entries:buffer.items;
 function update(){
    markPending();
    if(store)updateStoreView();else {redrawInspector(true);scheduleLint();}
 }
 if(action==='addMember'){
    const options=rows.filter(r=>(!store||!runtimeBundle(r))&&!entries.some(t=>matches(t,r)||(!store&&t.entitlementId&&t.entitlementId===refFor(r).entitlementId))&&(store||r.id!==chosen));
    if(!options.length){toast('No more eligible items.');return;}
    promptBox(store?'Add to storefront':'Add to bundle',selectField('Choose an offer','addition',options.map(r=>[r.id,r.name+' · '+r.kind]),options[0].id),'Add item',()=>{
       const item=refFor(rows.find(r=>r.id===$('#i_addition').value));
       if(!store)item.quantity=1;
       entries.push(item);hidePrompt();update();
    });
 }else{
    const i=Number(key);
    if(action==='dropMember')entries.splice(i,1);
    else {const j=i+(action==='moveUp'?-1:1);[entries[i],entries[j]]=[entries[j],entries[i]];}
    update();
 }
}
function inspectorAction(action,key){
 if(regionAction(action,key))return true;
 switch(action){
  case 'adjust':{
    const el=document.getElementById(key.slice(0,-1));if(!el)break;
    if(key.endsWith('+'))el.stepUp();else el.stepDown();
    el.dispatchEvent(new Event('input',{bubbles:true}));break;
  }
  case 'section':section=key;redrawInspector();break;
  case 'newOffer':case 'duplicate':case 'alternate':case 'newStore':
    guard(()=>createPrompt(action==='newOffer'?page==='bundles'?'bundle':'durable':action==='newStore'?'focused':action));break;
  case 'reset':discard(()=>{render();clearError();});break;
  case 'apply':if(pending&&!conflict)applyEdit();break;
  case 'more':
    guard(()=>promptBox('Offer actions',`<div class="choiceList">
    ${!selected().items?btn('alternate','Add alternate offer','branch','quiet'):''}
    ${btn('duplicate','Duplicate','copy','quiet')}
    ${btn('remove','Delete from draft','trash','quiet negative')}</div>`));break;
  case 'remove':{
    const row=selected();
    confirmBox('Delete '+row.name+'?',`This retires the Verse key ${row.verseKey}${row.alternateOffers?.length?' and its alternate keys':''}. Remove references in bundles and focused stores first. You can undo before syncing.`,'Delete',()=>request('remove',{id:row.id}),true);
    break;
  }
  case 'import':guard(()=>promptBox('Adopt a project texture',`<div class="formStack"><p>Copy the object path of a Texture2D in the open project. UTM checks the editor and creates the managed texture without replacing an existing destination.</p>${field('Object path','path','',{placeholder:'/Island/Folder/Texture.Texture'})}${notice('Import changes Content immediately. Undo reverses the draft reference only.','warn')}</div>`,'Import texture',()=>request('import',{id:chosen,asset:$('#i_path').value})));break;
  case 'addMember':case 'moveUp':case 'moveDown':case 'dropMember':memberAction(action,key);break;
  default:return false;
 }
 return true;
}
