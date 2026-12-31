const ruleText={
 required_or_too_long:'Enter a name or description within its character limit.',
 price_bounds_and_step:'Use 50 to 5,000 V-Bucks in steps of 50.',
 texture_expression:'Enter a Verse texture such as EntitlementIcons.Pass.',
 paid_random_odds_required:'Disclose the odds for every possible result.',
 random_item_odds_unused:'Odds remain on an item with paid randomness switched off.',
 restriction_duplicate:'Remove duplicate purchase restrictions.',
 invalid_reference_quantity_cycle_or_depth:'Check for missing items, duplicates, circular references and invalid quantities.',
 invalid_duplicate_or_retired:'The Verse key is invalid, used twice or retired. Recover the last known good source.',
 invalid_membership:'One or more storefront entries are missing or duplicated.',
 max_distinct_entitlements:'Use no more than 100 distinct entitlements.',
 invalid_fill_to_max:'Fill to max requires one entitlement with base quantity one and no runtime price.',
 invalid_type_or_count:'Durables allow one. Consumables allow 1 to 10,000,000.',
 country_code:'Use two-letter country codes.',platform_family:'Use a supported platform family.'
};

Object.assign(ruleText,{
 entitlements_min:'Add an entitlement to generate a working purchase flow. Empty files contain only a device scaffold.',
 duration_disclosure:'Describe how long this benefit lasts. The description mentions a time limit.',
 prize_wheel_restriction:'Remove any offer that influences a prize wheel, including indirect benefits.',
 bundle_cycle_or_depth:'Remove a circular reference or reduce nesting to five bundle levels.',
 bundle_effective_quantity_overflow:'Reduce the quantity on a nested branch. The combined count exceeds the exact integer range.',
 dynamic_bundle_storefront_unsupported:'A fixed storefront cannot supply runtime values. Remove this bundle from the storefront or change it to fixed values.',
 offer_display_entries_min:'This storefront has no items to show. Add offers or check whether it is still needed.',
 all_offers_empty:'All Offers has no items to show. Add a primary offer, alternate or fixed bundle.',
 language_review_skipped:'This field is too long for the local vocabulary check. Shorten it and review again.',
 config_identifier:'Use a valid Verse name for the generated module.',
 config_identifier_unique:'Choose distinct module and device names.',
 invalid_stem:'An issued symbol is invalid. Review the original file before migrating it.',
 inherited_identity:'Some public names are inherited from this older listing. Confirm its Verse references before adopting an identity.',
 boolean_required:'Check this setting. A true or false value is required.',
 invalid_price_behavior:'Choose fixed pricing or set a runtime price.',
 durable_not_consumable:'A durable item cannot be consumed automatically.',
 minimum_purchase_age:'Minimum age must be a nonnegative whole number.',
 required_unique:'This stable ID is missing or duplicated. Restore a verified copy before editing.',
 invalid_restrictions:'Restore a valid list of countries and platforms.',
 reserved_or_duplicate_public_symbol:'This public name is already in use. Check existing integrations before restoring a backup.',
});
const fieldNames={
 priceVBucks:'Price',name:'Name',iconTexture:'Texture',shortDescription:'Short description',description:'Description',
 durationDescription:'Duration',flags:'Disclosures','flags.paidRandomItemOdds':'Odds',allOffers:'Membership',
 items:'Contents',maxCount:'Maximum held',publicIdentity:'Public identity',entries:'Membership',verseKey:'Verse key',
 offerRestrictions:'Restrictions',restrictions:'Restrictions',entitlements:'Entitlements',dynamicOffer:'Runtime price',
 generateTriggerBinding:'Device binding',itemType:'Ownership',triggers:'Device bindings',id:'Stable ID'
};
let checkFilter='all',lintTimer=0,lintSeq=-1,lintValue=null,lintId=null,returnToChecks=false;
function resetChecks(){
 clearTimeout(lintTimer);lintSeq=-1;lintValue=null;lintId=null;checkFilter='all';
}
function issueSubject(x){
 return rows.find(r=>r.id===x.id)?.name || focused().find(g=>g.id===x.id)?.name ||
    (x.field==='allOffers'?'All Offers':x.id==='config'?'Generator':x.id||'Catalog');
}
function checkMessage(x){
 const owner=id=>rows.find(r=>r.id===id)?.name||id;
 switch(x.rule){
    case 'bundle_effective_quantity':return `${owner(x.entitlementId)} totals ${x.actual} across all branches. Maximum held is ${x.limit}.`;
    case 'generated_description_length':return `The final text is ${x.actual} characters with disclosures. Remove ${x.actual-x.limit} to fit the ${x.limit}-character limit.`;
    case 'generated_symbol_unique':case 'public_identity_unique':return `“${x.symbol}” is also used by ${owner(x.previousOwner)}. Keep issued Verse names intact and check your backup.`;
    case 'restricted_monetization_term':return `Review “${x.term}” in player-facing text. Check that the item is eligible for in-island sale.`;
    case 'dynamic_bundle_storefront_unsupported':return `${owner(x.bundleId)} needs runtime inputs. Use a direct purchase or remove it from this storefront.`;
 }
 if(x.label&&x.guidance)return `Review ${x.label}. ${x.guidance[0].toUpperCase()+x.guidance.slice(1)}.`;
 return ruleText[x.rule]||String(x.rule).replaceAll('_',' ');
}
function issueSection(key){
 if(key==='items'||key==='dynamicRemaining')return 'Contents';
 if(/flags|maxCount|estrictions|autoConsume|itemType/.test(key))return 'Rules';
 if(/^(publicIdentity|verseKey|id|triggers|alternateOffers)/.test(key))return 'Verse';
 return 'Details';
}
function controlFor(x){
 let field=x.field;
 if(field==='offerRestrictions'||field==='restrictions'){
    field+='.'+({minimum_purchase_age:'minimumPurchaseAge',platform_family:'blockedPlatformFamilies'}[x.rule]||'blockedCountryCodes');
 }
 if(field==='maxCount'&&buffer?.itemType==='durable')field='itemType';
 const form=$('#offerForm');
 if(!form)return null;
 const fields=[...form.querySelectorAll('[data-field]')];
 return fields.find(f=>f.dataset.field===field&&!f.disabled)||fields.find(f=>f.dataset.field.startsWith(field+'.')&&!f.disabled);
}
function focusProblem(x){
 const el=controlFor(x)||$('#offerForm [data-do="addMember"]')||$('.tabs [aria-pressed="true"]');
 el?.focus({preventScroll:true});
 const panel=$('.inspectBody');
 if(!panel||!el)return;
 const box=panel.getBoundingClientRect(),control=el.getBoundingClientRect();
 if(control.bottom+16>box.bottom||control.top<box.top)el.scrollIntoView({block:'center'});
 else panel.scrollTop=0;
}
function scheduleLint(){
 if(isReview()||!pending||!selected()||!buffer||page==='stores')return;
 clearTimeout(lintTimer);lintSeq=-1;
 const id=chosen,revision=state.revision;
 lintTimer=setTimeout(()=>{
    if(!pending||!buffer||buffer.id!==id||!$('#offerForm')||revision!==state.revision||conflict)return;
    lintId=id;lintSeq=seq+1;post('lint',{id,fields:editedFields()});
 },225);
}
function receiveLint({seq:serial,value}){
 if(serial!==lintSeq||!pending||chosen!==lintId||!value)return;
 lintValue=value;paintInspectorChecks();
}
function inspectorReport(){return pending&&lintId===chosen&&lintValue||state.validation;}
function paintInspectorChecks(){
 const area=$('#rowCheck');
 if(!area||!buffer)return;
 const v=inspectorReport();
 const fields=$$('#offerForm [data-field]');
 for(const input of fields)if(input.dataset.reviewed){
    input.removeAttribute('aria-invalid');input.removeAttribute('aria-describedby');delete input.dataset.reviewed;
 }
 const issues=v.issues.filter(x=>x.id===chosen),reviews=v.warnings.filter(x=>x.id===chosen);
 const visible=[...issues,...reviews].filter(x=>issueSection(x.field)===section);
 const active=visible.find(x=>controlFor(x)===document.activeElement)||visible[0],critical=issues.includes(active);
 area.hidden=!active;
 area.classList.toggle('advisory',!critical);
 area.innerHTML=active?`${icon(critical?'warning':'info',16)}<div><strong>${esc(fieldNames[active.field]||active.field)}${visible.length>1?' · +'+(visible.length-1)+' more':''}</strong><p>${esc(checkMessage(active))}</p></div>`:'';
 if(active){
   const field=controlFor(active);
   if(field){
       field.dataset.reviewed='true';field.setAttribute('aria-describedby','rowCheck');
       if(critical)field.setAttribute('aria-invalid','true');
   }
 }
 for(const tab of $$('.tabs [data-do="section"]')){
    const n=issues.filter(x=>issueSection(x.field)===tab.dataset.k).length;
    const warn=reviews.some(x=>issueSection(x.field)===tab.dataset.k);
    tab.classList.toggle('hasIssue',n>0);tab.classList.toggle('hasReview',!n&&warn);
    tab.setAttribute('aria-label',tab.dataset.k+(n?`, ${n} blocking`:warn?', review suggested':''));
 }
 const output=$('#copyBudget'),n=v.generatedLengths?.[chosen];
 if(output&&Number.isFinite(n)){
   const extra=n-[...String(buffer.description||'')].length;
   output.hidden=!(extra>0||n>450);
   output.classList.toggle('over',n>500);
   output.innerHTML=`<meter min="0" max="500" value="${Math.min(n,500)}" aria-label="Final description length"></meter>
      <span>${n} / 500 generated${extra>0?' · '+extra+' for disclosures':''}</span>`;
 }
}
function problemAction(x){
 const where=`data-field="${esc(x.field)}" data-rule="${esc(x.rule)}"`;
 if(x.rule==='required_unique')return state.managed?btn('navigate','Recovery','history','small','history'):'';
 if(rows.some(r=>r.id===x.id))return btn('fix','Inspect','right','small',x.id,where);
 if(x.field==='allOffers'||focused().some(g=>g.id===x.id))return btn('fixStore','Inspect','right','small',x.id||'',where);
 if(x.rule==='entitlements_min'&&!isReview())return btn('navigate','Offers','right','small','offers');
 if(x.id==='config'||x.rule.startsWith('config_'))return btn('navigate','Settings','right','small','settings');
 return '';
}
const problemList=()=>[...state.validation.issues.map(x=>({...x,blocking:true})),...state.validation.warnings];
function checksPage(){
 const {issues,warnings}=state.validation;
 const all=problemList(),reviewed=warnings.filter(x=>x.reviewed).length,unread=warnings.length-reviewed;
 const active=all.filter(x=>checkFilter==='reviewed'?x.reviewed:!x.reviewed&&(checkFilter==='all'||(checkFilter==='errors'?x.blocking:!x.blocking)));
 const ids=new Set(rows.map(r=>r.id)),affected=new Set(issues.filter(x=>ids.has(x.id)).map(x=>x.id)).size;
 const ok=!issues.length;
 const segments=`<div class="reviewSummary ${ok?'ready':''}">
  <div class="seal">${icon(ok?'done':'shield',31)}</div><div class="grow"><h2>${ok?'Catalog checks passed':issues.length===1?'One issue needs a fix':issues.length+' issues need a fix'}</h2>
  <p>${esc(ok?unread?'Review the suggestions below before testing in the editor.':reviewed?'All suggestions reviewed. Changes to a flagged field reopen its review.':'Names, prices, limits and references passed local checks.':affected?'Inspect a field to fix it. Each applied repair can be undone.':'Open the highlighted area to resolve the blocking issue.')}</p></div>
  <div class="reviewStat"><b>${rows.length-affected}<i> / ${rows.length}</i></b><span>Listings without errors</span></div></div>`;
 const actions=`<div class="checkTabs" role="group" aria-label="Filter findings">${[['all',reviewed?'Open':'All',all.length-reviewed],['errors','Errors',issues.length],['advice','For review',unread],...reviewed?[['reviewed','Reviewed',reviewed]]:[]].map(([id,text,n])=>`<button type="button" data-do="checkFilter" data-k="${id}" aria-pressed="${checkFilter===id}">${text} ${count(n)}</button>`).join('')}</div>`;
 const findings=active.map(x=>{
    const row=rows.find(r=>r.id===x.id);
    const label=fieldNames[x.field]||x.field;
    return `<li class="checkLine ${x.blocking?'blocking':'advisory'}">
      <div class="checkThumb">${row?art(row):`<span class="miniIcon">${icon(x.field==='allOffers'||focused().some(g=>g.id===x.id)?'store':'shield',20)}</span>`}</div>
      <div class="grow"><div class="checkHead"><b>${esc(issueSubject(x))}</b><span>${esc(label)}</span></div>
       <p>${esc(checkMessage(x))}</p>
       <small>${icon(x.blocking?'warning':'info',13)} ${x.blocking?'Error':x.reviewed?'Reviewed':'Review'} <span>${esc(x.rule)}</span></small></div>
      <div class="checkActions">${problemAction(x)}${x.blocking||isReview()||state.projectOptions.error?'':btn(x.reviewed?'unmarkWarning':'markWarning',x.reviewed?'Reopen':'Reviewed',x.reviewed?'undo':'done','quiet small',x.reviewKey,`aria-label="${x.reviewed?'Reopen':'Mark reviewed'} · ${esc(issueSubject(x))} · ${esc(label)}"`)}</div></li>`;
 }).join('');
 const report=all.length?`<section class="panel findingsPanel">
  <div class="line spread wrap">${actions}${btn('copyChecks','Copy report','copy','quiet')}</div>
  <ul class="findings">${findings||'<li class="emptyReview">No findings in this filter.</li>'}</ul>
  ${warnings.length?`<p class="reviewNote">${state.projectOptions.saved?'Review marks are saved on this device for this catalog.':'Review marks last for this session.'} Copied reports include every finding. Only Epic can determine approval.</p>`:''}
  </section>`:'';
 const refs=assetReport?.references||[];
 const assets=assetReport?refs.map(v=>{
    const row=rows.find(r=>r.iconTexture===v.expression);
    return dataLine(v.present?'done':'warning',v.expression,v.packagePath,
      !v.present&&row?btn('fix','Inspect','right','small',row.id,'data-field="iconTexture"'):badge(v.present?'Present':'Missing',v.present?'green':'gold'),v.present?'teal':'gold');
 }).join('')||'<p>No icon references in this catalog.</p>':'';
 return pageLayout('Validation','Review the current draft and jump to the fields that need attention.',
    segments+report+
    block('Icon packages',assets,'File checks find missing packages. The editor verifies texture types during adoption and the first project write.',
       state.managed?btn('inspect',assetReport?'Check again':'Check files','image','small'):btn('open','Open project','folder','small'))+
    block('Generated source',dataLine('code','Review Verse','Inspect device bindings, public paths and runtime options.',ok?btn('navigate','Review','right','small','verse'):badge('Resolve errors','red'))),
    btn('navigate','Economy audit','audit','secondary','audit'),'checksPage');
}
function checkAction(action,key,el){
 switch(action){
    case 'checkFilter':checkFilter=key;render();$$('[data-do="checkFilter"]').find(x=>x.dataset.k===key)?.focus();break;
    case 'markWarning':case 'unmarkWarning':{
       const enabled=action==='markWarning';
       const index=$$('.checkActions button[data-k]').indexOf(el);
       request('reviewWarning',{key,enabled},()=>{
          if(!enabled&&!state.validation.warnings.some(x=>x.reviewed))checkFilter='advice';
          if(enabled&&checkFilter==='advice'&&!state.validation.warnings.some(x=>!x.reviewed))checkFilter='reviewed';
          toast(enabled?'Marked reviewed · Included in reports':'Suggestion reopened');
          requestAnimationFrame(()=>($$('.checkActions button[data-k]')[Math.max(0,index)]||$('.checkTabs [aria-pressed=true]'))?.focus({preventScroll:true}));
       });break;
    }
    case 'copyChecks':{
        const lines=problemList().map(x=>`[${x.blocking?'Error':x.reviewed?'Reviewed':'Review'}] ${issueSubject(x)} · ${fieldNames[x.field]||x.field} (${x.rule})\n${checkMessage(x)}`);
        copyText('UTM · Local validation · '+state.revision+'\n\n'+lines.join('\n\n'));break;
    }
    case 'fix':{
        const r=rows.find(x=>x.id===key);
        if(!r)return true;
        const x={field:el.dataset.field||'name',rule:el.dataset.rule};
        returnToChecks=page==='checks';chosen=key;page=r.items?'bundles':'offers';inspected=true;filter='All';query='';buffer=null;
        section=issueSection(x.field);
        render();focusProblem(x);break;
    }
    case 'fixStore':
        storeId=key;currentStore=null;page='stores';returnToChecks=true;
        render();($('#i_storeName')||$('#storeEditor [data-do="addMember"]'))?.focus();break;
    case 'returnChecks':guard(()=>{returnToChecks=false;navigate('checks')});break;
    default:return false;
 }
 return true;
}

