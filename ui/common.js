// SPDX-License-Identifier: GPL-3.0-only
const paths={
  advanced:'M4 6h6m4 0h6M4 12h11m4 0h1M4 18h2m4 0h10M14 6a2 2 0 1 1-4 0 2 2 0 1 1 4 0M19 12a2 2 0 1 1-4 0 2 2 0 1 1 4 0M10 18a2 2 0 1 1-4 0 2 2 0 1 1 4 0',
  packet:'M4 5v14M20 5v14M4 12h16M8 8l-4 4 4 4M16 8l4 4-4 4',
  resolver:'M2 12a10 10 0 1 1 20 0 10 10 0 1 1-20 0zm0 0h20M12 2c-6 6-6 14 0 20 6-6 6-14 0-20',
  shield:'M12 2 3 6v5c0 5 4 9 9 11 5-2 9-6 9-11V6z M8.5 12l2.4 2.4L16 9',
  history:'M3 11a9 9 0 1 1 2 7M3 5v6h6M12 7v5l3.5 2',

  nodes:'M12 8v3m0 0-6 5m6-5 6 5 M15 5a3 3 0 1 1-6 0 3 3 0 1 1 6 0 M8 18a3 3 0 1 1-6 0 3 3 0 1 1 6 0 M22 18a3 3 0 1 1-6 0 3 3 0 1 1 6 0',
  feeds:'m12 2 10 5-10 5L2 7z M2 12l10 5 10-5 M2 17l10 5 10-5',
  rules:'M3 3h18a1 1 0 0 1 .8 1.6L14 14v7l-4-2v-5L2.2 4.6A1 1 0 0 1 3 3Z',
  connections:'M2 12h5l3-10 5 20 3-10h4',
  back:'M21 12H3m8 8-8-8 8-8', plus:'M5 12h14 M12 5v14',close:'m6 6 12 12 M6 18 18 6',
  test:'M3 18a10 10 0 1 1 18 0M12 14l5-6M14 14a2 2 0 1 1-4 0 2 2 0 1 1 4 0',
  search:'M18 10.5a7.5 7.5 0 1 1-15 0 7.5 7.5 0 1 1 15 0 M16 16l5 5',
  pause:'M8 5v14M16 5v14',play:'M6 4v16l14-8z',
  down:'M12 3v18M5 14l7 7 7-7',up:'M12 21V3M5 10l7-7 7 7',
  check:'m4 12 5 5L20 6',info:'M22 12A10 10 0 1 1 2 12a10 10 0 0 1 20 0M12 11v5m0-9v.3',
  more:'M5 12h.02 M12 12h.02M19 12h.02',
  sync:'M3 10a9 9 0 0 1 15-5l3 3 M21 3v5h-5 M21 14a9 9 0 0 1-15 5l-3-3 M3 21v-5h5',
  edit:'m13 6 5 5 M4 16 16 4a2.8 2.8 0 0 1 4 4L8 20l-5 1z',
  trash:'M3 6h18M6 6l1 15h10l1-15M9 6V3h6v3m-5 4v7m4-7v7',
  hide:'m3 3 18 18M10 5a10 10 0 0 1 12 7 15 15 0 0 1-3 4M6 6a15 15 0 0 0-4 6 11 11 0 0 0 15 5M10 10a3 3 0 0 0 4 4',
  next:'m9 6 6 6-6 6',prev:'m15 6-6 6 6 6'
}
const ic=(k,cls='')=>`<svg aria-hidden="true" class="ic ${cls}" viewBox="0 0 24 24"><path d="${paths[k]}" ${k==='more'?'style="stroke-width:4"':k==='pause'?'style="stroke-width:3"':''}/></svg>`
const $=id=>document.getElementById(id)
const esc=s=>String(s??'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]))
const btn=(act,text,icon='',cls='sm',extra='')=>`<button type="button" class="btn ${cls}" data-act="${act}" ${extra}>${icon?ic(icon):''}${esc(text)}</button>`
const iconBtn=(act,label,icon,disabled=false)=>`<button class="${icon==='more'?'dots':'iconbtn'}" type="button" data-act="${act}" title="${esc(label)}" aria-label="${esc(label)}" ${disabled?'disabled':''}>${ic(icon)}</button>`
const tag=t=>`<span class="tabbadge">${esc(t)}</span>`
const number=(num,speed=false)=>{
  if(!Number.isFinite(num))return '—'
  let i=0
  num=Math.max(num,0)
  while(num>=1024&&i<4){i++;num/=1024}
  // Keep small rate changes visible without adding digits to cumulative totals.
  let text=i===0?Math.round(num):speed?num.toPrecision(4):num.toFixed(num>=100?0:num>=10?1:2)
  if(speed&&Number(text)===1024&&i<4){i++;text='1.000'}
  return text+' '+['B','KB','MB','GB','TB'][i]+(speed?'/s':'')
}
const fmtTime=iso=>{if(!iso)return '无更新时间';const t=new Date(typeof iso==='number'?iso*1000:iso);return isNaN(t)||t.getFullYear()<2001?'暂无记录':t.toLocaleString('zh-CN',{month:'2-digit',day:'2-digit',hour:'2-digit',minute:'2-digit',hour12:false})}
const pages={nodes:'节点',feeds:'订阅',rules:'分流规则',connections:'实时连接',advanced:'高级设置'}
const title={...pages,nodes:'节点管理',feeds:'订阅管理'}
const hashPage=()=>Object.hasOwn(pages,location.hash.slice(1))?location.hash.slice(1):'nodes'
let page=hashPage(), data={nodes:[],feeds:[],rules:[],active:false}, tab='all', q='', pageNum=1, connQ='', connPage=1
let ready=false, pending=false, testing=false, lastStats=null, samples=[], list=[], timer, tipTimer, openAction, testByKey=new Map()
const busySet=new Set()
function toast(text,bad=false){
  clearTimeout(tipTimer);$('toast').className=bad?'fail':'';$('toast').textContent=text;$('toast').hidden=false
  tipTimer=setTimeout(()=>$('toast').hidden=true,bad?6200:3100)
}
function warn(text){
  $('warning').innerHTML=esc(text)+`<button data-act="retry" class="link">重新连接</button><button data-act="reload" class="link">刷新登录</button>`
  $('warning').hidden=false
}
async function api(op,params={}){
  const payload=JSON.stringify({op,rev:data.rev,...params}),body=new URLSearchParams({token:document.body.dataset.token,payload})
  if(body.toString().length>96000||new TextEncoder().encode(payload).length>64000)throw new Error('本批内容过长，请分批添加。')
  const abort=new AbortController(),deadline=setTimeout(()=>abort.abort(),34000)
  try{
    const res=await fetch(document.body.dataset.dest,{method:'POST',body,signal:abort.signal,cache:'no-store',credentials:'same-origin',redirect:'error'})
    if(!res.ok||!(res.headers.get('content-type')||'').includes('json'))throw new Error('请刷新页面，重新登录 LuCI。')
    const j=await res.json()
    if(!j.ok)throw new Error(j.error||'操作未完成，请刷新后重试。')
    if(op==='status')j.data.boot=!!j.boot
    return j.data
  }catch(e){
    if(e.name==='AbortError')throw new Error('操作超时，请先刷新确认状态。')
    if(e instanceof TypeError)throw new Error('暂时无法连接管理页，请确认网络并重新登录 LuCI。')
    throw e
  }finally{clearTimeout(deadline)}
}
// A fresh, credential-free TLS request from the actual client. An opaque response
// checks reachability only; the controller separately verifies HTTP 204 via Mihomo.
async function clientProbe(){
  const c=new AbortController(),timeout=setTimeout(()=>c.abort(),6900)
  try{
    await fetch('https://www.gstatic.com/generate_204?hl='+Date.now(),{
      signal:c.signal,mode:'no-cors',cache:'no-store',credentials:'omit',referrerPolicy:'no-referrer'
    })
  }catch{throw Error('浏览器联网检测未通过。请确认设备正连接主网络，且浏览器未拦截检测请求。')}
  finally{clearTimeout(timeout)}
}
const filter=(text,query)=>String(text).toLocaleLowerCase().includes(query.toLocaleLowerCase().trim())
const feedName=id=>id==='Personal'?'独立节点':data.feeds.find(f=>f.id===id)?.name||'订阅'
const byKey=k=>data.nodes.find(n=>n.key===k)
const proto=k=>({vless:'VLESS',hysteria2:'Hysteria2',vmess:'VMess',ss:'SS',shadowsocks:'SS',trojan:'Trojan',tuic:'TUIC',socks5:'SOCKS5'}[String(k).toLowerCase()]||k)
const nameOf=k=>byKey(k)?.name||k||'—'
const totalPage=(n,num,size=40)=>Math.max(1,Math.min(Math.ceil(n/size),num))
function pager(count,num,prefix,size=40){
  if(count<=size)return ''
  return `<div class="pager"><span>共 ${count} 项 · 第 ${num} / ${Math.ceil(count/size)} 页</span><div class="pair">${btn(prefix+'Prev','上一页','prev','sm',num<=1?'disabled':'')}${btn(prefix+'Next','下一页','next','sm',num*size>=count?'disabled':'')}</div></div>`
}
const search=(id,label,value)=>`<label class="search">${ic('search')}<input type="search" autocomplete="off" id="${id}" aria-label="${label}" placeholder="${label}" value="${esc(value)}"></label>`
const tail=text=>`<footer class="tail"><span>${ic('info')}${esc(text)}</span><span>GL-MT3000 · Mihomo</span></footer>`
const blank=(t,cta='')=>`<div class="empty"><p>${esc(t)}</p>${cta}</div>`
function renderHeader(){
  $('nav').innerHTML=Object.entries(pages).map(([p,t])=>`<a href="#${p}" ${p===page?'aria-current="page"':''}>${ic(p)}${t}</a>`).join('')
  $('back').innerHTML=ic('back')+'返回 LuCI'
  $('heading').textContent=title[page];document.title=title[page]+' · HoshiLinks'
  const enabled=data.active&&!pending&&!testing
  $('actions').innerHTML=({
    nodes:btn('batch',testing?'测试中…':'测试延迟','test','',enabled?'':'disabled')+btn('newNode','添加节点','plus','main'),
    feeds:btn('refreshAll','全部更新','sync','',enabled&&data.feeds.length?'':'disabled')+btn('newFeed','添加订阅','plus','main'),
    rules:btn('newRule','添加规则','plus','main'),
    advanced:advancedHeader(),
    connections:btn('poll','刷新','sync','',data.active?'':'disabled')
  })[page]
}
