// Feature-gated. The production renderer has no test entry point or remote debugging port.
function sendResult(data){post('test',{data});}
async function runChecks(mode,pin){
 const wait=ms=>new Promise(resolve=>setTimeout(resolve,ms));
 const check=(ok,label)=>{if(!ok)throw new Error(label);};
 const snapshot=label=>({label,page,runtime:state?.runtime,pixelRatio:devicePixelRatio,prefs:state?.appearance,revision:state?.revision,active:document.activeElement.id,width:innerWidth,height:innerHeight,rows:rows.length,title:document.title,
   errors:[$('#alert'),$('#inlineError'),$('#promptError')].map(el=>el?.textContent||'').join(''),
   overflow:$$('main,section,aside,.toolbar,.offer,.editorFoot,.field,#offerForm,.pageBody,.pageHead,.line,.catalog,.tabs,.stepper,.dataLine,.dialogFoot,.panel,.columnNames,.labToolbar,.shelf,.shelfOptions,.shelfTile,.previewDetail,.benchColumns,.matrixTools,.matrixActions,.matrixListing,.matrixRow,.matrixGrid,.matrixNotes,.resultLink,.fixtureIntro,.matrixSplit,.graphNode,.graphControls,.auditTabs,.tracePanel,.reach,.matrixBody,.traceHeader,.finding,.routeLine,.devBox,.accessBox,.developerPage,.buildCounts,.accessMetrics,.pillBar,.guideBox,.configBlock,.exampleCall,.artReview,.imageAction,.imageOption,.imageChoices,.artRow,.artFacts,.islandCard,.reviewSummary,.checkLine,#navigator,.prefsGrid,.themeOption,.prefLine,.prefChoices,.buildCard,.verifiedLocation,.fileAction,#found,.finderFoot,.findBox,.watchOptions,.reviewStat,.copyBudget,.guideStatus,.guidePath,.guideLibrary,.guideDocument,.guideDocument article,.guideDialog .dialogBody,.regionOption,.regionSummary,.regionDialog .dialogBody,.offerDialog .dialogBody,.offerBuilder,.startOption,.starterFields,.starterInfo,.starterPair,.caseSplit,.caseValues,.caseTabs,.caseStat,.caseRow,.caseTotals,.caseFoot,.caseMetrics,#prompt .impactRows,#prompt .impactRow,#prompt .impactFilters,#prompt .impactDetail,.priceEdit,.choosePrice,.batchSearch,.caseTools,.testShelf,#caseDetail,.caseBrowser,.checkExpectations,.matrixRow,.matrixGrid,.matrixMetric,.matrixPicker,.pickModes,.pickItems,.pickReview,.pickMode,.fixtureIntro,.matrixSplit').filter(x=>x.scrollWidth>x.clientWidth+2).map(x=>[x.id||x.className,x.clientWidth,x.scrollWidth]).slice(0,10)});
 const idle=async()=>{
    for(let i=0;i<750&&job;i++)await wait(20);
    check(!job,'Timed out '+job?.op);
    await wait(40);
 };
 const click=async(selector)=>{
    const button=$(selector);
    check(button&&!button.disabled,'Missing or disabled control '+selector);
    button.focus();button.click();await idle();
 };
 const choose=async(op,k)=>{
    await click('[data-do="'+op+'"]'+(k!=null?'[data-k="'+k+'"]':''));
    // matrixFocus runs on the next frame after the new grid is in the DOM.
    // A compositor can take longer than idle()'s 40 ms. Observe the real
    // roving tab stop without moving focus or changing the expected case.
    if(op==='matrixBack'||op==='matrixFlip'){
       const restored=()=>document.activeElement?.matches('.matrixCell[tabindex="0"]')&&
          document.activeElement===document.querySelector('.matrixCell[tabindex="0"]');
       for(let i=0;i<200&&!restored();i++)await wait(20);
       check(restored(),'Matrix focus was not restored after '+op);
    }
    // On WebKitGTK a cold check collection can finish loading before the
    // requestAnimationFrame that opens the picker. Wait for the actual dialog.
    if(state.os==='linux'&&(op==='matrixSave'||op==='matrixRevise'||op==='caseKeep')){
       const query='#prompt[open] '+(op==='caseKeep'?'#caseName':'#pickSummary');
       for(let i=0;i<200&&!$(query);i++)await wait(20);
       check($(query),'Expected the review dialog for '+op);
    }
 };
 const edit=(id,val)=>{
    const el=document.getElementById(id);
    check(el&&!el.disabled,'Missing '+id);el.focus();
    if(el.type==='checkbox'){if(el.checked!==val)el.click();}
    else{el.value=String(val);el.dispatchEvent(new Event('input',{bubbles:true}));el.dispatchEvent(new Event('change',{bubbles:true}));}
 };
 const key=(el,key,mod=false)=>el.dispatchEvent(new KeyboardEvent('keydown',{key,ctrlKey:mod,bubbles:true,cancelable:true}));
 let frameNumber=0;
 const capture=async(label,negative=false)=>{
    await idle();await wait(470);
    // A timed-out or occluded compositor can otherwise save a plausible image of the previous page.
    const painted=()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>r(true))));
    // On WebKitGTK an opening prompt may not yet be in the document's running set.
    // Track that exact element across animation settlement and both compositor frames.
    const promptAtStart=state.os==='linux'?$('#prompt[open]'):null;
    const active=document.getAnimations?.().filter(a=>a.playState==='running'&&a.effect?.getComputedTiming?.().endTime<1000)??[];
    const animations=new Set([...active,...(promptAtStart?.getAnimations()??[])]);
    const settled=Promise.allSettled([...animations].map(a=>a.finished)).then(painted);
    check(await Promise.race([settled,wait(5500)]),'No painted frame at '+label+' ('+document.visibilityState+')');
    if(promptAtStart){
       check(promptAtStart.isConnected&&promptAtStart.open&&promptAtStart.getBoundingClientRect().height>0&&getComputedStyle(promptAtStart).opacity==='1','WebKitGTK prompt did not finish opening at '+label);
    }
    const modal=$('dialog[open]');
    if(modal){
       const rect=modal.getBoundingClientRect();
       check(Number(getComputedStyle(modal).opacity)>.95&&rect.left>=-1&&rect.top>=-1&&rect.right<=innerWidth+1&&rect.bottom<=innerHeight+1,'A dialog is obscured or exceeds the viewport at '+label+' ('+getComputedStyle(modal).opacity+', '+JSON.stringify(rect)+')');
    }
    const data=snapshot(label);
    if(modal&&modal.matches('.guideDialog,.regionDialog')){
       const box=modal.getBoundingClientRect(),surface=getComputedStyle(modal).backgroundColor;
       check(surface.startsWith('rgb('),'Guide needs an opaque background');
       data.panel={rgb:surface.match(/\d+/g).map(Number),x:[.38,.58,.78].map(f=>(box.x+box.width*f)/innerWidth),y:(box.y+9)/innerHeight};
    }
    if(!negative)check(!data.errors,label+' error '+data.errors);
    {
      let replied=false,success=false;
      window.captureDone=(key,ok)=>{if(key===label){replied=true;success=ok;}};
      sendResult({...data,capture:true,sequence:++frameNumber});
      for(let i=0;i<300&&!replied;i++)await wait(35);
      check(success,'Platform did not capture '+label);
    }
 };
 const goto=async target=>choose('navigate',target);
 window.addEventListener('error',e=>sendResult({error:e.message,line:e.lineno}));
 await wait(360);
 sendResult(snapshot('ready'));
 window.addEventListener('resize',()=>{clearTimeout(window.checkTimer);window.checkTimer=setTimeout(()=>sendResult(snapshot('resize')),350);});
 if(mode==='catalog')return;
 try{
   if(mode.startsWith('access')){
     await wait(650);
     const forced=matchMedia('(forced-colors: active)').matches;
     const reduced=matchMedia('(prefers-reduced-motion: reduce)').matches;
     const report={forced,reduced,pixelRatio:devicePixelRatio,dpi:state.runtime.scale};
     sendResult({access:report});
     const problems=[];
     const audit=()=>{
       const require=(valid,description)=>{if(!valid)problems.push(page+' '+description);};
       const controls=$$('button,input,select,textarea,[role=combobox],[role=option]').filter(e=>e.getClientRects().length);
       const ids=$$('[id]').map(e=>e.id).filter(Boolean);
       const unnamed=controls.filter(e=>!(e.getAttribute('aria-label')?.trim()||e.getAttribute('aria-labelledby')?.split(' ').every(k=>document.getElementById(k)?.textContent.trim())||Array.from(e.labels||[]).some(l=>l.textContent.trim())||e.tagName==='BUTTON'&&e.innerText.trim()||e.getAttribute('role')==='option'&&e.innerText.trim()));
       const broken=$$('[aria-labelledby],[aria-controls],[aria-describedby],[aria-activedescendant]').filter(e=>['aria-labelledby','aria-controls','aria-describedby','aria-activedescendant'].some(a=>e.hasAttribute(a)&&!e.getAttribute(a).split(/\s+/).every(k=>document.getElementById(k))));
       require(!unnamed.length,'Missing accessible label '+unnamed.slice(0,4).map(e=>e.id||e.outerHTML.slice(0,80)));
       require(!broken.length,'Unresolved accessibility reference '+broken.map(e=>e.id||e.outerHTML.slice(0,60)));
       require(ids.length===new Set(ids).size,'Repeated ID '+ids.filter((k,i)=>ids.indexOf(k)!==i));
       require(!controls.some(e=>e.tabIndex>0),'Positive tab order');
       return controls.length;
     };
     const stats={list:audit()};
     check($$('.offer[tabindex="0"]').length===1,'Roving focus');
     const start=$('.offer[tabindex="0"]');start.focus();
     for(const name of ['End','Home','PageDown','PageUp','ArrowDown']){
        const prior=document.activeElement;
        key(prior,name);
        const current=document.activeElement;
        check(current.matches('.offer.current')&&current!==prior&&current.tabIndex===0,'Lost list focus after '+name);
        check(current.getAttribute('aria-pressed')==='true'&&current.getAttribute('aria-label').includes('V-Bucks'),'Offer identity');
     }
     const k=chosen;
     await capture('navigation');
     key(document.activeElement,'Enter');
     check(document.activeElement.id==='offerName','Keyboard did not open the inspector');
     await capture('edit');stats.editor=audit();
     if(forced){
       const box=$('.toggle input');
       check(box&&getComputedStyle(box,'::before').content==='none','High contrast switch still covers checkbox');
       check(getComputedStyle($('#offerName')).outlineStyle!=='none','No visible input focus');
     }
     key(document.activeElement,'k',true);
     check(document.activeElement.id==='queryAll','Finder focus');
     key(document.activeElement,'ArrowDown');stats.finder=audit();
     await capture('finder');
     key(document.activeElement,'Escape');check(document.activeElement.id==='offerName','Finder did not return focus');
     if(!wide()){
       key(document.activeElement,'Escape');
       check(document.activeElement.matches('.offer.current')&&document.activeElement.dataset.k===k,'Back lost the offer');
     }
     await choose('newOffer');
     await click('#prompt input[name=baseOffer][value=timed]');
     stats.template=audit();await capture('template-focus');await choose('cancel');
     for(const view of ['bundles','stores','changes','shop','audit','bench','verse','checks','editor','agents','history','settings']){
       await goto(view);await idle();stats[view]=audit();
       if(view==='bench'){
          await choose('matrixRun');stats.matrix=audit();
          if(forced||mode==='accessscale')await capture('accessible-grid');
          await choose('matrixSave');stats.matrixPick=audit();
          if(forced||mode==='accessscale')await capture('accessible-picker');
          const input=$('#matrixPick_success');
          if(forced)check(getComputedStyle(input,'::before').display==='none'||getComputedStyle(input,'::before').content==='none','Custom check still masks high contrast');
          await choose('confirm');stats.matrixApproval=audit();
          check(document.activeElement?.id==='question','Review does not focus Apply');
          await choose('cancel');await choose('casePage','run');
       }
     }
     await choose('appearance','motion.reduced');
     check(document.documentElement.dataset.motion==='reduced','Reduced motion setting');
     await capture('settings');
     sendResult({controls:stats,problems});
     check(!problems.length,problems.join(' • '));
     if(mode.startsWith('accesscontrast'))check(forced,'WebView did not honor forced colors');
     if(mode==='accessscale')check(devicePixelRatio>=1.49,'WebView did not honor test scaling');
   }
   if(mode.startsWith('startup')){
     check(studioPresented&&opening===(mode==='startupblank'?1:0),'Unexpected startup attempt');
     check(rows.length>0&&page==='offers','No catalog after recovery');
     await goto('history');await capture('first-open');
     await goto('offers');await choose('select',rows[0].id);
     check($('#offerName')?.value===rows[0].name,'Editor did not respond after retry');
   }
   if(mode.startsWith('saved')||mode==='filmchecks'){
     const catalog=JSON.stringify(state.catalog),version=state.revision;
     await goto('bench');await choose('casePage','checks');
     check(caseBook?.report.total===0&&!caseBook.sessionOnly,'Expected empty isolated saved checks');
     await capture('empty');
     const createCheck=async(id,outcome,label)=>{
       await choose('casePage','run');edit('i_labItem',id);await idle();
       if(outcome==='duplicate'){
         check(!!$('#i_runtimePrice'),'Expected a runtime-priced consumable');
         edit('i_runtimePrice',800);await choose('labRuntime');
       }
       edit('i_labMode',outcome);await idle();await choose('labRun');
       if(outcome==='duplicate')check(trace?.offer.price===800&&trace.granted===1&&trace.simulatedVBucks===800,'Runtime check must exercise the duplicate guard');
       check(trace?.id===id&&trace.outcome===outcome,'Wrong trace');
       await choose('caseKeep');
       for(let n=0;n<100&&!$('#caseName');n++)await wait(20);
       edit('caseName',label);
       if(outcome==='cancel')await capture('record');
       await choose('confirm');
       check(caseBook?.report.ok&&casePage&&caseBook.suite.checks.at(-1).label===label,'Save current result');
     };
     await createCheck('expedition_pass','cancel','Pass · canceled prompt');
     await choose('caseExport');
     await choose('caseRemove');await choose('confirm');
     check(caseBook.report.total===0,'Remove after export');
     await choose('caseImport');check($('#prompt').open&&caseBook.report.total===0,'Import must wait for review');
     await capture('import');await choose('cancel');check(caseBook.report.total===0,'Canceled import');
     await choose('caseImport');await choose('confirm');check(caseBook?.report.matched===1,'Import should restore one check');
     await createCheck('expedition_pass','success','Pass · first purchase');
     const other=rows.find(r=>r.itemType==='consumable'&&!r.parent);
     await createCheck(other.id,'duplicate','Concurrent prompts');
     check(state.revision===version&&caseBook.report.matched===3,'Saved check mutated the catalog');
     await choose('caseSelect','1');await capture('matched');
     await goto('checks');check($('.reviewSummary')&&!$('#caseDetail'),'Saved checks replaced catalog validation');
     await goto('changes');check(reviewImpact?.matched===3&&$('.savedImpact')&&!review.checkImpact,'Local checks must be separate from copied changes');
     await choose('batchPrices');await choose('selectPrices','all');edit('i_batchAmount',50);await choose('confirm');
     const impact=$('#prompt .savedImpact');
     check(impact?.textContent.includes('2 newly affected')&&impact.textContent.includes('Simulated spend')&&impact.textContent.includes('750 → 800')&&!impact.textContent.includes('Concurrent prompts'),'Preview must flag both pass tests while preserving the runtime override');
     check(state.revision===version&&JSON.stringify(state.catalog)===catalog,'Batch preview changed draft');
     check($$('#prompt .impactRow[data-kind=introduced]').length===2,'Both affected checks must be inspectable');
     await capture('batch-impact');
     await click('#prompt .impactRow:nth-child(2) summary');
     check($('#prompt .impactRow[open] table').textContent.includes('Proposed')&&$('#prompt .impactRow[open] table').textContent.includes('Simulated spend'),'Inspect the real change');
     await capture('projected-result');await choose('cancel');
     await choose('showImpacted');check(casePage&&page==='bench'&&caseBook.report.matched===3,'Return to current expectations');
     await choose('fix','expedition_pass');check(page==='offers'&&$('#price'),'Inspect the listing');
     edit('price',700);await choose('apply');await goto('changes');
     check(reviewImpact?.changed===2&&reviewImpact.matched===1&&!JSON.stringify(review).includes('canceled prompt'),'Applied checks overlooked changes or leaked private labels');
     const changedRevision=state.revision;
     await choose('batchPrices');await choose('selectPrices','all');edit('i_batchAmount',50);await choose('confirm');
     check($$('#prompt .impactRow[data-kind=resolved]').length===2&&$('#prompt .impactList').textContent.includes('700 → 750'),'Preview must show both repairs');
     await capture('restoring');await choose('cancel');
     check(state.revision===changedRevision&&reviewImpact.changed===2,'A canceled repair changed the applied draft');
     $('.savedImpact details').open=true;await capture('draft-impact');await choose('showImpacted','1');
     check(caseIndex===1&&$('#caseDetail').textContent.includes('Simulated spend'),'Jump to the exact affected check');
     check(casePage&&caseBook?.report.changed===2&&caseBook.report.matched===1,'Recheck previous results after an edit');
     check(caseBook.report.checks[0].differences.length===1&&caseBook.report.checks[0].differences[0].field==='price','Cancellation price only');
     check(caseBook.report.checks[1].differences.some(x=>x.field==='simulatedVBucks'),'Successful purchase spend changed');
     await choose('caseSelect','1');await capture('price-change');
     await choose('caseAccept');await capture('confirm');await choose('cancel');check(caseBook.report.changed===2,'Cancel new expectation');
     await choose('caseAccept');await choose('confirm');check(caseBook.report.changed===1,'Only update one expectation');
     await goto('changes');
     await choose('batchPrices');await choose('selectPrices','all');edit('i_batchAmount',50);await choose('confirm');
     check($$('#prompt .impactRow').length===2&&$('#prompt .impactFilters'),'Two checks swap status even when the total is unchanged');
     await choose('filterImpact','resolved');
     check($$('.impactRow:not([hidden])').length===1&&$('.impactRow:not([hidden])').textContent.includes('canceled prompt')&&$('[data-do="filterImpact"][data-k="resolved"]').getAttribute('aria-pressed')==='true','Filter repaired checks without applying');
     await choose('filterImpact','introduced');
     check($$('.impactRow:not([hidden])').length===1&&$('.impactRow:not([hidden])').textContent.includes('first purchase'),'Filter new differences');
     await choose('filterImpact','all');await capture('impact-groups');await choose('cancel');
     check(state.revision===changedRevision,'Inspecting transitions changed the revision');
     await choose('showImpacted');await choose('caseUndo');check(caseBook.report.changed===2,'Restore old expectation');
     await choose('caseFilter','changed');check($$('.caseRow').length===2,'Changed filter');
     await choose('caseSelect','0');await choose('caseReplay');
     check(!casePage&&trace.outcome==='cancel'&&trace.simulatedVBucks===0&&trace.offer.price===700,'Replay exact cancel under new price');
     await goto('settings');await choose('theme','light');await goto('bench');await choose('casePage','checks');
     await choose('caseSelect','0');await capture('light');
     await choose('undo');check(JSON.stringify(state.catalog)===catalog&&caseBook?.report.matched===3,'Catalog undo should restore all matches');
     await capture('restored');
     // Missing player attributes can affect eligibility. Editing, saving and
     // rerunning an All Offers scenario must never default to a direct helper.
     await choose('casePage','run');edit('i_benchRoute','all');await idle();
     await choose('labActor');edit('i_mockCountry','');edit('i_mockAge','');edit('i_mockPlatform','');await choose('confirm');
     await choose('labRun');
     const exact=JSON.stringify(trace),input=JSON.stringify(traceInput);
     check(traceInput.delivery==='store'&&actor.age==null&&actor.country==null&&actor.platform==null,'Unexpected synthetic player defaults');
     await choose('caseKeep');for(let n=0;n<100&&!$('#caseName');n++)await wait(20);
     edit('caseName','Store · unknown player');await choose('confirm');
     await choose('casePage','run');await choose('labActor');await choose('clearActor');edit('i_benchRoute','direct');await idle();
     check(actor.age===18&&benchRoute==='direct','Changed user inputs');
     await choose('casePage','checks');await choose('caseSelect','3');await choose('caseReplay');
     check(JSON.stringify(trace)===exact&&$('#i_benchRoute').value==='all'&&$('.player').textContent.includes('No age'),'Saved source and unknown player');
     await choose('labRun');check(JSON.stringify(traceInput)===input&&JSON.stringify(trace)===exact,'Rerun exact route and player');
     await capture('route');
     check(JSON.stringify(state.catalog)===catalog,'Replay changed the catalog');
     if(mode!=='filmchecks'){
       await choose('casePage','checks');
       for(const [outcome,name] of [['error','Payment error'],['delta_first','Early inventory event'],['missing_delta','Missing grant']]){
         await createCheck('expedition_pass',outcome,name);
       }
       await goto('changes');
       await choose('batchPrices');await choose('selectPrices','all');edit('i_batchAmount',50);await choose('confirm');
       const proposals=$$('#prompt .impactRow');
       check(proposals.length>=5&&proposals.some(el=>el.textContent.includes('Missing grant')),'A check beyond the first four disappeared');
       const last=proposals[proposals.length-1];
       last.querySelector('summary').focus();last.querySelector('summary').click();
       await idle();last.scrollIntoView({block:'nearest'});
       check(last.open&&last.querySelector('table')&&last.textContent.includes('800'),'Final result inaccessible before apply');
       await capture('full-impact');await choose('cancel');
       check(JSON.stringify(state.catalog)===catalog,'Inspecting a long list changed the draft');
     }
     sendResult({repeatStore:true,impact:true,savedChecks:true,matched:3,changed:2,edits:1,accepted:1,restored:3});
   }
   if(mode.startsWith('templates')){
     await wait(700);
     await goto('offers');
     const initial=JSON.stringify(state.catalog),count=rows.length;
     const pick=async k=>click('#prompt input[name=baseOffer][value="'+k+'"]');
     await choose('newOffer');
     check(document.activeElement.id==='newName'&&$$('.startOption').length===6,'Blank offer by default');
     await capture('blank');
     edit('newName','Ridge Pass');edit('newPrice',450);edit('i_newIcon','Icons.Pass');
     await pick('timed');edit('i_newDuration','Access lasts 48 hours from purchase.');
     await pick('random');edit('i_newOdds','Quartz 75%, pearl 25%.');
     await pick('timed');
     check($('#newPrice').valueAsNumber===450&&$('#newName').value==='Ridge Pass'&&$('#i_newIcon').value==='Icons.Pass'&&$('#i_newDuration').value.includes('48 hours'),'Keep manual fields when switching starter');
     const choiceBox=$('#i_newListed').getBoundingClientRect();
     check(choiceBox.top>0&&choiceBox.bottom<=innerHeight&&choiceBox.width>0,'All Offers switch is visible');
     await capture('timed');
     await choose('cancel');
     check(JSON.stringify(state.catalog)===initial,'Cancel template');
     for(const [key,name] of [['durable','Glacier Trail'],['consumable','Summit Fuel'],['timed','Overlook Pass'],['random','Crate of Stones'],['access','Upper Lodge']]){
       await choose('newOffer');await pick(key);
       check($('#newPrice').valueAsNumber===100,'Tagged starter price');
       edit('newName',name);
       if(key==='timed')edit('i_newDuration','Access lasts 48 hours from purchase.');
       if(key==='random'){
         await choose('confirm');check($('#prompt').open&&rows.length===count,'Require odds before creating');
         edit('i_newOdds','Quartz 75%, pearl 25%.');await capture('odds');
       }
       if(key==='access')edit('i_newListed',false);
       await choose('confirm');
       check(!$('#prompt').open&&rows.length===count+1&&selected().name===name,'Create '+key+' starter '+$('#promptError')?.textContent);
       const r=selected();
       check(r.iconTexture.endsWith('.UTM_PlaceholderIcon')&&r.triggers.generateTriggerBinding&&r.triggers.generateSuccessTriggerBinding&&!r.triggers.generateButtonBinding,'Tagged bindings');
       check(r.maxCount===(key==='consumable'?10:1)&&r.flags.paidArea===(key==='access')&&r.flags.paidRandomItem===(key==='random'),'Starter behavior');
       check(state.catalog.storefrontMembership.allOffers.some(e=>e.entitlementId===r.id)===(key!=='access'),'Offer membership');
       if(key==='random')check(r.flags.paidRandomItemOdds.includes('75%'),'Paid disclosure');
       if(key==='timed')check(r.durationDescription.includes('48 hours'),'Duration');
       if(key==='access')await capture('created');
       await choose('undo');check(JSON.stringify(state.catalog)===initial,'Template undo '+key);
     }
     await goto('settings');await choose('theme','light');await goto('offers');
     await choose('newOffer');await pick('access');edit('newName','Lighthouse Club');
     await capture('light');await choose('cancel');
   }
   if(mode.startsWith('drafts')){
     await wait(700);
     check(state.mode==='project'&&!state.projectOptions.keepDraft&&state.localDrafts.count===0,'Expected a clean project');
     const first=rows[0],initial=first.name;
     await choose('select',first.id);edit('offerName','Summit badge');await choose('apply');
     check(state.unsynced&&!state.localDrafts.count,'Applied before opting in');
     await goto('history');await choose('localSave');
     check(state.localDrafts.saved&&state.localDrafts.count===1,'Manual draft');
     const local=state.localDrafts.rows[0].id;
     edit('i_retainDraft',true);await idle();
     check(state.projectOptions.keepDraft&&state.localDrafts.count===2,'First automatic copy');
     await goto('offers');await choose('select',first.id);
     edit('offerName','Overlook badge');await choose('apply');
     check(state.localDrafts.saved&&state.localDrafts.count===2&&state.unsynced,'Updated same copy');
     await goto('history');check($$('.localRow').length===2,'Missing copies');
     await capture('saved');
     const version=state.revision;
     await choose('localReview',local);check($('#question').textContent==='Review local draft'&&state.revision===version,'Dry run');
     await capture('compare');await choose('cancel');
     await goto('projects');await choose('reload');check($('#prompt').open,'Missing reload confirmation');await choose('confirm');
     check(!state.unsynced&&rows[0].name===initial&&state.projectOptions.keepDraft&&state.localDrafts.count===2,'Reload lost saved project or drafts');
     check($('.resumeDraft')&&state.localDrafts.suggested?.id,'Missing recovery suggestion');
     await capture('reopened');await choose('localReview');
     check($('#question').textContent==='Review local draft'&&rows[0].name===initial&&!state.unsynced,'Suggestion applied without consent');
     await choose('cancel');await choose('deferCopy');
     check(!$('.resumeDraft')&&document.activeElement===$('#main')&&state.localDrafts.count===2,'Dismissal affected a draft or lost focus');
     await goto('history');await choose('localReview',local);await choose('confirm');
     check(rows[0].name==='Summit badge'&&state.unsynced&&state.canUndo&&state.localDrafts.count===3,'Restored local draft');
     await choose('undo');check(!state.unsynced&&rows[0].name===initial,'Restore could not undo');
     await goto('settings');await choose('theme','light');await goto('history');
     await capture('restored');await choose('localReview',local);await choose('localRemove');await choose('cancel');
     check(state.localDrafts.count===3,'Cancel removed a draft');
     await choose('localReview',local);await choose('localRemove');await choose('confirm');
     check(state.localDrafts.count===2&&!state.localDrafts.rows.some(r=>r.id===local),'Wrong copy removed');
     await choose('localReview');await choose('localOpen');
     check(state.mode==='scratch'&&!state.managed&&!state.agent&&!state.editor&&!state.unsynced,'Detached copy retained project rights');
     await capture('detached');
   }
   if(mode.startsWith('regions')){
     await choose('select','expedition_pass');await choose('section','Rules');
     const old=state.revision,original=$('#i_offerRestrictions_blockedCountryCodes').value;
     await choose('regions');check(document.activeElement.id==='regionQuery','Country search focus');
     check(regions().length===249,'Incomplete country set');
     edit('regionQuery','Cote d');check($('#regionList button')?.dataset.k==='CI','Accent-insensitive search');
     edit('regionQuery','US');key($('#regionQuery'),'Enter');await idle();
     await choose('cancel');check(!pending&&$('#i_offerRestrictions_blockedCountryCodes').value===original,'Cancel changed draft');
     await choose('regions');edit('regionQuery','CANADA');await choose('regionPick','CA');
     edit('regionQuery','de');check($('#regionList button').dataset.k==='DE','Exact ISO match');
     key($('#regionQuery'),'ArrowDown');key(document.activeElement,'End');check(document.activeElement.dataset.do==='regionPick','Country keyboard navigation');
     await choose('regionPick','DE');edit('regionQuery','');
     await capture('country-library');await choose('regionFilter','blocked');await capture('country-selection');
     await choose('confirm');check(pending&&state.revision===old,'Selection must stay in inspector');
     await choose('apply');check(selected().offerRestrictions.blockedCountryCodes.includes('CA'),'Missing regional restriction');
     await choose('section','Rules');await choose('regionTest');
     check(shop.listings.find(i=>i.id==='expedition_pass').reasons.includes('country_blocked'),'Storefront preview did not reflect the block');
     await capture('country-block');
     await goto('settings');await choose('theme','light');await goto('offers');await choose('select','expedition_pass');await choose('section','Rules');
     await choose('regions');edit('regionQuery','ZZ');await capture('country-empty');
     await choose('regionClear');await choose('confirm');await choose('apply');
     check(!selected().offerRestrictions?.blockedCountryCodes?.length,'Country clear');await choose('undo');
     check(selected().offerRestrictions.blockedCountryCodes.includes('DE'),'Undo regional edit');
     await goto('bundles');await choose('select','base_camp');await choose('section','Rules');
     await choose('regions');edit('regionQuery','JP');await choose('regionPick','JP');await choose('confirm');await choose('apply');
     check(selected().restrictions.blockedCountryCodes.includes('JP'),'Bundle restrictions target');
     sendResult({done:true,mode});return;
   }
   if(mode.startsWith('guides')){
     const start=state.revision;
     check(!state.agent&&state.mode==='example','Requires an offline example');
     await goto('agents');await capture('agent-setup');
     await choose('guideStart');await capture('choose-client');
     await choose('guideInspect','codex');
     check(guideView.state==='absent'&&guideView.files.length===10&&guideView.action==='install','Unexpected test home');
     await capture('codex');
     await choose('confirm');await click('.guideStatus summary');await capture('files');
     await choose('cancel');check(!$('#prompt').open,'Cancel did not close');
     check(document.activeElement.dataset.do==='guideStart','Restore agent setup focus');
     await choose('guideStart');await choose('guideInspect','codex');
     check(guideView.state==='absent','Cancel left a guide');
     await choose('confirm');await choose('confirm');
     check(guideView.state==='current'&&guideView.installed&&guideView.changed,'Guide was not installed');
     await capture('verified');
     await click('#prompt [data-do="guideBrowse"]');
     check(guideDocument.includes('UEFN Transaction Manager')&&$('#prompt[open] article').textContent.includes('UEFN Transaction Manager'),'Missing visible instructions');
     await capture('guide');
     await choose('guideRead','references/tool-discovery.md');await capture('operations');
     check(guideDocument.includes('native-icon-adoption'),'Missing scope');
     await choose('cancel');await goto('settings');await choose('theme','light');await goto('agents');
     await choose('guideStart');
     for(const [client,kind] of [['claude','legacy'],['cursor','earlier']]){
       await choose('guideInspect',client);
       check(guideView.client===client&&guideView.state===kind&&guideView.action==='update','Expected previous guide');
       await capture('upgrade-'+kind);
       const before=guideView.review;
       await choose('confirm');await choose('cancel');
       await choose('guideStart');await choose('guideInspect',client);
       check(before===guideView.review,'Cancel changed earlier files');
       await choose('confirm');await choose('confirm');
       check(guideView.state==='current'&&guideView.backup==='legacy'&&guideView.action==='restore','Upgrade kept previous guide');
       await choose('confirm');await capture('restore-'+kind);await choose('confirm');
       check(guideView.state==='legacy'&&guideView.changed,'Original guide not restored');
     }
     await choose('guideInspect','codex');await capture('installed-light');
     check(guideView.action==='remove','Reopen installation');
     await choose('confirm');await choose('confirm');
     check(guideView.state==='absent'&&guideView.retained,'Protect instructions on removal');
     await capture('recovered');
     await choose('cancel');await choose('guideBrowse');await choose('guideRead','references/catalog-workflow.md');await capture('catalog-guide');
     await choose('cancel');
     check(!state.agent&&state.revision===start,'Skill setup changed the catalog or started MCP');
     sendResult({done:true,mode});return;
   }
   if(mode==='film'){
     // Exercise ordinary commands on the built-in fictitious project. No staged UI values.
     await wait(880);
     const original=JSON.stringify(state.catalog),rev=state.revision;
     const set=async(id,val)=>{edit('i_'+id,val);await idle();};
     check(state.mode==='example'&&selected().id==='expedition_pass'&&rows.length===9,'Select the example first');
     sendResult({demoCatalog:state.catalog});
     await capture('catalog');
     await choose('section','Rules');await capture('rules');
     await choose('section','Details');await goto('shop');
     check(shop?.listings.length===8&&labSelected==='expedition_pass','Store membership');
     await capture('store');
     await choose('labActor');await set('mockCountry','US');await set('mockAge',16);await set('mockPlatform','Xbox');
     await capture('player');await choose('confirm');await capture('xbox');
     await set('labMode','cancel');await capture('attempt');await choose('labRun');
     check(trace.outcome==='cancel'&&trace.granted===0&&trace.state==='not_completed','Cancel grants nothing');
     await capture('cancel');await choose('labTrace');await capture('no-grant');
     await set('labMode','duplicate');await choose('labRun');
     check(trace.state==='completed'&&trace.granted===1&&trace.after.expedition_pass===1&&$('.traceSide').textContent.includes('Second prompt suppressed'),'Concurrent prompt suppression');
     check($$('.step.signal').length>0&&$$('.step').every(row=>getComputedStyle(row).display==='flex'&&Math.abs(row.querySelector('.marker').getBoundingClientRect().x-$('.step .marker').getBoundingClientRect().x)<2),'Trace timeline alignment');
     await capture('single-grant');await choose('labCarry');await goto('shop');
     check(shop.listings[0].reasons.includes('already_owned'),'Repeat ownership');await wait(1700);await capture('owned');
     await set('labRoute','s:lodge');await choose('labSelect','base_camp');
     check(shop.listings[0].reasons.includes('already_owned')&&shop.listings[2].comparison.difference===50,'Lodge and value');await capture('bundle');
     await choose('labActor');await choose('clearActor');await set('labRoute','direct');await choose('labSelect','prism_shards');
     await set('runtimePrice',800);await choose('labRuntime');await capture('runtime');await choose('labRun');
     check(trace.simulatedVBucks===800,'Explicit runtime inputs');await choose('labTrace');await capture('events');
     await choose('matrixRun');check(testRun.cases.length===81&&testRun.failed===0&&testRun.blocked===0,'Whole catalog');
     await choose('matrixPlay','1');check(matrixReplay.trace.outcome==='cancel','Cancellation replay');await capture('matrix');
     await choose('matrixPlay','0');await capture('success');
     await goto('audit');check(report.comparisons[0].difference===50,'Bundle value');
     await choose('auditTab','graph');await set('graphFocus','offer:base_camp');await capture('graph');
     await choose('auditTab','value');await capture('value');
     check(rev===state.revision&&JSON.stringify(state.catalog)===original,'Read-only QA changed the catalog');
     await goto('offers');await choose('select','expedition_pass');await choose('section','Details');
     edit('price',725);await choose('apply');check($('#inlineError')?.textContent.includes('50')&&state.revision===rev,'Reject invalid price');await capture('invalid',true);
     edit('price',700);await wait(480);check(!$('#inlineError').textContent&&!$('#price').matches('[aria-invalid=true]'),'Edited price retained a stale error');await capture('edit');await choose('apply');check(selected().priceVBucks===700,'Accept valid price');
     await wait(1750);await capture('applied');
     await goto('changes');check(review.modified===1,'Price change count');await capture('review');
     await choose('reviewTab','verse');check(review.verse.added>0,'Verse changes');await capture('diff');
     await goto('verse');await capture('source');edit('verseSearch','ExpeditionPass');check($('mark.found'),'Find the pass');await capture('pass-source');
     await choose('codeView','contract');await capture('contract');
     await choose('undo');check(original===JSON.stringify(state.catalog),'Restore the unmodified draft');
     await goto('changes');await choose('batchPrices');await choose('selectPrices','all');edit('i_batchAmount',50);await choose('confirm');
     check($('#question').textContent==='Review batch','Review before changing');await capture('batch-preview');
     await choose('confirm');await idle();check(review.modified===9,'Nine prices changed');
     await wait(2400);await capture('batch');
     await choose('undo');check(original===JSON.stringify(state.catalog),'One-step batch recovery');
     await goto('settings');await choose('theme','light');await goto('shop');await set('labRoute','all');await choose('labSelect','expedition_pass');
     await capture('store-light');await goto('offers');await capture('offers-light');
   }
   if(mode==='shared'){
     await wait(600);
     check(!state.agent&&state.managed&&state.mode==='project','An isolated project is required');
     const original=JSON.stringify(state.catalog),rev=state.revision;
     await goto('agents');edit('i_port',0);await choose('enableAgent');await choose('confirm');
     const scoped=JSON.parse($('#agentConfig').textContent);
     edit('i_config','legacy');
     const legacy=JSON.parse($('#agentConfig').textContent);
     check(scoped.mcpServers['utm-mcp'].url===state.agent.url&&legacy.mcpServers['utm-mcp'].url===state.agent.legacyUrl,'Client settings');
     sendResult({localPeer:{legacy,scoped}});
     for(let i=0;i<450&&rev===state.revision;i++)await wait(60);
     const addition=rows.find(x=>x.name==='Cloudline Station');
     check(addition?.priceVBucks===250&&addition.flags.paidArea,'Shared template did not reach the catalog');
     await goto('offers');await choose('select',addition.id);
     check($('#offerName').value===addition.name&&$('#price').valueAsNumber===250,'Shared offer fields are not visible');
     sendResult({sharedDraft:{name:$('#offerName').value,revision:state.agent.revision}});
     for(let i=0;i<100;i++){
        post('status');await wait(80);
        if(state.agent.clients===0)break;
     }
     check(state.agent.clients===0&&!state.agent.activities.length,'Active peer remained');
     await capture('shared-offer');
     await goto('changes');await choose('reviewTab','timeline');
     check(review.timeline.at(-1).actor==='agent','Missing actor in activity history');await capture('shared-history');
     await choose('reviewTab','verse');check(review.verse.added>0,'Missing generated changes');await capture('shared-verse');
     await choose('undo');check(JSON.stringify(state.catalog)===original,'Undo did not restore all fields');
     await goto('agents');await choose('stopAgent');
     check(!state.agent&&JSON.stringify(state.catalog)===original,'Shared draft changed during access shutdown');
     sendResult({done:true,mode});return;
   }
   if(mode==='filmagent'){
     await wait(880);
     check(state.managed&&state.mode==='project'&&rows.length===9,'Managed Summit Isles required');
     const rev=state.revision;
     await goto('agents');await choose('recipe','qa');await capture('tools');
     edit('i_port',0);await choose('enableAgent');await choose('confirm');
     check(JSON.parse(agentConfig()).mcpServers['utm-mcp'].url===state.agent.url&&/\/mcp\/project\/[a-f0-9]{24}$/.test(state.agent.url),'Bound project route');await capture('scoped');
     sendResult({filmPeer:state.agent.url});
     for(let i=0;i<350&&rev===state.revision;i++)await wait(55);
     check(rev!==state.revision&&itemById('expedition_pass')?.priceVBucks===700,'Authorized agent edit did not reach the desktop');
     await goto('changes');await choose('reviewTab','timeline');
     check(review.modified===1&&review.timeline.at(-1).actor==='agent','Visible MCP history');await capture('activity');
     await choose('reviewTab','catalog');await capture('shared');
     await choose('reviewTab','verse');check(review.verse.added===1&&review.verse.removed===1,'Exact MCP diff');await capture('agent-diff');
     await choose('undo');check(itemById('expedition_pass')?.priceVBucks===750,'Revert the agent edit');
     await goto('agents');await choose('stopAgent');check(!state.agent,'Project session did not close cleanly');
   }
   if(mode==='ui'){
     check(page==='home','Home expected');
     await wait(800);await capture('welcome');await choose('example');
     check(rows.length===9,'Sample incomplete');await capture('offers');
     await choose('layout','grid');await capture('cards');
     await choose('layout','list');
     key(document.body,'f',true);check(document.activeElement===$('#search'),'Search shortcut');
     edit('search','prism');check($$('.offer').length===1,'Search exact filter');
     await choose('select','prism_shards');check(chosen==='prism_shards','Row select');
     edit('search','');key($('.offer.current'),'ArrowDown');check(chosen==='trail_crate','Keyboard next');
     key($('.offer.current'),'Enter');check(document.activeElement.id==='offerName','Keyboard edit');
     const original=selected().name,rev=state.revision;
     edit('offerName','Trail Supply Pack');edit('price','98');await choose('apply');
     check(state.revision===rev&&$('#inlineError').textContent.includes('50'),'Reject price');await capture('invalid',true);
     edit('price','650');check(!$('#inlineError').textContent,'Previous price banner');await choose('apply');
     check(selected().name==='Trail Supply Pack'&&selected().priceVBucks===650,'Apply edits');
     await choose('undo');check(selected().name===original,'Undo');
     await choose('section','Rules');edit('i_flags_paidRandomItem',true);
     await choose('apply');check($('#inlineError').textContent.includes('odds'),'Paid disclosure');
     edit('i_flags_paidRandomItemOdds','Blue 75%, Gold 25%');edit('i_maxCount',6);
     edit('i_offerRestrictions_minimumPurchaseAge','13');edit('i_offerRestrictions_blockedCountryCodes','de, fr');
     $('#offerForm [value="Android"]').click();
     await choose('apply');check(selected().offerRestrictions.minimumPurchaseAge===13&&selected().maxCount===6,'Apply rules');
     await capture('rules');
     await choose('section','Verse');edit('i_triggers_generateSuccessTriggerBinding',true);await choose('apply');
     check(selected().triggers.generateSuccessTriggerBinding,'Bindings');
     await choose('duplicate');edit('newName','New Expedition Pack');await choose('confirm');check(rows.length===10,'Duplicate');
     await choose('more');await choose('remove');await choose('confirm');check(rows.length===9,'Delete');
     await choose('newOffer');edit('newName','Aurora Signal');edit('newPrice',450);await choose('confirm');
     check(selected().name==='Aurora Signal'&&selected().priceVBucks===450,'Create');
     await choose('more');await choose('alternate');edit('newName','Aurora Sale');await choose('confirm');check(selected().parent==='aurora_signal','Alternate');
     await goto('bundles');await choose('section','Contents');await choose('addMember');edit('i_addition','prism_shards');await choose('confirm');
     edit('i_items_2_quantity',4);await choose('moveUp',2);await choose('apply');check(selected().items[1].quantity===4,'Quantity and order');
     await capture('bundle');
     await goto('stores');await choose('storeTab','lodge');await choose('moveUp',2);await choose('applyStore');
     check(focused()[0].entries[1].bundleId==='base_camp','Store order');await capture('store');
     await choose('newStore');edit('newName','Lanterns');await choose('confirm');
     check(currentStore.id==='lanterns','New storefront');await choose('addMember');await choose('confirm');await choose('applyStore');check(currentStore.entries.length===1,'Add to storefront');
     await choose('deleteStore');await choose('confirm');check(focused().length===1,'Delete storefront');
     await goto('checks');await capture('validation');
     await goto('verse');check($('#codeText')?.textContent.includes('managed_transactions_device'),'Generate Verse');
     await capture('verse');edit('verseSearch','aurora_signal');check($('mark.found'),'Verse search');
     await choose('codeView','contract');check($('#apiDetail').textContent.includes('Generated identity'),'Contract');edit('apiSearch','Consume');await capture('api');await choose('codeView','setup');await capture('setup');
     await goto('editor');await capture('editor');await goto('agents');await capture('agents');
     await goto('settings');await choose('theme','light');await capture('settings');await goto('offers');await capture('light');
     await goto('projects');await capture('projects');await goto('history');await capture('history');
     await choose('home');await choose('confirm');await choose('new');await capture('empty');
     await choose('newOffer');edit('newName','<img onerror=alert(1)> & "text"');await choose('confirm');
     const brandImage=document.querySelector('.brand img.mark');
     check(document.images.length===1&&brandImage,'Only the packaged icon should be loaded');
     if(state.os==='linux'){
       // WebKitGTK reports the SVG viewport (43px here) as naturalWidth. Verify the embedded source directly.
       const template=document.createElement('template');
       template.innerHTML=mark;
       check(brandImage.src===template.content.querySelector('img').src&&brandImage.src.startsWith('data:image/svg+xml;base64,'),'Unexpected brand image');
       await brandImage.decode();
       const svg=new DOMParser().parseFromString(atob(brandImage.src.split(',')[1]),'image/svg+xml').documentElement;
       check(svg.localName==='svg'&&svg.getAttribute('viewBox')==='0 0 256 256'&&svg.getAttribute('width')==='256'&&svg.getAttribute('height')==='256'&&brandImage.naturalWidth>0,'Invalid packaged icon');
     }else check(brandImage.naturalWidth===256,'Unexpected packaged icon size');
     check(!document.querySelector('[onerror],.offer img')&&$('.offer.current b').textContent==='<img onerror=alert(1)> & "text"','Escaped catalog name');
     await choose('home');await choose('confirm');
   }
   if(mode==='themefailure'){
     await goto('settings');
     const previous=state.theme;
     const button=$('[data-do=theme][data-k=light]');
     button.click();
     check(job?.previewTheme==='light'&&previous==='dark'&&state.theme===previous&&button.getAttribute('aria-pressed')==='true','Immediate theme preview');
     await idle();
     check(state.theme===previous&&document.documentElement.dataset.theme==='dark'&&button.getAttribute('aria-pressed')==='false','Theme rollback after write refusal');
     check($('#alert').textContent.includes('Could not save the theme.'),'Visible theme error');
     sendResult({themeRefused:true,preview:'light',retained:state.theme});
     await choose('clearError');await capture('restored-theme');
   }
   if(mode.startsWith('matrixpages')){
     const rev=state.revision,original=JSON.stringify(state.catalog);
     const set=async(id,val)=>{edit('i_'+id,val);await idle();};
     check(rows.length===25,'Expected the 25-listing fixture');
     await goto('bench');await set('labItem','provision_02');await set('labMode','cancel');await choose('labRun');
     const before=JSON.stringify(traceInput);
     await choose('matrixOpen');await set('scopeOne',true);await set('matrixItem','provision_25');await choose('matrixRun');
     check(testRun.offers===1&&testRun.cases[0].offerId==='provision_25','Single target');
     await choose('casePage','run');
     check($('#i_labItem').value==='provision_02'&&trace?.outcome==='cancel'&&JSON.stringify(traceInput)===before,'Matrix scope changed the scenario');
     await choose('matrixOpen');check($('#i_matrixItem').value==='provision_25','Saved matrix target');
     await set('scopeOne',false);await choose('matrixRun');
     check(testRun.offers===25&&testRun.total===238&&testRun.passed===238&&testRun.failed===0,'Multi-page run');
     check($$('.matrixRow').length===12&&$$('.matrixCell').length===114&&$$('.matrixGap').length===6,'Only visible page, including optional cases');
     check($('.matrixGrid').getAttribute('aria-rowcount')==='26'&&$('.matrixGrid').getAttribute('aria-colcount')==='11','Full matrix dimensions');
     await capture('first-page');
     const keyboard=(name,ctrl=false)=>key(document.activeElement,name,ctrl);
     const selected=()=>testRun.cases[Number(document.activeElement.dataset.k)];
     $('.matrixCell').focus();keyboard('ArrowRight');keyboard('PageDown');
     check(matrixPage===1&&selected()?.offerId==='provision_13'&&selected().case==='cancel','Preserve case column across pages');
     keyboard('PageUp');check(matrixPage===0&&selected()?.offerId==='provision_12'&&selected().case==='cancel','Previous page');
     keyboard('End',true);check(matrixPage===2&&selected()?.case==='capacity'&&selected().offerId==='provision_25','End of the catalog');
     check($('.matrixRow').getAttribute('aria-rowindex')==='26','Correct row number');
     await choose('matrixPlay',document.activeElement.dataset.k);
     check(matrixReplay.trace.id==='provision_25'&&matrixReplay.mode==='capacity','Final result');
     await choose('matrixBack');
     check(selected()?.offerId==='provision_25'&&matrixPage===2,'Reopen the same page');
     await choose('matrixSave');
     check($('#pickSummary').textContent.includes('1 case selected'),'Page selection defaults to displayed results');
     await click('.pickListings summary');await click('#pickAll');edit('matrixPick_cancel',true);edit('matrixPick_restore',true);
     check($('#prompt [data-do=confirm]').disabled&&$('#pickSummary').textContent.includes('Remove 11'),'Reject 75 cases before review');
     await click('#pickPage');check($('#pickSummary').textContent.includes('3 cases selected'),'Limit to current page');
     await choose('cancel');await choose('matrixFlip','-1');
     check(matrixPage===1&&selected()?.offerId==='provision_13','Page button');
     keyboard('Home',true);check(matrixPage===0&&selected()?.offerId==='provision_01','First case');
     edit('matrixSearch','Frost Ward');check($$('.matrixRow').length===5&&!$('.matrixPages'),'Search across pages');
     await choose('matrixSave');edit('matrixPick_success',false);edit('matrixPick_consume_failed',true);
     check($('#pickSummary').textContent.includes('3 cases selected'),'Ignore inapplicable cells');
     await choose('confirm');check($$('.pickReview li').length===3&&$$('.pickReview b').every(b=>b.textContent.includes('Frost Ward')),'Review only matching results');
     await click('.pickReview summary');
     check($('.pickReview details[open] .checkExpectations').textContent.includes('provision_03'),'Inspect the actual expected events before saving');
     await capture('selection');
     await choose('matrixRevise');check($('#matrixPick_consume_failed').checked&&!$('#matrixPick_success').checked&&$('#pickSummary').textContent.includes('3 cases selected'),'Return to the same sparse selection');
     await choose('cancel');edit('matrixSearch','');
     await choose('matrixSave');await click('.pickListings summary');await click('#pickAll');
     edit('matrixPick_cancel',true);edit('matrixPick_consume_failed',true);
     check($('#pickSummary').textContent.includes('63 cases selected'),'25 purchases, 25 cancels and 13 consumption errors');
     await click('.pickListings summary');
     check($('#pickSummary').parentElement.matches('.dialogFoot')&&$('#pickSummary').getBoundingClientRect().bottom<innerHeight,'Selected count must remain visible');
     await capture('all-pages');
     await choose('confirm');await choose('confirm');
     check(caseBook.report.matched===63&&caseBook.suite.checks.at(-1).scenario.offerId==='provision_25','63 exact checks across the catalog');
     const head=caseBook.head;
     await choose('matrixOpen');await choose('matrixSave');edit('matrixPick_restore',true);
     await click('.pickListings summary');await choose('confirm');
     check($('#promptError').textContent.includes('75')&&caseBook.head===head,'Keep duplicates and reject overflow');
     const bounds=$('#promptError .alertLine').getBoundingClientRect(),body=$('#prompt .dialogBody').getBoundingClientRect();
     check(bounds.top>=body.top-1&&bounds.bottom<=body.bottom+1,'Over-capacity guidance hidden outside the scrolling selection');
     await click('#pickNone');check(!$('#promptError').textContent,'Dismiss the outdated limit when revising');
     await choose('cancel');edit('matrixSearch','provision_25');await choose('matrixSave');edit('matrixPick_restore',true);
     await choose('confirm');check($$('.pickReview li').length===1&&$('.matrixPicker p').textContent.includes('1 existing scenario kept'),'Keep existing purchase expectation');
     await choose('confirm');check(caseBook.report.matched===64&&caseIndex===63,'Select new check after deduplication');
     const visibleCheck=()=>{
        const current=$('.caseRow[aria-pressed=true]')?.getBoundingClientRect(),list=$('.testShelf')?.getBoundingClientRect();
        return current&&list&&current.height>0&&current.y>=list.y-1&&current.bottom<=list.bottom+1&&$$('.caseRow[tabindex="0"]').length===1;
     };
     // savedChecksPage queues keepCheckInView on the next frame. Inspect
     // actual geometry after that callback, without scrolling from the test.
     for(let i=0;i<200&&!visibleCheck();i++)await wait(20);
     check(visibleCheck()&&$('.caseRow[aria-pressed=true]').dataset.k==='63','The selected check must scroll into view');
     await capture('complete');
     keyboard('f',true);check(document.activeElement===$('#checkSearch'),'Find saved check');
     edit('checkSearch','provision_25');check($$('.caseRow').length===4&&caseIndex===63&&visibleCheck(),'Filter saved checks by stable ID');
     keyboard('ArrowDown');check(document.activeElement.matches('.caseRow')&&caseIndex===63,'Search moves to selected check');
     keyboard('Home');check(caseIndex===60&&visibleCheck(),'First matching purchase');
     keyboard('ArrowDown');check(caseIndex===61&&$('#caseDetail h2').textContent.includes('Cancel prompt')&&visibleCheck(),'Correct original check after filtering');
     await click('#caseDetail details summary');
     check($('#caseDetail .checkExpectations').textContent.includes('BuyOffer returned false'),'Readable expected events');
     await capture('saved-search');
     edit('checkSearch','missing_test_label');check(!$('.caseRow')&&$('#caseDetail [data-do=caseClearSearch]'),'No stale actions on empty search');
     await choose('caseClearSearch');check($$('.caseRow').length===64&&visibleCheck()&&caseIndex===61,'Recover previous check after clearing');
     keyboard('ArrowDown');keyboard('PageUp');check(caseIndex<61&&visibleCheck(),'Page through the current filter');
     keyboard('End');check(caseIndex===63&&visibleCheck(),'Jump to the last saved result');
     await choose('caseUndo');
     check(caseBook.report.matched===63&&rev===state.revision&&original===JSON.stringify(state.catalog)&&JSON.stringify(traceInput)===before,'Undo the final batch alone');
     sendResult({matrixPages:3,grid:238,optional:13,search:3,added:63,combined:64,undo:63,preservedScenario:true,unchangedDraft:true});
   }
   if(['lab','labcompact','labmedium'].includes(mode)){
     await wait(800);
     const rev=state.revision, original=JSON.stringify(state.catalog);
     const set=async(id,val)=>{edit('i_'+id,val);await idle();};
     await goto('shop');check(shop?.listings.length===8,'All Offers membership');await capture('shelf');
     await choose('labActor');await capture('player');await set('mockCountry','US');await set('mockAge',16);await set('mockPlatform','Xbox');await set('held0',true);await choose('confirm');
     check(shop.listings[0].reasons.includes('already_owned'),'Player ownership');
     await set('labRoute','s:lodge');check(shop.listings.length===3&&shop.listings[0].reasons.includes('already_owned'),'Alternate shared owner');
     await choose('labSelect','base_camp');check(shop.listings[2].comparison.difference===50,'Bundle value');await capture('shop-bundle');
     await set('labMode','duplicate');await choose('labRun');
     check(trace.state==='completed'&&trace.granted===2&&trace.after.north_compass===1,'Duplicate guarded');
     await capture('shop-result');await choose('labCarry');check(shop.listings[2].reasons.includes('already_owned'),'Carry enables ownership gate');
     if(mode==='labcompact')await choose('labBack');
     await choose('labActor');await choose('clearActor');await set('labRoute','direct');await choose('labSelect','prism_shards');
     check(!shop.listings.find(i=>i.id===labSelected).available,'Missing runtime price');
     await set('runtimePrice',800);await choose('labRuntime');await choose('labRun');check(trace.simulatedVBucks===800,'Runtime price override');
     await choose('labTrace');check(page==='bench'&&$('.traceSide').textContent.includes('BuyOffer returned true'),'Actual trace');
     await capture('events');await set('labMode','missing_delta');await choose('labRun');check(trace.granted===0&&trace.state==='awaiting_delta','Response alone');
     await choose('matrixRun');check(testRun.offers===9&&testRun.failed===0&&testRun.blocked===0,'Whole draft matrix '+JSON.stringify(testRun?.cases?.filter(x=>!x.passed).slice(0,1)));
     const retainedPlayer=JSON.stringify(actor),retainedRoute=benchRoute,retainedListing=labSelected;
     const retainedTrace=JSON.stringify(traceInput);
     check(matrixActive()&&$$('.matrixRow').length===9&&$$('.matrixCell').length===81,'Grid must represent each Rust case once');
     check($$('.matrixCell[tabindex="0"]').length===1,'One grid tab stop');
     await capture('matrix-grid');
     const first=$('.matrixCell');first.focus();key(first,'ArrowRight');
     check(document.activeElement.dataset.k==='1'&&$$('.matrixCell[tabindex="0"]').length===1,'Right arrow moved to cancel');
     key(document.activeElement,'End',true);check(document.activeElement===$$('.matrixCell').at(-1),'Last result');
     key(document.activeElement,'Home',true);check(document.activeElement===first,'First result');
     key(document.activeElement,'f',true);check(document.activeElement===$('#matrixSearch'),'Search shortcut');
     edit('matrixSearch','prism_shards');await idle();check($$('.matrixRow').length===1&&$('.matrixListing').textContent.includes('Prism'),'Find by key');
     const fromSearch=Number($('.matrixCell').dataset.k);
     await choose('matrixPlay',String(fromSearch));
     check(matrixReplay.trace.offer.price===800&&matrixReplay.trace.id==='prism_shards','Filtered result maps back to correct fixture');
     await choose('matrixBack');check($('#matrixSearch').value==='prism_shards'&&document.activeElement?.dataset.k===String(fromSearch),'Restore search and cell focus');
     await choose('matrixFilter','held');check(!$('.matrixCell')&&$('[data-do=matrixReset]'),'Empty results recovery');
     await choose('matrixReset');check($$('.matrixCell').length===81&&!$('#matrixSearch').value,'All cases recovered');
     await choose('matrixPlay','1');
     check(JSON.stringify(actor)===retainedPlayer&&benchRoute===retainedRoute&&labSelected===retainedListing,'Matrix replay replaced the active player or scenario');
     check(matrixReplay.trace.state==='not_completed'&&matrixReplay.trace.outcome==='cancel'&&retainedTrace===JSON.stringify(traceInput),'Independent cancellation trace');
     await capture('matrix');
     await choose('matrixEdit');await choose('cancel');
     check(matrixActive()&&matrixReplay.mode==='cancel'&&JSON.stringify(actor)===retainedPlayer,'Declined replay import');
     await choose('matrixBack');
     const capacityIndex=testRun.cases.findIndex(c=>c.case==='capacity');
     await choose('matrixPlay',String(capacityIndex));
     check($('#matrixTitle').textContent==='Inventory at capacity'&&matrixReplay.trace.state==='blocked'&&JSON.stringify(actor)===retainedPlayer,'Synthetic capacity never carried automatically');
     const inv=()=>$$('.invCompare .invTrial');
     check(inv().length===2&&inv()[0].textContent.includes('0 of 1 held')&&inv()[0].textContent.includes('1 granted')&&
        inv()[1].textContent.includes('1 of 1 held')&&inv()[1].textContent.includes('0 granted')&&
        inv()[1].textContent.includes('Already owned'),'Compare the same offer at both inventories');
     check(inv().every(el=>el.scrollWidth<=el.clientWidth+2&&el.getAttribute('aria-label').includes('granted')),'Readable inventory results');
     await click('.invTrial:first-child');
     check(matrixReplay.trace.state==='completed'&&matrixReplay.trace.granted===1&&inv()[0].getAttribute('aria-pressed')==='true','Buy trace on the same listing');
     await capture('matrix-available');
     await click('.invTrial:last-child');
     check(matrixReplay.trace.state==='blocked'&&matrixCursor===capacityIndex&&retainedPlayer===JSON.stringify(actor)&&
        retainedTrace===JSON.stringify(traceInput)&&state.revision===rev,'Inspect inventory without changing the player or catalog');
     await choose('caseKeep');check($('#caseName').value.includes('Inventory at capacity'),'Name uses the actual fixture');await choose('cancel');
     await choose('matrixBack');await choose('matrixSave');
     const initialBook=caseBook.head;
     check(document.activeElement?.id==='question'&&$('#matrixPick_success').checked&&$('#pickSummary').textContent.includes('9 cases selected'),'Save picker defaults to passing purchases');
     edit('matrixPick_cancel',true);
     check($('#pickSummary').textContent.includes('18 cases selected'),'Resolved passing coordinates');
     await capture('matrix-pick');
     await choose('confirm');
     check(document.activeElement?.id==='question'&&$$('.pickReview li').length===18&&caseBook.head===initialBook,'Review is pending');
     key(document.activeElement,'Enter');await idle();
     check($('#prompt').open&&caseBook.head===initialBook,'Repeated Enter must not approve a batch');
     await capture('matrix-review');
     await choose('matrixRevise');
     check(!matrixApproval&&$('#matrixPick_cancel').checked&&$('#pickSummary').textContent.includes('18 cases selected')&&caseBook.head===initialBook,'Back restores outcomes and dismisses approval');
     await choose('confirm');await choose('cancel');
     check(!matrixApproval&&caseBook.head===initialBook,'Dismissal clears approval');
     await choose('matrixSave');
     check(caseBook.head===initialBook&&caseBook.report.total===0,'Canceled review leaves the original set');
     for(const el of $$('.pickModes input'))edit(el.id,true);
     check($('#prompt [data-do=confirm]').disabled&&$('#pickSummary').textContent.includes('64 cases'),'Selection limit');
     await click('.pickListings summary');await click('#pickNone');
     check($('#prompt [data-do=confirm]').disabled,'No listings selected');
     edit('matrixPick_success',false);edit('matrixPick_success',true);
     await click('#pickAll');
     for(const el of $$('.pickModes input'))edit(el.id,['success','cancel'].includes(el.value));
     check(!$('#prompt [data-do=confirm]').disabled,'Corrected selection');
     await choose('confirm');await choose('confirm');
     check(casePage&&caseBook.report.matched===18&&caseBook.canUndo&&state.revision===rev&&caseIndex===0,'18 cases in one save');
     check(caseBook.suite.checks.some(x=>x.scenario.offerId==='prism_shards'&&x.expected.simulatedVBucks===800),'Runtime price saved from the correct player');
     await capture('matrix-saved');
     const afterBatch=caseBook.head;
     await choose('matrixOpen');edit('matrixSearch','prism_shards');await choose('matrixSave');
     check($('#pickSummary').textContent.includes('1 case selected'),'Search limits the selection');
     await choose('confirm');check($('#question').textContent==='Already saved'&&caseBook.head===afterBatch,'No duplicate expectations');
     await choose('confirm');await choose('caseUndo');
     check(casePage&&caseBook.report.total===0&&!caseBook.canUndo&&state.revision===rev,'One undo for all 18 additions');
     check(JSON.stringify(actor)===retainedPlayer&&JSON.stringify(traceInput)===retainedTrace,'Save never replaced the active scenario');
     await choose('casePage','run');check(trace.state==='awaiting_delta'&&$('#i_runtimePrice').value==='800','Previous trace and input retained');
     await set('runtimePrice',850);await goto('audit');
     check($('#prompt').open&&$('#question').textContent.includes('runtime')&&page==='bench','Leaving requires review of pending values');
     await choose('cancel');check($('#i_runtimePrice').value==='850','Stay and edit pending runtime price');
     await choose('matrixRun');
     check(!matrixActive()&&$('#alert').textContent.includes('Set inputs')&&$('#i_runtimePrice').value==='850','Unapplied runtime input protected');
     await choose('clearError');await choose('resetRuntime');
     check($('#i_runtimePrice').value==='800'&&actor.prices.prism_shards===800&&!$('#runtime[data-changed]')&&!!testRun,'Reset only discards the pending value');
     await set('runtimePrice',850);await set('runtimePrice',800);check(!$('#runtime[data-changed]'),'Untouched runtime inputs need no prompt');
     await set('runtimePrice',850);await choose('labRuntime');
     check(actor.prices.prism_shards===850&&!testRun,'Applied price invalidates previous results');
     await choose('matrixOpen');check($('.matrixIntro')&&!$('.matrixGrid'),'No stale result after new inputs');
     await set('scopeOne',true);await set('matrixItem','prism_shards');await choose('matrixRun');
     check(testRun.offers===1&&testRun.cases.every(c=>c.offerId==='prism_shards'&&c.scenario.prices.prism_shards===850),'One-listing scope');
     await set('scopeOne',false);await choose('casePage','run');
     await set('labItem','base_camp');await set('benchRoute','s:lodge');await choose('labShowStore');
     check(page==='shop'&&labStore==='lodge'&&delivery==='store'&&labSelected==='base_camp'&&shop.listings.length===3,'Preview the selected focused storefront');
     await choose('labToBench');check(benchRoute==='s:lodge'&&!matrixActive(),'Store-to-bench route');
     const outside=rows.find(r=>!shop.listings.some(x=>x.id===r.id));
     await set('labItem',outside.id);await choose('labShowStore');
     check($('#prompt').open&&page==='bench'&&benchRoute==='s:lodge','Absent listing needs explicit route switch');
     await choose('cancel');await choose('labActor');await set('held0',true);await choose('confirm');
     await choose('matrixRun');check(testRun.blocked>0,'Player ownership blocks some cases');
     await choose('matrixFilter','held');
     check($$('.matrixCell').length===testRun.blocked&&$$('.matrixCell').every(el=>el.classList.contains('held')),'Show only blocked cases');
     check($('[data-do=matrixSave]').disabled,'Blocked fixtures require individual review');
     await capture('matrix-blocked');
     const fromOwned=$$('.matrixCell').find(el=>{
        const c=testRun.cases[Number(el.dataset.k)];return c.case==='success'&&c.offerId==='weekend';
     });
     check(fromOwned,'Alternate offer blocked with the same pass');
     const ownedKey=fromOwned.dataset.k;
     await choose('matrixPlay',ownedKey);
     check($('#invHint')?.textContent.includes('same inventory')&&$('.invItem')?.textContent.includes('Expedition Pass')&&$('#matrixTitle')?.textContent==='Buy attempt','Same held item on an alternate');
     check($('.traceHeader small').textContent.includes('Buy attempt')&&$('.traceSummary').textContent.includes('Already owned'),'Describe the blocked attempt in the trace');
     await capture('matrix-owned');
     await choose('caseKeep');
     check($('#caseName').value.includes('Buy attempt')&&$('.savePreview').textContent.includes('0 granted'),'Save the blocked observation without labeling it a purchase');
     await choose('cancel');
     await click('.invTrial:last-child');await choose('matrixBack');
     check(document.activeElement?.dataset.k===ownedKey&&matrixPane==='held','Return to the same filtered cell after comparing a hidden result');
     await choose('matrixPlay',$('.matrixCell').dataset.k);
     check(matrixReplay.trace.state==='blocked'&&matrixReplay.trace.reasons.length>0,'Blocked reason shown');
     await choose('matrixBack');await choose('matrixFilter','all');
     await choose('matrixPlay','1');await choose('matrixEdit');await choose('confirm');
     check(!matrixActive()&&trace.outcome==='cancel'&&labSelected==='expedition_pass'&&!testRun,'Explicitly load a scenario');
     await choose('labActor');await choose('clearActor');
     await goto('audit');check(report.comparisons[0].difference===50,'Audit totals');await capture('findings');
     await choose('auditTab','value');await capture('value');await choose('auditTab','graph');
     await set('graphFocus','offer:base_camp');check($$('.graphNode').length===5,'Two stores and two contents');await capture('graph');
     await choose('graphNode','offer:north_compass');await click('.graphCenter [data-do="fix"]');
     check(page==='offers'&&chosen==='north_compass'&&$('#offerName')?.value==='Northstar Compass','Dependency jump to inspector');
     check(state.revision===rev&&original===JSON.stringify(state.catalog),'Simulation mutated the draft');
     await goto('settings');const initialTheme=state.theme;
     $('[data-do=theme][data-k=light]').click();
     check(job?.previewTheme==='light'&&state.theme===initialTheme&&document.documentElement.dataset.theme==='light','Light preview before native reply');
     await idle();check(state.theme==='light'&&!job,'Theme written');
     await goto('shop');await set('labRoute','all');await capture('shop-light');
     await goto('audit');await capture('graph-light');
     await goto('bench');await capture('bench-light');await choose('matrixRun');await capture('matrix-light');
     await choose('matrixSave');await capture('matrix-pick-light');await choose('cancel');
   }
   if(['review','reviewcompact'].includes(mode)){
     await wait(850);const start=state.revision;
     const open=JSON.stringify(state.catalog);
     await goto('changes');check(!review.changes.length,'Expected unchanged catalog');await capture('unchanged');
     await choose('batchPrices');await choose('selectPrices','all');edit('i_batchAmount',-550);await choose('confirm');
     check($('#promptError').textContent.includes('V-Bucks')&&start===state.revision,'Atomic refusal');
     check($$('.choosePrice.outside').length>0&&$('#i_batchAmount').value==='-550','Show out-of-range rows');
     await capture('batch-invalid',true);
     edit('i_batchAmount',50);
     check(!$('#promptError').textContent&&!$('.choosePrice.outside')&&$('#priceGuidance').textContent.includes('Allowed change'),'Corrected amount left an old warning');
     check(['transparent','rgba(0, 0, 0, 0)'].includes(getComputedStyle($('#batchSearch')).backgroundColor)&&$('.batchSearch').clientHeight>=34,'Batch filter needs the same surface and control height as Search');
     await capture('batch-select');
     edit('batchSearch','weekend');
     check($$('.choosePrice:not([hidden])').length===1&&$('#selectedPriceCount').textContent.includes('8 hidden'),'Filter batch should preserve selection');
     key($('#batchSearch'),'Enter');await idle();
     check($('#question').textContent==='Edit prices','Typing a query must not submit the batch');
     await choose('selectPrices','none');
     check($$('.choosePrice input:checked').length===8,'Clear shown must preserve hidden selections');
     edit('batchSearch','nothing matches this value');check(!$('.batchEmpty').hidden&&$('[data-do="selectPrices"]').disabled,'No-result state');
     key($('#batchSearch'),'Escape');check($('#prompt').open&&$('#batchSearch').value==='','First Escape clears a search');
     edit('batchSearch','weekend');edit('i_batchAction','set');edit('i_batchAmount',900);
     await choose('confirm');
     check($('#question').textContent==='Review batch'&&start===state.revision,'Dry-run filtered selection');
     check(document.activeElement.id==='question','Do not inherit the prior confirm action');
     key(document.activeElement,'Enter');await idle();
     check(start===state.revision&&$('#question').textContent==='Review batch','Enter at review title must not apply');
     await choose('revisePrices');
     check($('#question').textContent==='Edit prices'&&document.activeElement.id==='i_batchAmount'&&$('#i_batchAmount').value==='900'&&$('#i_batchAction').value==='set','Return to amount and preserve price mode');
     check($('#batchSearch').value==='weekend'&&$$('.choosePrice input:checked').length===8&&$('#selectedPriceCount').textContent.includes('8 hidden')&&!$('.choosePrice:not([hidden]) input').checked,'Restore all hidden selections');
     check(state.revision===start&&!review.modified,'Back must not apply a batch');
     await choose('selectPrices','all');edit('i_batchAction','adjust');edit('i_batchAmount',50);
     await choose('confirm');
     check($('#question').textContent==='Review batch'&&start===state.revision,'Dry-run batch');
     await capture('batch-preview');await choose('confirm');await idle();
     check(review.modified===9&&review.timeline.length===1&&itemById('weekend').priceVBucks===600,'All offers updated');
     await capture('comparison');await choose('reviewTab','verse');check(review.verse.added>0&&review.verse.metadataChanged,'Code diff');await capture('verse-changes');
     await choose('reviewTab','timeline');await capture('timeline');
     key(document.body,'z',true);await idle();check(open===JSON.stringify(state.catalog)&&state.canRedo,'Whole batch undo');
     key(document.body,'y',true);await idle();check(itemById('base_camp').priceVBucks===900&&review.timeline.length===3,'Replayed draft');
     await choose('reviewTab','catalog');await goto('audit');check(report.comparisons[0].difference===100,'Audit uses new prices');
     await goto('settings');await choose('theme','light');await goto('changes');await capture('comparison-light');
     await choose('undo');check(open===JSON.stringify(state.catalog),'Restored all identities');
   }
   if(mode.startsWith('developer')){
     check(state.mode==='project'&&state.managed&&state.agent==null,'Expected offline project');await wait(850);
     const rev=state.revision;
     await goto('settings');edit('i_workflowSetting',false);await idle();
     check(!state.projectOptions.workflow&&state.revision===rev&&!state.changed,'Local compile choice changed project data');
     await capture('workflow-disabled');
     await goto('editor');check($('button.btn[data-do="compile"]').disabled,'Compile ignores local preference');
     key(document.body,'F7');await idle();check(!$('#prompt').open&&!state.editor,'F7 must stay offline');
     await goto('settings');edit('i_workflowSetting',true);await idle();check(state.projectOptions.workflow,'Restore compile preference');
     await goto('editor');await capture('offline');
     await choose('inspectLog');check(connectionLog[0].report.state==='opened'&&!state.editor,'Local log must never connect');await capture('log');
     await choose('inspectReply');check(connectionLog[0].report.errors===1&&!state.editor,'Saved build error');await capture('error');
     await choose('showSourceLine','1');
     if(state.os==='linux'){
       for(let i=0;i<100&&!$('.linkedError');i++)await wait(20);
     }
     check(page==='verse'&&$('.linkedError')?.dataset.n==='1','Linked diagnostic');await capture('jump');
     await goto('editor');await choose('editorTab','history');check($$('.eventFeed button').length===2,'Two saved receipts');await capture('history');
     await choose('showReceipt','1');check($('.receipt')?.textContent.includes('Project opened'),'Review project event');
     await choose('doctor');check(!diagnosis.includes('Pine')&&!diagnosis.includes(state.source)&&JSON.parse(diagnosis).studio.editor==='unchecked','Support report leaked');await capture('doctor');await choose('cancel');
     await goto('agents');await choose('recipe','qa');await capture('qa');
     edit('i_port',0);await choose('enableAgent');await choose('confirm');check(state.agent?.url.startsWith('http://127.0.0.1:')&&state.agent.revision,'No project endpoint');
     check(JSON.parse(agentConfig()).mcpServers['utm-mcp'].url===state.agent.url&&/\/mcp\/project\/[a-f0-9]{24}$/.test(state.agent.url),'Project-scoped config');await capture('active');
     edit('i_config','legacy');check(JSON.parse(agentConfig()).mcpServers['utm-mcp'].url===state.agent.legacyUrl&&state.agent.legacyUrl.endsWith('/mcp'),'Legacy config');
     edit('i_config','toml');check($('#agentConfig').textContent.includes(state.agent.url)&&agentConfig().startsWith('[mcp_servers.'),'TOML export');
     edit('i_config','vscode');check(JSON.parse(agentConfig()).servers['utm-mcp'].type==='http','VS Code config');
     await goto('settings');await choose('theme','light');await goto('agents');await capture('clients');
     await choose('stopAgent');check(state.agent===null&&state.revision===rev,'Endpoint shutdown changed draft');
     await goto('editor');await choose('editorTab','latest');await capture('error-light');
     if(state.os==='windows'){
       await choose('toggleMonitor');await choose('cancel');
       check(!state.monitor.enabled&&!state.editor,'Cancelling must not probe');
       await choose('toggleMonitor');await choose('confirm');
       for(let i=0;i<80&&!state.monitor.paused;i++)await wait(75);
       check(!state.monitor.enabled&&!!state.monitor.paused&&!checkedNow()&&state.editor?.ok===false,'Isolated monitor must pause without editor access '+JSON.stringify(state.monitor));
       await capture('monitor-paused');
       await choose('verifyAssets');await choose('cancel');check(!textureReceipt,'Cancellation must not confirm assets');
     }
   }
   if(mode.startsWith('artwork')){
    await wait(750);const start=state.revision,first=chosen,initial=JSON.stringify(state.catalog);
    if(!wide())await choose('select',first);
    const historic=projectThumbnail(selected());
    check(selected().iconTexture==='Icons.Pass'&&historic.startsWith('data:image/png;')&&!personalThumbnail(selected())&&historic===thumbnail(selected()),'Show the 4.x project preview');
    await choose('artwork');
    check($('.projectThumbnail')&&!$('#prompt [data-do=iconClear]'),'Project preview is read-only');
    await choose('projectPreviews',first);
    check($('.projectThumbnail')?.src===historic&&state.revision===start&&projectImages.size===1,'Reload the referenced PNG only');
    await capture('choices');
    await choose('placeholder');check(prepared.width===256&&prepared.alpha&&prepared.target.endsWith('UTM_PlaceholderIcon'),'Legacy placeholder');
    await capture('placeholder');await choose('cancel');check(prepared===null,'Released preview');
    await choose('artwork');await choose('iconPick');
    check(prepared.width===1000&&prepared.widthOut===1024&&prepared.adjusted,'Expected artwork resize');
    await capture('review');await choose('iconExport');check($('#prompt').open,'Remain in review after export');
    if(state.os==='windows'){
      await choose('reviewImport');check($('#question').textContent.includes('Content'),'Requires explicit approval');await capture('confirm');
    }else check(!$('[data-do=reviewImport]'),'Wine import offered without verified project identity');
    await choose('cancel');
    await choose('artwork');await choose('iconPick');await choose('confirm');
    check(gallery.has(first)&&thumbnail(selected())!==historic&&thumbnail(selected())===personalThumbnail(selected())&&$('.hero img')&&start===state.revision&&JSON.stringify(state.catalog)===initial,'Pinned preview must not write a draft');await capture('local');
    await goto('shop');check($('.realArt img'),'Uses custom artwork on storefront');await capture('shop');
    await goto('projects');await choose('iconPick','');await choose('confirm');check($('.coverImage'),'Project cover');
    await capture('project');await choose('reload');check(gallery.has('')&&gallery.has(first),'Reopen artwork');
    if(!wide())await choose('select',first);
    await choose('artwork');await choose('iconClear',first);await choose('confirm');check(!gallery.has(first)&&thumbnail(selected())===historic,'Show original project preview after removal');
    await goto('shop');check([...document.querySelectorAll('.realArt img')].some(img=>img.src===historic),'Restored storefront artwork');await capture('restored');
    await goto('projects');await choose('iconClear','');await choose('confirm');check(!gallery.size&&JSON.stringify(state.catalog)===initial,'Clear cover without changing draft');
    await goto('settings');await choose('theme','light');await goto('projects');await capture('projects-light');
   }
   if(mode.startsWith('settings')){
      await wait(830);const rev=state.revision,startWidth=innerWidth;
      await goto('settings');await capture('preferences');
      await choose('appearance','motion.reduced');check(document.documentElement.dataset.motion==='reduced','Motion preference');
      await choose('appearance','density.compact');await choose('theme','light');await capture('light');
      await choose('appearance','zoom.125');await wait(470);check(state.runtime.zoom===125,'System web view rejected 125%');
      await capture('settings-125');
      await goto('offers');await capture('compact-list');
      if(!wide())await choose('select',chosen);
      edit('offerName','Remember while zooming');
      key($('#offerName'),'+',true);await idle();await wait(350);
      check(state.runtime.zoom===150&&pending&&$('#offerName').value==='Remember while zooming','Zoom lost input');
      await capture('edit-150');
      key($('#offerName'),'0',true);await idle();await wait(350);
      check(state.runtime.zoom===100&&pending&&$('#offerName').value==='Remember while zooming','Reset zoom lost input');
      await choose('reset');
      await goto('settings');
      await choose('updates');await choose('readPin');
      edit('i_pin','0'.repeat(64));await choose('confirm');check($('#promptError').textContent.includes('independent SHA-256'),'Bad digest accepted');
      edit('i_pin',pin);await choose('confirm');check($('#question').textContent==='Verified local files'&&$('#prompt').textContent.includes(pin),'Package identity');
      await capture('review');await choose('cancel');
      await choose('updates');check(!$('#selectedDesktop'),'Cancelled review should not select a build');
      await choose('readPin');edit('i_pin',pin);await choose('confirm');await choose('confirm');
      check($('#question').textContent==='Private copy ready','Missing staging approval');
      await choose('confirm');check($('#selectedDesktop')?.textContent.includes(pin),'Missing staged proof');
      await choose('rollbackPackage');await choose('confirm');
      check(!$('#selectedDesktop')&&state.revision===rev&&!state.dirty,'Recovery affected the project');
      await capture('rolled-back');
      await choose('cancel');await choose('appearance','motion.system');await choose('theme','dark');
      check(state.appearance.density==='compact'&&innerWidth>=Math.min(612,startWidth-4),'Lost view preferences');
   }
   if(mode.startsWith('incoming')){
      const arrival=async file=>{
        post('simulateDrop',{file});
        for(let i=0;i<60&&!fileOffer&&!snapshot('incoming').errors;i++)await wait(35);
        check(!!fileOffer=== (file!=='forbidden'),'Unexpected file handoff '+file+' '+$('#alert').textContent);
      };
      const find=async q=>{
         key(document.body,'k',true);await idle();
         check(document.activeElement.id==='queryAll'&&$('#navigator').open,'Quick find not focused');
         edit('queryAll',q);
      };
      const pick=async()=>{key($('#queryAll'),'Enter');await idle();};
      await wait(730);const start=state.revision;
      await find('pass');await capture('finder');
      key($('#queryAll'),'ArrowDown');check($('#queryAll').getAttribute('aria-activedescendant')==='result-1','Finder arrow navigation');
      edit('queryAll','nothing matches this phrase');check(!results.length&&!$('#queryAll').hasAttribute('aria-activedescendant'),'Empty quick find');
      key($('#queryAll'),'Escape');check(!$('#navigator').open,'Escape closes finder');
      await find('trail_crate');await pick();check(chosen==='trail_crate'&&document.activeElement.id==='offerName','Open by Verse key');
      await arrival('forbidden');check(snapshot('incoming').errors.includes('Drop a UEFN'),'Missing file restriction');clearError();
      await arrival('image');await capture('target');await choose('acceptDrop','icon');
      check(prepared?.id===chosen&&prepared.width===1000,'Dropped thumbnail');await choose('cancel');
      check(!prepared&&state.revision===start,'Cancelled PNG changed catalog');
      edit('offerName','Keep my work');await wait(400);
      await arrival('invalid');await choose('acceptDrop','open');await choose('cancel');
      check(pending&&$('#offerName').value==='Keep my work'&&!$('#prompt').open,'Cancelled switch lost input');
      await arrival('invalid');await choose('acceptDrop','open');await choose('confirm');
      check(pending&&$('#offerName').value==='Keep my work'&&$('#inlineError').textContent.includes('bundles[0].items[1]'),'Damaged catalog cleared input or missed path');
      await capture('preserved',true);await choose('reset');clearError();
      await arrival('patch');await capture('json');await choose('acceptDrop','patchPlan');
      check(state.revision===start&&$('#question').textContent==='Review batch','Dropped patch bypassed preview');
      await choose('confirm');await idle();check(itemById('trail_crate').priceVBucks===600&&review.modified===1,'Patch application');
      await choose('undo');await idle();check(itemById('trail_crate').priceVBucks===500,'Undo patch');
      await find('Lodge');edit('queryAll','lodge');await pick();check(page==='stores'&&currentStore.id==='lodge','Storefront jump');
      await goto('settings');await choose('theme','light');await find('price');await capture('prices-light');key($('#queryAll'),'Escape');
      await arrival('log');await choose('acceptDrop','inspectLog');check(page==='editor'&&connectionLog[0].report.state==='opened'&&!state.editor,'Offline log connected the editor');
      await arrival('project');await choose('acceptDrop','open');
      if($('#prompt').open)await choose('confirm');
      check(state.mode==='project'&&state.label==='PineRidge'&&!state.editor&&!state.changed,'Project drop');
      await find('pine');await capture('recent');key($('#queryAll'),'Escape');await idle();
      await arrival('legacy');await choose('acceptDrop','open');
      check(state.mode==='catalog'&&state.targetFile==='AlpineShop.verse'&&!state.managed&&!state.editor&&state.binding,'4.6.1 standalone preset lost its target or binding');
      check(state.catalog.retiredVerseKeys.includes('old_pass')&&!state.projectOptions.workflow,'4.6.1 retired key or local compile preference lost');
      await goto('settings');await capture('preset');
      await goto('verse');await idle();
      check(code?.verse?.startsWith('# AlpineShop.verse\n')&&code.verse.includes('AllOffersStore_OpenButtons'),'Preset produced the wrong file');
      await capture('preset-verse');
      await arrival('oldFill');await choose('acceptDrop','open');
      await goto('bundles');await choose('select','dynamic');
      check($('#i_dynamicOffer').value==='fixed'&&state.validation.valid,'Legacy quantity bundle treated as runtime price');
      await choose('section','Contents');
      check($('#i_items_0_quantityBehavior')?.value==='fill-to-max'&&$('#i_items_0_quantity').disabled,'Missing legacy fill setting');
      await capture('fill');
      edit('i_items_0_quantityBehavior','fixed');await choose('apply');
      check(!selected().dynamicOffer&&!selected().items[0].quantityBehavior&&state.validation.valid,'Old marker survived fixed quantity');
      await choose('undo');
      check(selected().items[0].quantityBehavior==='fill-to-max'&&Object.keys(selected().dynamicOffer).length===0,'Undo lost legacy bundle');
      await goto('verse');await idle();check(code?.verse?.length>64000,'Missing legacy Verse');
   }
   if(mode.startsWith('checks')){
     await wait(570);
     check(!state.validation.valid&&state.validation.issues.length===2,'Expected two repairable errors '+JSON.stringify(state.validation));
     await goto('checks');
     await capture('queue');
     await choose('checkFilter','advice');check($$('.checkLine').length===2,'Review filter');
     const reviewRevision=state.revision;
     await choose('markWarning');
     check($$('.checkLine').length===1&&state.validation.warnings.length===2&&state.validation.issues.length===2&&!state.validation.valid,'Warning mark changed validation');
     await choose('checkFilter','reviewed');check($$('.checkLine').length===1,'Review history');
     await capture('reviewed');
     await choose('unmarkWarning');check(checkFilter==='advice'&&$$('.checkLine').length===2&&state.revision===reviewRevision,'Restore finding');
     await choose('checkFilter','errors');check($$('.checkLine').length===2&&!$('[data-do="markWarning"]'),'Blocking findings cannot be dismissed');
     await choose('fix','pass');check(document.activeElement.id==='price','Price jump');
     await capture('price');
     const lintEdit=async(id,value,delay)=>{
       const previous=lintValue;
       edit(id,value);
       if(state.os!=='linux'){await wait(delay);return;}
       // Wait for a fresh response to the debounced edit, even on a busy compositor.
       for(let i=0;i<250;i++){
         if(lintId===chosen&&lintValue&&lintValue!==previous)return;
         await wait(20);
       }
       check(false,'No fresh lint response for '+id);
     };
     await lintEdit('price',450,470);
     check(pending&&state.validation.issues.length===2&&inspectorReport().issues.length===1,'Live lint changed draft or missed fix');
     await choose('apply');check(state.validation.issues.length===1&&selected().priceVBucks===450,'Partial repair');
     await choose('returnChecks');await choose('fix','alt');
     check(document.activeElement.id==='i_durationDescription','Duration jump');
     await lintEdit('i_durationDescription','48 hours from activation',540);
     check(!$('#copyBudget').hidden&&inspectorReport().valid,'Missing generated length');
     await capture('duration');
     await choose('apply');check(state.validation.valid,'Last repair');
     await choose('returnChecks');await capture('ready');
     await choose('fix','box');check(section==='Rules'&&document.activeElement.id==='i_flags_paidRandomItemOdds','Disclosure jump');
     edit('i_flags_paidRandomItemOdds','Rope 75%, Lantern 25%');await choose('apply');
     check(state.validation.warnings.length===1,'Advisory disclosure');
     await goto('bundles');await choose('select','kit');
     edit('i_dynamicOffer','runtime');await choose('apply');
     check($('#prompt').textContent.includes('Base Camp')&&$('#prompt').textContent.includes('All Offers'),'Missing change scope');
     await capture('direct');
     await choose('cancel');check(listed(selected()),'Cancel must retain listing');
     await choose('apply');await choose('confirm');
     check(!listed(selected())&&!fixedStores(selected()).length,'runtime bundle left in store');
     await choose('undo');check(listed(selected())&&fixedStores(selected()).length===2,'atomic undo');
     await goto('settings');await choose('theme','light');await goto('checks');await capture('light');
     check(state.validation.valid&&state.validation.warnings.length===1,'Undo crossed operations');
     await goto('verse');check(code.verse.includes('48 hours from activation'),'Missing disclosure from Verse');
   }
   if(mode==='compact'){
     await wait(750);
     await capture('small');
     await choose('select','prism_shards');await capture('small-inspector');
     await choose('section','Rules');await capture('small-rules');
     await choose('back');await choose('newOffer');await capture('small-create');await choose('cancel');
     for(const id of ['stores','verse','checks','editor','agents','settings','projects','history']){
        await goto(id);await capture('small-'+id);
     }
   }
   sendResult({done:true,mode});
 }catch(e){sendResult({...snapshot('failed'),error:e.message,stack:e.stack?.slice(0,240)});}
}
