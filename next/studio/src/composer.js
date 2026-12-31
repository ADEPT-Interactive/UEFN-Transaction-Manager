// Same versioned defaults as the CLI and both MCP transports. Only the
// template key and creator-supplied fields go back to the Rust core.
const offerTemplates=/*OFFER_TEMPLATES*/[];
function offerComposer(){
 const parents=rows.filter(r=>!r.items&&!r.parent);
 const starters=[{key:'blank',title:'Blank offer',summary:'Choose who can own this offer. Fine-tune the details in the inspector.'},...offerTemplates];
 const illustrations={durable:'Badge',consumable:'Crystal',timed:'Compass',random:'Crate',access:'Pass'};
 const defaultIcon=state.catalog.generatedModuleConfiguration.assetFolderName+'.UTM_PlaceholderIcon';
 const choices=starters.map((s,i)=>`<label class="startOption">
   <input type="radio" name="baseOffer" value="${esc(s.key)}" ${i?'':'checked'}>
   ${i?art({verseKey:'',iconTexture:'',id:null,name:illustrations[s.key]}):`<span class="startBlank">${icon('plus',19)}</span>`}
   <span>${esc(s.title)}</span>${icon('check',16)}
 </label>`).join('');
 const types=[['durable','Durable · owned once'],['consumable','Consumable · stackable']];
 if(parents.length)types.push(['alternate','Alternate · share an entitlement']);
 const initial=parents.find(r=>r.id===chosen)?.id||selected()?.parent||parents[0]?.id;
 let previous='blank',manualPrice=false;
 const selection=()=>starters.find(x=>x.key===$('#prompt input[name=baseOffer]:checked').value);
 const submit=()=>{
    const starter=selection(),template=starter.key;
    const form=$('#prompt');
    for(const el of form.querySelectorAll('input:not([disabled]),textarea:not([disabled])')){
      if(!el.reportValidity())return;
      if(el.required&&!el.value.trim()){el.focus();showError('Complete the highlighted field.');return;}
    }
    const name=$('#newName').value.trim(),price=$('#newPrice').valueAsNumber;
    const icon=$('#i_newIcon').value.trim(),listed=$('#i_newListed').checked;
    const kind=$('#i_kind').value, requestData={template,name,priceVBucks:price,iconTexture:icon};
    if(template==='timed')requestData.durationDescription=$('#i_newDuration').value.trim();
    if(template==='random')requestData.paidRandomItemOdds=$('#i_newOdds').value.trim();
    const args=starter.offer?{kind:'template',templateRequest:requestData,listed}:
        {kind,id:kind==='alternate'?$('#i_firstItem').value:'',name,price,icon,listed};
    request('create',args,()=>{page='offers';section='Details';inspected=true;});
 };
 promptBox('New offer',`<div class="offerBuilder">
    <fieldset class="starts"><legend>Starting point</legend>${choices}</fieldset>
    <div class="starterFields">
      <div class="starterInfo" aria-live="polite" aria-atomic="true"></div>
      ${field('Name','newName','',{id:'newName',placeholder:'Player-facing name',extra:'autofocus required maxlength="100"'})}
      <div class="starterPair">${selectField('Ownership','kind',types,'durable')}${priceField(500,'newPrice')}</div>
      ${selectField('Parent entitlement','firstItem',parents.map(p=>[p.id,p.name]),initial)}
      ${field('Duration shown to players','newDuration','',{placeholder:'When does access start and end?',extra:'required'})}
      ${field('Odds shown to players','newOdds','',{placeholder:'List every outcome and its actual chance',extra:'required'})}
      ${field('Texture reference','newIcon','',{placeholder:'Optional · suggested from name'})}
      ${toggle('Show in All Offers','newListed',true)}
    </div>
 </div>`,'Create offer',submit);
 $('#prompt').classList.add('offerDialog');
 $('#prompt .dialogFoot').prepend($('#i_newListed').closest('.toggle'));
 function visible(key,value){
    const el=$('#i_'+key);
    el.disabled=!value;
    el.closest('.field').hidden=!value;
 }
 function update(){
    const starter=selection(),{key,offer}=starter;
    const blank=!offer,kind=$('#i_kind').value;
    clearError();
    visible('firstItem',blank&&kind==='alternate');
    visible('newDuration',key==='timed');
    visible('newOdds',key==='random');
    visible('kind',blank);
    $('.starterPair').classList.toggle('templatePrice',!blank);
    if(key!==previous&&!manualPrice)$('#newPrice').value=offer?.priceVBucks??500;
    previous=key;
    $('#newName').placeholder=blank?'Player-facing name':'For example, '+starter.example;
    $('#i_newIcon').placeholder=blank?'Optional · suggested from name':defaultIcon;
    const blurb=blank?(kind==='alternate'?'Sell the same entitlement under a different name or price. The underlying ownership is shared.':
      kind==='durable'?'One per player. Ownership persists when a player returns.':'A repeatable offer with a starting limit of ten. Your game handles consumption.'):starter.summary;
    $('.starterInfo').innerHTML=`<b>${blank?'Custom offer':esc(starter.title)}</b><p>${esc(blurb)}</p>
    ${blank?'':`<div class="starterMeta">${icon('route',15)} ${offer.itemType==='durable'?'Durable':'Consumable'} · Max ${offer.maxCount} · Offer and success triggers</div>`}`;
 }
 $('#newPrice').oninput=()=>{manualPrice=true;};
 $('#i_kind').onchange=update;
 $('#prompt .starts').onchange=update;
 update();
}
