// SPDX-License-Identifier: GPL-3.0-only
function visible(n){return !n.hidden||n.key===data.now}
function matches(n){
  return (tab==='all'&&visible(n)||tab==='local'&&n.src==='Personal'||tab==='feed'&&n.src!=='Personal'&&visible(n)||tab==='hidden'&&n.hidden)&&filter([n.name,n.kind,feedName(n.src)].join(' '),q)
}
function nodeRows(){
  const a=data.nodes.filter(matches)
  const el=$('nodeRows');if(!el)return
  pageNum=totalPage(a.length,pageNum)
  if(!a.length){
    el.innerHTML=q?blank('未找到匹配的节点',btn('reset','清除搜索')):tab==='local'?blank('还没有独立节点。粘贴链接即可添加。',btn('newNode','添加节点','plus')):!data.configured||tab==='feed'&&!data.feeds.length?blank('可以粘贴独立节点链接，或添加自己的 HTTPS 订阅。',btn('newFeed','添加订阅','plus')):blank(data.active?'没有可显示的节点':'已暂停。启用服务后可查看主订阅线路。')
    return
  }
  el.innerHTML=`<table class="table nodes"><thead><tr><th>节点名称</th><th>协议</th><th>来源</th><th>延迟</th><th>操作</th></tr></thead><tbody>${a.slice((pageNum-1)*40,pageNum*40).map(n=>{
    const i=data.nodes.indexOf(n),active=data.active&&n.key===data.now
    const checked=testByKey.has(n.key),ms=checked?testByKey.get(n.key):n.ms
    const waiting=busySet.has(n.key),latency=waiting?'测试中…':ms?ms+' ms':checked?'未连通':'未测试'
    const disabled=!data.active||n.hidden||pending?'disabled':''
    const selected=active?`<span class="activeMark">${ic('check')}使用中</span>`:n.hidden?btn('restore:'+i,'恢复'):btn('select:'+i,'切换','','sm',disabled+` aria-label="切换至 ${esc(n.name)}"`)
    return `<tr class="${active?'selected':''}">
      <td><button class="pick" type="button" aria-pressed="${active}" data-act="select:${i}" ${disabled}><span class="radio"></span><span>${esc(n.name)}</span></button></td>
      <td>${esc(proto(n.kind))}</td><td>${esc(feedName(n.src))}${n.meter?' '+tag('计量'):''}</td>
      <td><button class="latency ${ms?ms<200?'good':'slow':checked&&!waiting?'dangertext':''}" data-act="delay:${i}" aria-label="测试 ${esc(n.name)} 延迟" ${disabled||waiting||testing?'disabled':''}>${ms&&!waiting?'<span class="signal"><i></i><i></i><i></i><i></i></span>':''}${latency}</button></td>
      <td><div class="rowend"><span class="statusBox">${selected}</span>${iconBtn('nodeMenu:'+i,n.name+' 的更多操作','more')}</div></td></tr>`
    }).join('')}</tbody></table>${pager(a.length,pageNum,'node')}`
}
function showNodes(){
  const filters={all:'全部 '+data.nodes.filter(visible).length,feed:'订阅节点',local:'独立节点'}
  if(data.nodes.some(n=>n.hidden))filters.hidden='已隐藏'
  if(!filters[tab])tab='all'
  $('panel').innerHTML=`<div class="tools"><div class="filters" role="group" aria-label="节点来源">${Object.entries(filters).map(([k,v])=>`<button type="button" class="filter" aria-pressed="${tab===k}" data-act="filter:${k}">${v}</button>`).join('')}</div>${search('find','搜索节点',q)}</div><div id="nodeRows"></div>${tail('手动选择线路。批量测试会跳过已标记的计量节点。')}`
  nodeRows()
}
function showFeeds(){
  $('panel').innerHTML=`<div class="tools"><h2>订阅来源 · ${data.feeds.length}</h2><span class="muted mini">仅显示名称，地址保存在路由器</span></div>
  ${data.feeds.map((f,i)=>`<article class="item"><div><h3 class="feedTitle">${ic('feeds')}${esc(f.name)} ${f.builtin?tag('主订阅'):''}${f.failed?tag('更新失败，使用已有节点'):''}</h3>
  <p class="subline">${!data.active&&f.builtin?'暂停中':f.count+' 个节点'} · ${f.hours?'每 '+f.hours+' 小时更新':'手动更新'} · ${esc(fmtTime(f.at))}</p></div>
  <div class="options">${btn('refresh:'+i,'更新','sync','sm',f.builtin&&!data.active?'disabled':'')}${f.builtin?btn('viewFeed:'+i,'查看节点'):btn('editFeed:'+i,'编辑')+iconBtn('removeFeed:'+i,'移除订阅 '+f.name,'trash')}</div></article>`).join('')}
  ${!data.feeds.length?blank('还没有订阅。添加 HTTPS 直链后，可以设定单独的更新周期。'):''}
  ${tail('不同来源独立刷新，更新失败时保留已有配置。独立节点不受影响。')}`
}
const rules={ 'DOMAIN':'完整域名','DOMAIN-SUFFIX':'域名后缀','DOMAIN-KEYWORD':'域名关键词','IP-CIDR':'IPv4 地址段','IP-CIDR6':'IPv6 地址段','DST-PORT':'目标端口','NETWORK':'网络协议'}
const targets={HoshiLinks:'当前线路',DIRECT:'直连',REJECT:'拦截'}
function showRules(){
  const rows=data.rules.map((r,i)=>`<tr>
    <td><div class="pair"><button role="switch" class="toggle" aria-label="启用第 ${i+1} 条规则" aria-checked="${r.enabled}" data-act="toggle:${i}"></button><span class="muted">${i+1}</span></div></td>
    <td>${esc(rules[r.kind])}</td><td>${esc(r.value)}</td><td>${esc(targets[r.action])}</td>
    <td><div class="options">${iconBtn('up:'+i,'上移','up',i===0)}${iconBtn('down:'+i,'下移','down',i===data.rules.length-1)}${iconBtn('ruleMenu:'+i,'管理第 '+(i+1)+' 条规则','more')}</div></td>
    </tr>`).join('')
  $('panel').innerHTML=`<div class="tools"><h2>规则顺序</h2><span class="muted mini">自上而下，首次匹配生效</span></div>
  ${rows?`<table class="table rules"><thead><tr><th>启用 / 顺序</th><th>类型</th><th>匹配内容</th><th>去向</th><th>操作</th></tr></thead><tbody>${rows}</tbody></table>`:blank('暂未添加自定义规则。公网流量默认使用当前线路。',btn('newRule','添加第一条规则','plus'))}
  <div class="item"><div><h3 class="feedTitle">${ic('rules')} 其他公网流量 ${tag('默认')}</h3><p class="subline">没有匹配上述规则时生效</p></div><strong>当前线路</strong></div>
  ${tail('仅适用于主网络的公网流量。局域网保持直连，访客网络不受影响。')}`
}
function render(){
  renderHeader();summary()
  if(ready)({nodes:showNodes,feeds:showFeeds,rules:showRules,connections:showConnections})[page]()
}
let loading=false
async function loadState(force=false){
  if(loading&&!force)return
  loading=true
  try{
    const state=await api('status')
    if(!state.active||(!data.active&&ready)){list=[];samples=[];lastStats=null}
    const changed=!ready||JSON.stringify(data)!==JSON.stringify(state)
    data=state;ready=true;$('warning').hidden=true
    if(changed||force)render()
    if(force||changed)poll()
  }catch(e){
    warn(e.message)
    if(!ready){$('panel').innerHTML=blank('无法读取路由器状态。',btn('retry','重试','sync'));$('summary').hidden=true}
  }finally{loading=false}
}
