// Inject only in the disposable component harness. Exercise actual replay controls and focus.
(async function(){
const get=s=>document.querySelector(s),items=s=>[...document.querySelectorAll(s)];
const frame=()=>new Promise(resolve=>requestAnimationFrame(resolve));
let total=0;
function expect(ok,msg){if(!ok)throw Error(msg);total++;}
function at(i){
 const select=get('#picker');select.selectedIndex=i;select.dispatchEvent(new Event('change'));
}
const before=document.documentElement.dataset.theme;
for(const theme of ['dark','light']){
 document.documentElement.dataset.theme=theme;
 for(let i=0;i<4;i++){
   at(i);
   for(const id of [1,0]){
    get('.invTrials').children[id].click();
    const tab=items('.invTrial')[id];
    const title=get('#matrixTitle');
    expect(tab.getAttribute('aria-pressed')==='true','pressed');
    expect(title.getAttribute('aria-describedby')==='invHint','hint');
    expect(items('.invTrial[aria-pressed=true]').length===1,'one selected');
    expect(items('[data-do=matrixPlay]').length===2,'no duplicate');
    if(i===2)get('.invCompare details').open=true;
    for (const item of items('.invCompare,.invTrials,.invCompare table,.invTrial,.invTrial span,.invTrial b,.invTrial strong')){
      expect(item.scrollWidth<=item.clientWidth+1,'overflow at '+i+' / '+item.tagName+' / '+item.className);
    }
    if(i===3&&id===1)expect(tab.textContent.includes('Failed'),'failure');
    if(i===1)expect(!title.textContent.includes('Successful purchase'),'blocked');
   }
 }
}
at(1);get('.invTrial:last-child').click();await frame();
expect(document.activeElement.id==='matrixTitle','title focus');
get('[data-do=matrixBack]').click();await frame();
expect(document.activeElement.dataset.k==='0','original grid focus');
document.documentElement.dataset.theme=before||'dark';at(0);get('#stats').textContent+='  ·  PASS '+total+' DOM checks';
})().catch(error=>{document.getElementById('stats').textContent='FAIL · '+error.message;throw error;});
