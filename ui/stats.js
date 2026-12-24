// SPDX-License-Identifier: GPL-3.0-only
function summary(){
  const el=$('summary');el.hidden=page!=='nodes'
  if(el.hidden){stopGraph();return}
  const on=data.active
  $('current').innerHTML=`<div class="pills"><span class="pill ${on?'online':''}"><i class="dot"></i>${on?'运行中':data.starting?'连接中':'已暂停'}</span>${settingSwitch('autostart','开机自启',data.boot,!data.boot&&data.configured===false,'仅影响下次重启，不改变当前 VPN 状态')}</div>
    <h2 class="currentName ${on&&nameOf(data.now).length>21?'extended':''}">${esc(on?nameOf(data.now):data.starting?'等待内核响应':'上游直连')}</h2>
    <p class="subtext">${on?(data.region?.enabled&&data.region.cached?'主网络 · 国内直连 · 其余走代理':'主网络 · 局域网直连'):'VPN 已暂停 · 主网络直连'}</p>
    ${on?btn('stop','暂停 VPN','pause'):data.configured?btn('start','启用 VPN','play','sm main'):'<p class="hint">添加节点或订阅后即可启用</p>'}`
  renderGraph()
}
function renderList(){
  if(!$('connTable'))return
  const rows=list.filter(c=>filter([c.host,c.network,c.rule,nameOf(c.node),c.port].join(' '),connQ))
  connPage=totalPage(rows.length,connPage)
  $('connCount').textContent=`${list.length} 条活跃连接`
  const sum=$('connTotal')
  if(sum)sum.textContent=lastStats?`本次运行累计下载 ${number(lastStats.down)}，上传 ${number(lastStats.up)}`:'正在读取累计流量…'
  $('connTable').innerHTML=!data.active?blank('服务已暂停，启用后可查看实时连接。'):!rows.length?blank(connQ?'没有匹配的连接':'正在等待新的连接…'):`<table class="table connections"><thead><tr><th>目标域名</th><th>线路</th><th>匹配规则</th><th>下载</th><th>上传</th></tr></thead><tbody>${rows.slice((connPage-1)*40,connPage*40).map(c=>`<tr><td>${esc(c.host)}<div class="subline">${esc(c.network?.toUpperCase())} · ${esc(c.port)} · ${esc(fmtTime(c.start))}</div></td><td>${esc(nameOf(c.node))}</td><td>${esc(c.rule)}</td><td>${number(c.down)}</td><td>${number(c.up)}</td></tr>`).join('')}</tbody></table>${pager(rows.length,connPage,'conn')}`
}
function showConnections(){
  $('panel').innerHTML=`<div class="tools"><div><h2 id="connCount"></h2><p id="connTotal" class="subline"></p></div>${search('connSearch','搜索域名、线路或规则',connQ)}</div><div id="connTable" aria-live="off"></div>${tail('每 2 秒更新，仅显示当前连接。未提供域名时隐藏地址。')}`
  renderList()
}
let polling=false,pollMiss=0
async function poll(){
  if(polling||pending||document.hidden||!data.active||!['nodes','connections'].includes(page))return
  polling=true
  const detailed=page==='connections'
  try{
    const s=await api(detailed?'connections':'traffic'),time=Date.now()
    if(!data.active)return
    if(lastStats&&time-lastStats.time>=300&&time-lastStats.time<5000&&s.down>=lastStats.down&&s.up>=lastStats.up){
      const dt=(time-lastStats.time)/1000
      samples.push({time,d:(s.down-lastStats.down)/dt,u:(s.up-lastStats.up)/dt})
    }else if(lastStats&&(time-lastStats.time>=5000||time<lastStats.time||s.down<lastStats.down||s.up<lastStats.up)){samples=[]}
    samples=samples.filter(v=>time-v.time<=chartWindow+chartBuffer+5500)
    lastStats={time,count:s.count,down:s.down,up:s.up}
    if(detailed){list=s.connections;renderList()}
    if(page==='nodes')renderGraph()
    if(pollMiss>1)$('warning').hidden=true
    pollMiss=0
  }catch(e){
    if(++pollMiss>1){warn(e.message);lastStats=null;samples=[];list=[];renderGraph();renderList()}
  }finally{polling=false}
}
