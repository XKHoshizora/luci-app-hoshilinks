// SPDX-License-Identifier: GPL-3.0-only
// Keep drafts in this page only. The router owns the deadline and rollback.
const adv={info:null,form:null,base:null,trial:null,request:0,busy:false,
  owner:null,client:null,verify:null,decision:null,message:null,report:null,problem:null,timer:null}
const stacks={gvisor:['gVisor','在用户空间处理 TCP 和 UDP。连接正常时建议保留。'],
  mixed:['Mixed','TCP 使用系统网络栈，UDP 使用 gVisor。需要防火墙兼容。'],
  system:['System','由系统网络栈处理连接。若防火墙不兼容，试用会回退。'],
  mips:['Mips','使用 Mihomo 的 Mips 网络栈。旧版内核可能不支持，应用前会校验。']}
const advCopy=v=>({mtu:String(v.mtu),stack:v.stack,dns:[...v.dns]})
const advActive=t=>!!t&&['testing','confirm','reverting'].includes(t.phase)
const advDirty=()=>adv.form&&adv.base&&JSON.stringify(adv.form)!==JSON.stringify(adv.base)
const advMeter=()=>!!byKey(data.now)?.meter
const advBlock=()=>!data.active?'请先在节点页启用 VPN，再检测或试用设置。':advMeter()?'当前为计量节点。请先切换到非计量线路，避免检测产生费用。':''
function advancedHeader(){
  return btn('advCheck',adv.busy?'检测中…':'测试当前连接','test','',adv.busy||!adv.info||advActive(adv.trial)||advBlock()?'disabled':'')
}
function advancedNavigation(){
  adv.request++
  if(hashPage()!=='advanced'){
    clearTimeout(adv.timer)
    if(!advDirty())adv.info=null
  }
}
function advCompare(current,next){
  const rows=[]
  if(+current.mtu!==+next.mtu)rows.push(`<li><b>MTU</b> ${esc(current.mtu)} → ${esc(next.mtu)} 字节</li>`)
  if(current.stack!==next.stack)rows.push(`<li><b>协议栈</b> ${esc(stacks[current.stack][0])} → ${esc(stacks[next.stack][0])}</li>`)
  if(JSON.stringify(current.dns)!==JSON.stringify(next.dns)){
    rows.push(`<li><b>DNS 服务器</b> ${next.dns.map(d=>`<span>${esc(d)}</span>`).join('')}</li>`)
  }
  return `<ul class="advDiff">${rows.join('')}</ul>`
}
function advValidate(){
  const {mtu,dns,stack}=adv.form
  if(!/^\d+$/.test(mtu)||+mtu<1280||+mtu>1500)return 'MTU 需要是 1280 到 1500 之间的整数。'
  if(!Object.hasOwn(stacks,stack))return '请选择协议栈。'
  if(!dns.length||dns.length>4)return '请设置 1 到 4 个 DNS 服务器。'
  const used=new Set()
  for(const [i,raw] of dns.entries()){
    const s=raw.trim()
    if(!s)return `请填写或移除第 ${i+1} 个 DNS 服务器。`
    const ip=/^\d{1,3}(\.\d{1,3}){3}$/.test(s)&&s.split('.').every(x=>+x<256)
    const ip6=/^[a-f0-9:]+$/i.test(s)&&s.includes(':')
    const secure=/^https:\/\/[a-z0-9.:\[\]-]+\/dns-query$|^tls:\/\/[a-z0-9.:\[\]-]+$/i.test(s)
    if(!ip&&!ip6&&!secure)return `第 ${i+1} 个 DNS 地址格式有误，请使用公网 IP、DoH 或 DoT。`
    if(used.has(s.toLowerCase()))return 'DNS 地址不能重复。'
    used.add(s.toLowerCase())
  }
  return ''
}
function advSection(icon,name,copy,control){
  return `<section class="advRow"><div class="advIntro"><h2>${ic(icon)}${name}</h2><p>${copy}</p></div><div class="advControl">${control}</div></section>`
}
function advAdjust(){
  if(page!=='advanced'||!$('advApply'))return
  const error=advValidate(),changed=advDirty(),mtu=Number(adv.form.mtu)
  $('advApply').disabled=!!error||!changed||!!advBlock()||adv.busy
  $('advDiscard').disabled=!changed||adv.busy
  $('advError').textContent=changed?error:''
  $('advError').hidden=!changed||!error
  $('advProblem').hidden=!!error||mtu<=adv.info.links.recommended
  $('advStackHelp').textContent=stacks[adv.form.stack][1]
  $('advUse').disabled=mtu===adv.info.links.recommended
  $('advChanged').textContent=changed?'有未应用的修改':'未修改'
  $('advChanged').classList.toggle('modified',!!changed)
  $('advMtu').setAttribute('aria-invalid',!!error&&error.startsWith('MTU')?'true':'false')
}
function advReport(){
  if(adv.report?.phase==='attention')adv.message=null
  if(adv.message)return `<p class="advNotice ${adv.message.bad?'bad':'good'}" role="status">${ic(adv.message.bad?'info':'check')}${esc(adv.message.text)}</p>`
  const t=adv.report
  if(!t)return ''
  const bad=t.phase!=='saved'
  return `<p class="advNotice ${bad?'bad':'good'}" role="status">${ic(bad?'info':'check')}<span>${esc(t.message)}${t.phase==='rolledBack'?'，已回退到原设置':''} · ${esc(fmtTime(t.at))}</span></p>`
}
function advRender(){
  if(page!=='advanced'||!adv.info)return
  renderHeader()
  if(advActive(adv.trial)){advTrialView();return}
  const {links,backup,current}=adv.info,form=adv.form,problem=advBlock()
  const mtuRefs=[['主网桥',links.lan],['上联',links.wan]].filter(x=>x[1]).map(([n,m])=>n+' '+m).join(' · ')
  const choice=Object.entries(stacks).map(([k,[label]])=>`<label><input type="radio" name="advStack" value="${k}" ${form.stack===k?'checked':''}><span>${label}</span></label>`).join('')
  const dns=form.dns.map((item,i)=>`<div class="advDnsRow"><span class="advNum" aria-hidden="true">${i+1}</span><textarea rows="1" class="input" id="advDns${i}" data-index="${i}" maxlength="290" inputmode="url" spellcheck="false" autocapitalize="off" autocomplete="off" aria-label="DNS 服务器 ${i+1}" placeholder="https://dns.example.org/dns-query">${esc(item)}</textarea>${iconBtn('advRemove:'+i,'移除第 '+(i+1)+' 个 DNS 服务器','close',form.dns.length===1)}</div>`).join('')
  const backupLine=backup?`${esc(fmtTime(backup.at))} · MTU ${backup.settings.mtu} · ${esc(stacks[backup.settings.stack][0])} · ${backup.settings.dns.length} 个 DNS`:'首次保留新配置后，可从这里恢复上一版。'
  $('panel').innerHTML=`<div class="advWrap">${advReport()}${problem?`<div class="advNotice" role="status">${ic('info')}<span>${esc(problem)} <a class="link" href="#nodes">前往节点页</a></span></div>`:''}
    <div class="advStrip">
      <span class="advLive">${ic('shield')}${data.active?'当前生效':'已保存'}</span>
      <span>MTU <b>${current.mtu}</b></span><span>${esc(stacks[current.stack][0])}</span><span>${current.dns.length} 个 DNS</span>
      <span class="advChange" id="advChanged"></span>
    </div>
    <fieldset class="advForm" ${adv.busy?'disabled':''} aria-label="隧道参数">
    ${advSection('packet','隧道 MTU','只调整 VPN 的单包大小，范围为 1280 到 1500 字节。',`
      <div class="advMtuRow"><label class="advMtuField"><input aria-label="隧道 MTU" class="input" type="number" inputmode="numeric" min="1280" max="1500" step="1" id="advMtu" value="${esc(form.mtu)}" aria-describedby="advHint"><span>字节</span></label>
      <button type="button" id="advUse" class="btn sm" data-act="advUse">使用推荐值 ${links.recommended}</button></div>
      <p id="advHint" class="advSmall">${esc(mtuRefs||'暂未读取到接口 MTU，使用保守建议值')} · 推荐 ${links.recommended}</p>
      <p class="advCaution" id="advProblem" hidden>高于推荐值，部分网页可能无法打开。</p>`)}
    ${advSection('feeds','协议栈','选择 Mihomo 处理隧道流量的方式。',`<div class="advOptions" role="radiogroup" aria-label="VPN 协议栈">${choice}</div><p class="advSmall" id="advStackHelp"></p>`)}
    ${advSection('resolver','DNS 服务器','解析公网域名。局域网与节点域名沿用原设置。',`
      <div class="advDnsList">${dns}</div><div class="advDnsAdd">${btn('advAdd','添加服务器','plus','sm',form.dns.length===4?'disabled':'')}<span>${form.dns.length} / 4</span></div>
      <p class="advSmall">支持标准 DoH、DoT 和公网 IP。直接填写 IP 时使用明文 DNS。</p>`)}
    <div class="advBackup">
      <div><h3>${ic('history')}上一次备份</h3><p>${esc(backupLine)}</p></div>
      ${btn('advRestore','载入备份','history','sm',backup?'':'disabled')}
    </div></fieldset>
    <p class="advNotice bad" id="advError" role="alert" hidden></p>
    <div class="advBottom"><div class="advSafe">${ic('shield')}<span>更改前自动备份。检测失败或 60 秒内未确认，将自动回退。</span></div>
      <div class="pair"><button id="advDiscard" type="button" class="btn sm" data-act="advDiscard">放弃修改</button><button id="advApply" class="btn main" type="button" data-act="advApply">应用并检测</button></div></div>
    </div>`
  const input=$('advMtu')
  input.oninput=()=>{adv.form.mtu=input.value;advAdjust()}
  document.querySelectorAll('[name=advStack]').forEach(el=>el.onchange=()=>{adv.form.stack=el.value;advAdjust()})
  document.querySelectorAll('.advDnsRow textarea').forEach(el=>{
    el.onkeydown=e=>{if(e.key==='Enter')e.preventDefault()}
    el.oninput=()=>{adv.form.dns[Number(el.dataset.index)]=el.value;advFit(el);advAdjust()}
    advFit(el)
  })
  advAdjust()
}
// Long DNS names must be readable even on narrow screens.
function advFit(el){
  if(CSS.supports('field-sizing','content'))return
  el.style.height='auto'
  el.style.height=el.scrollHeight+2+'px'
}
window.addEventListener('resize',()=>{
  if(page==='advanced')document.querySelectorAll('.advDnsRow textarea').forEach(advFit)
})
function advTrialView(){
  const t=adv.trial
  if(page!=='advanced'||!advActive(t))return
  const verified=t.phase==='confirm',passed=verified&&adv.client===t.id
  const waiting=!!adv.decision||t.phase==='reverting'||t.remaining===0
  const headline=waiting?(adv.decision==='keep'?'正在保存设置':'正在恢复原设置'):passed?'联网检测通过':verified?'正在确认浏览器连接':'正在应用并检测'
  const restore=adv.decision==='undo'||t.phase==='reverting'
  const label=restore?'已请求回退，请稍候。':passed?'请确认常用网站可以打开，再保留新设置。':'请保持当前主网络连接。未确认时自动恢复原设置。'
  const stateKey=[t.id,t.phase,passed,waiting,adv.decision,adv.verify,adv.owner,!!adv.problem].join('|')
  if($('advRemaining')&&$('advStatus')?.dataset.state===stateKey){
    $('advRemaining').textContent=t.remaining+' 秒'
    return
  }
  $('panel').innerHTML=`<div id="advStatus" class="advTrial" data-state="${esc(stateKey)}">
    <div class="advStatusTop"><div><h2>${ic(passed?'check':'shield')}${headline}</h2><p class="advSmall">${label}</p></div>
    <span class="advSeconds" id="advRemaining">${t.remaining} 秒</span></div>
    <div class="advProgress"><span class="complete">${ic('check')}已备份</span><span class="${verified?'complete':''}">${ic(verified?'check':'test')}隧道与 DNS</span>
    <span class="${passed?'complete':''}">${ic(passed?'check':'resolver')}浏览器联网</span></div>
    ${advCompare(t.previous,t.candidate)}
    ${adv.problem?`<p class="advNotice bad" role="alert">${esc(adv.problem)}</p>`:''}
    <div class="advFoot">${btn('advUndo','立即回退','history','',waiting?'disabled':'')}
    ${!passed&&verified&&!adv.verify&&adv.owner!==t.id&&!waiting?btn('advBrowser','检测浏览器连接','test','main'):btn('advKeep','保留设置','check','main',!passed||waiting||adv.problem?'disabled':'')}</div>
  </div>`
}
async function advVote(keep){
  if(!advActive(adv.trial)||adv.decision)return
  const id=adv.trial.id
  if(keep&&(adv.client!==id||adv.trial.phase!=='confirm'))return
  adv.decision=keep?'keep':'undo'
  advTrialView()
  try{
    await api(keep?'advancedKeep':'advancedUndo',{id,browser:keep})
  }catch(e){
    if(adv.trial?.id===id){adv.problem=e.message;adv.decision=null;advTrialView()}
  }
  advSchedule(220)
}
async function advClientTest(id){
  if(adv.verify||adv.client===id||adv.decision)return
  adv.verify=id;advTrialView()
  try{
    await clientProbe()
    if(adv.trial?.id===id&&!adv.decision)adv.client=id
  }catch(e){
    if(adv.trial?.id===id&&!adv.decision){
      adv.problem=e.message
      adv.message={bad:true,text:'浏览器联网检测未通过，已请求回退。'}
      await advVote(false)
    }
  }finally{
    if(adv.verify===id)adv.verify=null
    advTrialView()
  }
}
function advSchedule(ms=950){
  clearTimeout(adv.timer)
  if(page==='advanced'&&advActive(adv.trial))adv.timer=setTimeout(advTick,ms)
}
async function advTick(){
  const id=adv.trial?.id
  if(!id||page!=='advanced')return
  try{
    const t=await api('advancedProgress')
    if(adv.trial?.id!==id)return
    if(!advActive(t)||id!==t.id){
      adv.trial=null;adv.owner=null;adv.decision=null;adv.client=null;adv.problem=null
      if(t?.phase!=='rolledBack')adv.message=null
      else if(adv.message?.bad)adv.message.text='浏览器联网检测未通过，已回退到原设置。'
      adv.form=null;adv.info=null
      if(page==='advanced')await advLoad()
      await loadState()
      return
    }
    adv.trial=t
    if(!adv.decision)adv.problem=null
    advTrialView()
    if(t.phase==='confirm'&&adv.owner===id&&!adv.decision&&!document.hidden)void advClientTest(id)
  }catch{
    if(adv.trial?.id===id){
      adv.problem='正在重新连接路由器。未收到确认时，路由器会自行回退。'
      advTrialView()
    }
  }finally{advSchedule()}
}
async function advLoad(){
  const id=++adv.request
  try{
    const info=await api('advancedInfo')
    if(id!==adv.request||page!=='advanced')return
    const draft=advDirty()
    adv.info=info
    if(!draft||advActive(info.trial)){
      adv.base=advCopy(info.current);adv.form=advCopy(info.current)
    }
    adv.trial=advActive(info.trial)?info.trial:null
    adv.report=adv.trial?null:info.trial
    if(!adv.trial){adv.owner=null;adv.client=null;adv.decision=null;adv.problem=null}
    advRender();advSchedule(150)
  }catch(e){
    if(id!==adv.request||page!=='advanced')return
    $('panel').innerHTML=blank(e.message,btn('advReload','重新读取','sync'))
  }
}
function showAdvanced(){
  if(adv.info){
    advRender()
    if(advActive(adv.trial))advSchedule(120)
  }else{
    $('panel').innerHTML=blank('正在读取高级设置…')
    void advLoad()
  }
}
async function advStart(values){
  pending=true
  try{
    const info=await api('advancedTry',{before:{...adv.base,mtu:+adv.base.mtu},settings:values})
    adv.trial=info;adv.owner=info.id;adv.client=null;adv.decision=null
    adv.report=null;adv.message=null;adv.problem=null
    if(page!=='advanced')location.hash='advanced'
    advRender();advSchedule(300)
  }catch(e){
    if(page==='advanced')await advLoad()
    throw e
  }finally{pending=false}
}
async function advCheck(){
  adv.busy=true;adv.message=null;adv.report=null;advRender()
  try{
    await api('advancedCheck')
    await clientProbe()
    adv.message={bad:false,text:'隧道、DNS、当前节点和浏览器联网检测均已通过。'}
  }catch(e){
    adv.message={bad:true,text:e.message}
  }finally{adv.busy=false;advRender()}
}
async function advancedAction(k,i){
  if(k==='advReload'){await advLoad();return}
  if(!adv.info||adv.busy)return
  if(advActive(adv.trial)){
    if(k==='advUndo'||k==='advKeep')await advVote(k==='advKeep')
    if(k==='advBrowser')await advClientTest(adv.trial.id)
    return
  }
  const form=adv.form
  clearTimeout(tipTimer);$('toast').hidden=true
  adv.message=null
  switch(k){
    case 'advCheck':
      if(!advBlock())confirmAction('测试当前连接','检查正在使用的隧道和 DNS，通过当前节点及浏览器向 Google 发起小流量请求。请连接路由器主网络。未应用的修改不参与检测。','开始检测',advCheck)
      break
    case 'advUse':form.mtu=String(adv.info.links.recommended);$('advMtu').value=form.mtu;advAdjust();break
    case 'advAdd':
      if(form.dns.length<4){form.dns.push('');advRender();$('advDns'+(form.dns.length-1)).focus()}
      break
    case 'advRemove':
      if(form.dns.length>1){form.dns.splice(i,1);advRender();$('advDns'+Math.min(i,form.dns.length-1)).focus()}
      break
    case 'advDiscard':adv.form=null;await advLoad();break
    case 'advRestore':
      if(adv.info.backup){
        const load=()=>{adv.form=advCopy(adv.info.backup.settings);advRender();toast('已载入备份，请核对后点击「应用并检测」')}
        if(advDirty())confirmAction('载入备份','将替换尚未应用的修改。当前网络保持不变。','载入备份',load)
        else load()
      }
      break
    case 'advApply':{
      if(advBlock()||advValidate()||!advDirty())return
      const next={mtu:+form.mtu,stack:form.stack,dns:form.dns.map(x=>x.trim())}
      const plain=next.dns.some(d=>!d.includes('://'))
      dialog('试用新设置',advCompare(adv.base,next)+
        (plain?'<p class="advCaution">直接填写 IP 的 DNS 查询会以明文发送，请确认信任这些服务器。</p>':'')+
        '<p>将短暂重载 VPN，并用当前节点和浏览器访问 Google 检测联网。请使用主网络，暂停设备上的其他代理。</p>'+
        '<p class="hint">开始前自动备份。检测失败或 60 秒内未确认，路由器会自动回退。节点、订阅和分流规则保持不变。</p>',
        '开始试用',()=>advStart(next))
      break
    }
  }
}
