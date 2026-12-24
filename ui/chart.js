// SPDX-License-Identifier: GPL-3.0-only
// The time axis is monotonic between polls. The cursor trails by one sample
// plus a small jitter allowance and never draws beyond the newest measurement.
const chartWindow=60000, chartBuffer=2180
const chartMotion=matchMedia('(prefers-reduced-motion: reduce)')
let graph=null, frameId=0, chartVisible=true
const easeTraffic=t=>t<=0?0:t>=1?1:t*t*(3-2*t)
const blendTraffic=(a,b,p)=>a+(b-a)*p

function trafficLimit(points,edge){
  let max=1024
  for(const p of points)if(p.time>=edge-chartWindow-2500)max=Math.max(max,p.d,p.u)
  const min=max*1.07, quantum=2**(Math.floor(Math.log2(min))-2)
  return Math.ceil(min/quantum)*quantum
}
function trafficHead(points,cursor){
  if(!points.length)return null
  let i=points.length-1
  while(i>0&&points[i-1].time>=cursor)i--
  const b=points[i]
  if(!i||cursor>=b.time)return b
  const a=points[i-1],p=easeTraffic((cursor-a.time)/(b.time-a.time))
  return {time:cursor,d:blendTraffic(a.d,b.d,p),u:blendTraffic(a.u,b.u,p)}
}
function trafficPath(points,field,x,y){
  const first=points[0]
  if(!first)return ''
  let px=x(first.time),py=y(first[field]),path='M'+px+' '+py
  for(let i=1;i<points.length;i++){
    const nx=x(points[i].time),ny=y(points[i][field]),third=(nx-px)/3
    // Linear time, smooth monotone rate. Matches trafficHead without overshoot.
    path+='C'+(px+third)+' '+py+' '+(nx-third)+' '+ny+' '+nx+' '+ny
    px=nx;py=ny
  }
  return path
}
function stopGraph(){
  if(frameId)cancelAnimationFrame(frameId)
  frameId=0
}
function chartUI(width,height){
  const small=width<440, left=small?55:Math.max(70,Math.round(Math.min(15,innerWidth*.0098)*5.65))
  const top=11, bottom=height-(small?20:26), right=width-7
  const cols=width<300?2:small?3:width<560?4:5
  const scale=(right-left)/chartWindow,h=bottom-top
  let grid=''
  for(let i=0;i<=4;i++){
    const y=bottom-h*i/4
    grid+=`<path stroke="#dbe2ed" d="M${left} ${y}H${right}"/><text id="yTick${i}" text-anchor="end" x="${left-7}" y="${y+4}"></text>`
  }
  for(let i=0;i<=cols;i++){
    const x=left+(right-left)*i/cols
    grid+=`<path stroke="#e3e8f1" d="M${x} ${top}V${bottom}"/><text id="xTick${i}" text-anchor="${i===0?'start':i===cols?'end':'middle'}" x="${x}" y="${height-3}"></text>`
  }
  const channels=[['d','#00b882'],['u','#5043fa']]
  const gradients=channels.map(([id,c])=>`<linearGradient id="fill-${id}" gradientUnits="userSpaceOnUse" x1="0" x2="0" y1="${top}" y2="${bottom}"><stop stop-color="${c}" stop-opacity=".21"/><stop offset="1" stop-color="${c}" stop-opacity=".015"/></linearGradient>`).join('')
  const series=channels.map(([id,c])=>`<path id="area-${id}" fill="url(#fill-${id})"/><path id="line-${id}" fill="none" stroke="${c}" stroke-width="2" vector-effect="non-scaling-stroke" stroke-linejoin="round" stroke-linecap="round"/>`).join('')
  const heads=channels.map(([id,c])=>`<circle id="tip-${id}" cx="${right}" r="2.6" fill="${c}"/>`).join('')
  $('chart').innerHTML=`<svg viewBox="0 0 ${width} ${height}" preserveAspectRatio="none" aria-hidden="true"><defs>${gradients}<clipPath id="plot-window"><rect x="${left}" y="${top-3}" width="${right-left}" height="${h+5}"/></clipPath></defs>${grid}
    <g id="plot-data" visibility="hidden"><g clip-path="url(#plot-window)"><g id="plot-track">${series}</g></g>${heads}</g>
    <text id="plot-note" x="${(left+right)/2}" y="${(top+bottom)/2}" text-anchor="middle"></text></svg>`
  if(!$('rate-d'))$('speed').innerHTML=`<div class="legend"><span class="metric">${ic('down','down')}下载 <strong id="rate-d">—</strong></span><span class="metric">${ic('up','up')}上传 <strong id="rate-u">—</strong></span><span class="metric count">连接 <strong id="rate-count">—</strong></span></div>`
  $('chart').title='最近 60 秒 · 每 2 秒采样，曲线在实测点之间平滑过渡'
  return {width,height,left,right,top,bottom,h,scale,cols,series:$('plot-track'),
    fields:channels.map(([id])=>({id,tip:$('tip-'+id),line:$('line-'+id),area:$('area-'+id),label:$('rate-'+id)})),
    xLabels:Array.from({length:cols+1},(_,i)=>$('xTick'+i)),yLabels:Array.from({length:5},(_,i)=>$('yTick'+i)),
    value:{},from:{},limit:0,seen:null,lastAxis:-Infinity,lastLabel:-Infinity}
}
function chartAxes(g,cursor,now,done){
  const second=Math.floor(cursor/1000)
  if(second!==g.second){
    g.second=second
    g.xLabels.forEach((el,i)=>{el.textContent=new Date(second*1000-chartWindow+i*chartWindow/g.cols).toTimeString().slice(0,8)})
  }
  if(g.lastScale!==g.limit&&(done||now-g.lastAxis>=75)){
    const unit=g.limit>=1048576?1048576:1024
    g.yLabels.forEach((el,i)=>{
      const amount=g.limit*i/(4*unit)
      const text=i?Number(amount.toFixed(amount>=100?0:amount>=10?1:2))+(unit===1024?' KB/s':' MB/s'):'0'
      if(el.textContent!==text)el.textContent=text
    })
    g.lastScale=g.limit;g.lastAxis=now
  }
}
function paintGraph(now){
  frameId=0
  const g=graph
  if(!g||page!=='nodes'||document.hidden||!chartVisible||$('summary').hidden)return
  const latest=samples.at(-1), reduced=chartMotion.matches
  const elapsed=Math.max(0,now-g.arrived),speedT=reduced?1:easeTraffic(elapsed/480)
  const zoomT=reduced?1:easeTraffic(elapsed/(g.target>g.before?620:920))
  const cursor=!latest?Date.now():reduced?latest.time:Math.min(latest.time,Math.max(samples[0].time,g.wall+elapsed-chartBuffer))
  g.limit=blendTraffic(g.before,g.target,zoomT)
  chartAxes(g,cursor,now,zoomT===1)
  if(!latest)return
  const dx=(latest.time-cursor)*g.scale, ratio=g.target/g.limit
  g.series.setAttribute('transform',`matrix(1 0 0 ${ratio} ${dx} ${g.bottom*(1-ratio)})`)
  const tip=trafficHead(samples,cursor),writeNumbers=speedT===1||now-g.lastLabel>=55
  for(const {id,tip:dot,label} of g.fields){
    dot.setAttribute('cy',g.bottom-g.h*Math.min(1,tip[id]/g.limit))
    if(writeNumbers&&g.value[id]!==latest[id]){
      g.value[id]=speedT===1?latest[id]:blendTraffic(g.from[id],latest[id],speedT)
      const text=number(g.value[id],true)
      if(label.textContent!==text)label.textContent=text
    }
  }
  if(writeNumbers)g.lastLabel=now
  if(!reduced&&(cursor<latest.time||speedT<1||zoomT<1))frameId=requestAnimationFrame(paintGraph)
}
function renderGraph(){
  stopGraph()
  if(page!=='nodes'||document.hidden||!chartVisible||$('summary').hidden)return
  const host=$('chart'),w=host.clientWidth,h=host.clientHeight,now=performance.now()
  if(!w||!h)return
  if(!graph||graph.width!==w||graph.height!==h)graph=chartUI(w,h)
  const g=graph, latest=samples.at(-1)
  $('rate-count').textContent=lastStats?.count??'—'
  $('plot-note').textContent=!data.active?'暂停期间不统计流量':!latest?'正在采集实时流量…':''
  $('plot-data').setAttribute('visibility',latest?'visible':'hidden')
  if(g.seen!==latest){
    const fresh=!g.seen||!latest||latest.time-g.seen.time>5000||latest.time<g.seen.time
    g.seen=latest;g.arrived=now;g.wall=Date.now()
    g.target=trafficLimit(samples,g.wall-chartBuffer)
    g.before=fresh||!g.limit?g.target:g.limit
    if(latest){
      const x=t=>g.right+(t-latest.time)*g.scale,y=v=>g.bottom-v/g.target*g.h
      for(const {id,line,area,label} of g.fields){
        const path=trafficPath(samples,id,x,y)
        line.setAttribute('d',path)
        area.setAttribute('d',path+'V'+g.bottom+'H'+x(samples[0].time)+'Z')
        if(fresh||!Number.isFinite(g.value[id])){
          g.value[id]=latest[id]
          label.textContent=number(latest[id],true)
        }
        g.from[id]=g.value[id]
      }
    }else{
      g.value={}
      g.fields.forEach(f=>{f.label.textContent='—'})
    }
  }
  paintGraph(now)
}
document.addEventListener('visibilitychange',()=>document.hidden?stopGraph():renderGraph())
window.addEventListener('pagehide',stopGraph)
window.addEventListener('pageshow',renderGraph)
chartMotion.addEventListener?.('change',renderGraph)
if('IntersectionObserver' in window){
  const visibility=new IntersectionObserver(entries=>{
    chartVisible=entries[entries.length-1].isIntersecting
    if(chartVisible)renderGraph();else stopGraph()
  })
  visibility.observe($('chart'))
}
