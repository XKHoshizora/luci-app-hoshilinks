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
function settingSwitch(act,label,on,disabled=false,title=''){
  return `<button type="button" class="setting-switch" data-act="${act}" role="switch" aria-label="${esc(label)}" aria-checked="${!!on}" ${disabled?'disabled':''} title="${esc(title||label)}"><span>${esc(label)}</span><i aria-hidden="true"></i></button>`
}
function regionCard(){
  const a=data.region
  if(!a)return '<p class="subline">请刷新管理页以读取分流设置。</p>'
  const use=a.enabled&&a.cached
  const count=x=>Number(x||0).toLocaleString('zh-CN')
  const mode=!a.enabled?'已关闭':!a.cached?'等待下载':!data.active?'VPN 已暂停':a.failed?'沿用缓存':'已生效'
  const status=a.failed?(a.cached?'更新失败，保留上次有效规则':'下载未成功，暂用当前线路'):''
  const schedule=!a.enabled?'开启国内直连后可更新':!a.automatic?'仅手动更新':!data.active?'VPN 启用后恢复自动检查':a.next>0?`${a.failed?'下次重试':'下次检查'} ${fmtTime(a.next)}`:'等待首次检查'
  const summary=a.cached?`<span><b>${count(a.domains)}</b> 条域名</span><span><b>${count(a.v4)}</b> 个 IPv4 段</span><span><b>${count(a.v6)}</b> 个 IPv6 段</span>`:'<span>尚无本地规则，可立即下载</span>'
  return `<section class="geo" aria-label="默认分流">
    <div class="geo-row geo-mode">
      <div>
        <h3 class="geo-title">中国大陆直连 <span class="geo-state ${a.enabled&&a.failed?'late':use&&data.active?'good':''}">${esc(mode)}</span></h3>
        <p class="geo-desc">${a.enabled?'按域名和目标地址匹配，未命中时使用手选节点。':'仅使用自定义规则，未命中时使用手选节点。'}</p>
      </div>
      ${settingSwitch('regionEnabled','国内直连',a.enabled,false,'切换国内直连，保留自定义规则')}
    </div>
    <div class="geo-source">
      <div class="geo-row">
        <div>
          <h4>${ic('rules')} MetaCubeX <span>中国大陆规则库</span></h4>
          <div class="geo-count">${summary}</div>
        </div>
        <div class="geo-control">
          ${settingSwitch('regionAuto','每日自动更新',a.automatic,!a.enabled,'VPN 运行时每 24 小时检查一次')}
          ${btn('updateRegion','立即更新','sync','sm',!a.enabled?'disabled':'')}
        </div>
      </div>
      <div class="geo-note">
        ${a.enabled&&status?`<strong role="status">${esc(status)}</strong>`:''}
        <span>${a.checked?'最近检查 '+esc(fmtTime(a.checked)):'尚未检查'}</span>
        <span>${esc(schedule)}</span>
      </div>
    </div>
    <div class="geo-row geo-default">
      <h3 class="geo-title">${ic('nodes')}其余公网流量</h3>
      <span class="geo-target">${esc(data.active?nameOf(data.now):'VPN 已暂停，当前直连')}</span>
    </div>
  </section>`
}
function showRules(){
  const rows=data.rules.map((r,i)=>`<tr>
    <td><div class="pair"><button role="switch" class="toggle" aria-label="启用第 ${i+1} 条规则" aria-checked="${r.enabled}" data-act="toggle:${i}"></button><span class="muted">${i+1}</span></div></td>
    <td>${esc(rules[r.kind])}</td><td>${esc(r.value)}</td><td>${esc(targets[r.action])}</td>
    <td><div class="options">${iconBtn('up:'+i,'上移','up',i===0)}${iconBtn('down:'+i,'下移','down',i===data.rules.length-1)}${iconBtn('ruleMenu:'+i,'管理第 '+(i+1)+' 条规则','more')}</div></td>
    </tr>`).join('')
  $('panel').innerHTML=`<div class="tools rule-heading"><h2>自定义规则 · ${data.rules.length}</h2><span class="muted mini">优先匹配，按列表顺序生效</span></div>
  ${rows?`<table class="table rules"><thead><tr><th>启用 / 顺序</th><th>类型</th><th>匹配内容</th><th>去向</th><th>操作</th></tr></thead><tbody>${rows}</tbody></table>`:`<p class="geo-empty">暂无自定义规则。添加后可让指定目标优先走代理、直连或拦截。</p>`}
  ${regionCard()}
  ${tail('仅适用于主网络的公网流量。局域网保持直连，访客网络不受影响。')}`
}
function render(){
  $('panel').classList.toggle('isAdvanced',page==='advanced')
  renderHeader();summary()
  if(ready)({nodes:showNodes,feeds:showFeeds,rules:showRules,connections:showConnections,advanced:showAdvanced})[page]()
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
