// Main process only. Approval never grants permission to sync or purchase.
const fs=require('node:fs'),path=require('node:path')
const {transition}=require('./transition.cjs')
const {accept}=require('./resume.cjs')
const vault=require('./authorization.cjs')
const {capture}=require('./export.cjs')
async function choose({wc,origin,project,content,root,legacy,packageDir,lane,pin,userData,ask,beforeLaunch,onReview,onNative,detached=false}){
  const fallback={launch:'legacy'}
  try{
    const trust=path.join(userData,'native-approvals')
    fs.mkdirSync(trust,{recursive:true,mode:0o700})
    const prefs=path.join(root,'export','preferences.json')
    const unchanged=async()=>await capture(wc,origin,content)===fs.readFileSync(prefs,'utf8')
    const cfg={project,content,root,legacy,lane,pin,unchanged,beforeLaunch,onWindow:onNative,detached}
    if(fs.existsSync(root)){
      if(!await vault.reopen(trust,cfg))return {...fallback,reason:'unapproved'}
      // An opening record survives a failed or unacknowledged native launch.
      // Never remove the old proof or silently try the same transfer again.
      if(fs.existsSync(path.join(root,'opening.json'))){
        const choice=await ask('A previous transfer did not finish',['Stay in 4.x','Revoke approval'])
        if(choice===1){vault.revoke(trust,cfg);return {...fallback,reason:'revoked'}}
        return {...fallback,reason:'interrupted'}
      }
      const choice=await ask('A reviewed project is available',['Stay in 4.x','Open UTM 5','Revoke approval'])
      if(choice===2){vault.revoke(trust,cfg);return {...fallback,reason:'revoked'}}
      return choice===1?await vault.launch(trust,cfg):fallback
    }
    if(await ask('Review a local copy in UTM 5?',['Stay in 4.x','Review a copy'])!==1)return fallback
    let declined=false
    const proof=await transition({wc,origin,project,content,root,legacy,packageDir,lane,pin,onWindow:onReview,
      onBinding:async(saved,displayed)=>{
        const message=saved?'Keep the storefront buttons in saved Verse?':'Keep the saved Verse without storefront buttons?'
        declined=await ask(message,['Stay in 4.x','Review saved Verse'],{saved,displayed})!==1
        return !declined
      },
      confirm:async()=>{
        declined=await ask('Approve this build for this project?',['Stay in 4.x','Approve and open'])!==1
        return !declined
      }})
    if(proof.launch!=='reviewed'||!await unchanged())return {...fallback,
      reason:declined||proof.reason==='cancelled'?'declined':'review_failed'}
    await vault.persist(trust,cfg,accept(cfg,proof))
    return await vault.launch(trust,cfg)
  }catch{return {...fallback,reason:'verification_failed'}}
}
module.exports={choose}

