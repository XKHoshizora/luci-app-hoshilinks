// SPDX-License-Identifier: GPL-3.0-only
async function save(op,params,message,after){
  if(pending||testing)throw new Error('当前任务还在执行，请稍后再试。')
  pending=true
  try{
    await api(op,params)
    if(after)after()
    await loadState(true)
    toast(message)
  }finally{pending=false;render();poll()}
}
async function measure(n,confirmed=false){
  if(busySet.has(n.key))return
  busySet.add(n.key);nodeRows()
  try{
    const {delay}=await api('delay',{id:n.key,confirmed})
    testByKey.set(n.key,delay||0)
    return delay
  }finally{busySet.delete(n.key);nodeRows()}
}
async function batch(){
  const jobs=data.nodes.filter(n=>matches(n)&&!n.hidden&&!n.meter)
  if(!jobs.length){toast('没有可批量测试的节点。计量节点需单独确认。');return}
  testing=true;let ok=0,done=0
  renderHeader()
  try{
    for(const n of jobs){
      if(!testing||page!=='nodes')break
      const b=$('actions').querySelector('[data-act=batch]')
      if(b){b.textContent=`停止 ${done}/${jobs.length}`;b.disabled=false}
      if(await measure(n))ok++
      done++
    }
    toast(`已测试 ${done} 条，${ok} 条可用。计量节点不参与批量测试。`)
  }finally{testing=false;renderHeader();nodeRows()}
}
async function refreshAll(){
  if(pending)return;pending=true;renderHeader()
  let count=0,errors=[]
  try{
    for(const f of data.feeds){
      const b=$('actions').querySelector('[data-act=refreshAll]')
      if(b)b.textContent=`更新中 ${count+1}/${data.feeds.length}`
      try{await api('refresh',{id:f.id})}catch(e){errors.push(f.name+' · '+e.message)}
      count++
    }
    testByKey.clear()
    await loadState(true)
    toast(errors.length?errors.join('；'):'全部订阅已更新',!!errors.length)
  }finally{pending=false;render()}
}
async function action(act){
  const [k,index]=act.split(':'),i=Number(index),n=data.nodes[i],f=data.feeds[i],r=data.rules[i]
  if(k==='reload'){location.reload();return}
  if(k==='retry'){await loadState(true);return}
  if(!ready||pending)return
  if(k==='cancel'){dismiss();return}
  if(k==='batch'){if(testing)testing=false;else await batch();return}
  if(testing){toast('请先停止批量测试');return}
  if(k.startsWith("adv")){await advancedAction(k,i);return}
  const id=n?.key
  switch(k){
    case 'filter':tab=index;q='';pageNum=1;showNodes();break
    case 'reset':q='';pageNum=1;showNodes();break
    case 'nodePrev':pageNum--;nodeRows();break
    case 'nodeNext':pageNum++;nodeRows();break
    case 'connPrev':connPage--;renderList();break
    case 'connNext':connPage++;renderList();break
    case 'poll':await poll();break
    case 'newNode':editor();break
    case 'nodeMenu':nodeMenu(i,n);break
    case 'editNode':editor(n);break
    case 'removeNode':confirmAction('删除独立节点',`删除「${n.name}」后，需要重新粘贴链接才能恢复。`,'删除节点',()=>save('delete',{id},'已删除独立节点'),true);break
    case 'select':{
      if(data.now===id)return
      const change=()=>save('select',{id,confirmed:!!n.meter},'已切换至 '+n.name)
      if(n.meter)confirmAction('切换至计量节点','此节点已标为按量计费。切换后新连接将使用这条线路，可能产生费用。','切换线路',change)
      else await change()
      break
    }
    case 'delay':{
      if(modal.open)dismiss()
      if(n.meter)confirmAction('单独测试计量节点','测试将通过该节点发起一次小流量请求，可能产生费用。','开始测试',()=>measure(n,true))
      else await measure(n)
      break
    }
    case 'alias':dialog('本机显示名称',field('节点名称','name',{value:n.name,placeholder:n.original})+'<p class="hint">只在这台路由器生效，留空使用订阅原名。源端改名后按新节点识别。</p>','保存名称',v=>save('alias',{id,...v},'显示名称已更新'));break
    case 'hide':confirmAction('隐藏订阅节点',`仅从本机列表移除「${n.name}」。原订阅保持不变，之后可在「已隐藏」中恢复。`,'隐藏',()=>save('hide',{id},'已隐藏该节点'));break
    case 'restore':await save('restore',{id},'已恢复显示');break
    case 'meter':confirmAction(n.meter?'取消计量标记':'标记为计量节点',
      n.meter?'此节点将重新参与批量测试。':'跳过批量测试，手动切换或单独测试前提醒。此标记不会限制用量或阻止启动时使用该节点。',
      n.meter?'取消标记':'标记为计量节点',()=>save('meter',{id,enabled:!n.meter},'计量设置已更新'));break
    case 'newFeed':feedForm();break
    case 'editFeed':feedForm(f);break
    case 'viewFeed':tab='feed';q=f.name;pageNum=1;location.hash='nodes';break
    case 'removeFeed':confirmAction('移除订阅',`移除「${f.name}」及本机的 ${f.count} 个关联节点，远程订阅和独立节点不受影响。`,'移除订阅',()=>save('feedDelete',{id:f.id},'已移除订阅'),true);break
    case 'refreshAll':await refreshAll();break
    case 'refresh':await save('refresh',{id:f.id},'已更新 '+f.name,()=>testByKey.clear());break
    case 'newRule':ruleForm();break
    case 'ruleMenu':dialog('第 '+(i+1)+' 条规则',rowAction('editRule:'+i,'编辑规则','edit')+rowAction('removeRule:'+i,'删除规则','trash','dangertext'));break
    case 'editRule':ruleForm(r);break
    case 'toggle':await save('toggleRule',{id:r.id},r.enabled?'规则已暂停':'规则已启用');break
    case 'up':case 'down':await save('moveRule',{id:r.id,dir:k==='up'?-1:1},'已更改规则顺序');break
    case 'removeRule':confirmAction('删除规则',`删除「${r.value}」的匹配规则并重新加载配置。`,'删除规则',()=>save('dropRule',{id:r.id},'规则已删除'),true);break
    case 'regionEnabled':{
      const enabled=!data.region.enabled
      const note=enabled?'自定义规则仍然优先。命中的国内流量将使用本地网络出口。':'自定义规则仍然有效。其余主网公网流量将使用手选节点，已下载的规则会保留。'
      confirmAction(enabled?'开启国内直连':'关闭国内直连',note,enabled?'开启直连':'关闭直连',
        ()=>save('regionSettings',{enabled,automatic:data.region.automatic},enabled?'已开启国内直连':'已关闭国内直连'))
      break
    }
    case 'regionAuto':{
      const automatic=!data.region.automatic
      await save('regionSettings',{enabled:data.region.enabled,automatic},automatic?'已开启每日自动更新':'已切换为手动更新，现有规则继续生效')
      break
    }
    case 'updateRegion':{
      pending=true
      try{
        const s=await api('updateRegion')
        toast(s.changed?'国内规则库已更新':'已检查，规则库没有变化')
      }finally{
        pending=false
        await loadState(true)
      }
      break
    }
    case 'autostart':{
      const enabled=!data.boot
      await save('autostart',{enabled},(enabled?'已开启':'已关闭')+'开机自启，当前 VPN 状态不变')
      break
    }
    case 'start':confirmAction('启用 VPN',data.boot?'主网络将按分流规则访问公网。开机自启保持开启。':'主网络将按分流规则访问公网。开机自启保持关闭，下次重启后需要手动启用。','启用 VPN',()=>save('start',{},'VPN 已启用'));break
    case 'stop':confirmAction('暂停 VPN',data.boot?'主网络将恢复上游直连。开机自启保持开启，下次重启路由器时 VPN 会自动启用。':'主网络将恢复上游直连。开机自启保持关闭，重启后也需手动启用 VPN。','暂停并直连',()=>save('stop',{},'VPN 已暂停，主网络已恢复直连'),true);break
  }
}
document.addEventListener('click',e=>{
  const b=e.target.closest('button[data-act]')
  if(!b||b.disabled)return
  const act=b.dataset.act
  if(pending){toast('正在保存，请稍候');return}
  const text=b.innerHTML
  if(/^(refresh:|select:|updateRegion$|toggle:|up:|down:)/.test(act)){
    b.disabled=true
    if(!b.classList.contains('pick')&&!b.classList.contains('iconbtn')&&!b.classList.contains('toggle'))b.textContent=act==='updateRegion'?'检查中…':'处理中…'
  }
  action(act).catch(e=>toast(e.message,true)).finally(()=>{if(b.isConnected&&b.disabled){b.disabled=false;b.innerHTML=text}})
})
document.addEventListener('input',e=>{
  if(e.target.id==='find'){q=e.target.value;pageNum=1;nodeRows()}
  if(e.target.id==='connSearch'){connQ=e.target.value;connPage=1;renderList()}
})
window.addEventListener('hashchange',()=>{testing=false;advancedNavigation();if(modal.open&&!pending)dismiss();page=hashPage();render();poll()})
window.addEventListener('resize',()=>{clearTimeout(timer);timer=setTimeout(renderGraph,110)})
document.addEventListener('visibilitychange',()=>{if(!document.hidden&&!pending&&!modal.open){loadState();poll()}})
window.addEventListener('pagehide',()=>{if(modal.open)dismiss()})
renderHeader()
loadState(true)
setInterval(poll,2000)
setInterval(()=>{if(!document.hidden&&!pending&&!testing&&!modal.open&&!document.activeElement?.matches('input,textarea,select'))loadState()},30000)
