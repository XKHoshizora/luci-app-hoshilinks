// SPDX-License-Identifier: GPL-3.0-only
const assert = require('node:assert/strict')
const test = require('node:test')
const fs = require('node:fs')
const vm = require('node:vm')
const path = require('node:path')
const src = fs.readFileSync(path.join(__dirname,'../ui/chart.js'),'utf8')
const context = vm.createContext({
  matchMedia:()=>({matches:false}), window:{addEventListener(){}}, document:{addEventListener(){}}
})
vm.runInContext(src,context)
const points=[{time:100,d:0,u:100},{time:2100,d:100,u:0},{time:4100,d:25,u:25}]
test('animated head stays within real samples and preserves both endpoints',()=>{
  assert.equal(context.trafficHead([],1),null)
  for(const p of points)assert.equal(context.trafficHead(points,p.time).d,p.d)
  assert.equal(context.trafficHead(points,-20).d,0)
  assert.equal(context.trafficHead(points,99999).d,25)
  let previous=-1
  for(let t=100;t<=2100;t+=10){
    const tip=context.trafficHead(points,t)
    assert.ok(tip.d>=previous&&tip.d<=100)
    assert.ok(Math.abs(tip.d+tip.u-100)<1e-6)
    previous=tip.d
  }
})
test('cubic interpolation uses linear time and does not fabricate a peak',()=>{
  assert.equal(context.trafficHead(points,1100).u,50)
  assert.equal(context.trafficHead(points,3100).d,62.5)
  assert.equal(context.trafficPath([],'d',x=>x,y=>y),'')
  const curve=context.trafficPath(points,'d',x=>x,y=>y)
  assert.ok(curve.startsWith('M100 0C'))
  assert.ok(curve.endsWith('4100 25'))
  assert.doesNotMatch(curve,/NaN|Infinity/)
})
test('old peaks age out of the visible scale',()=>{
  const data=[{time:0,d:100000,u:100},...points]
  assert.ok(context.trafficLimit(data,1000)>100000)
  assert.ok(context.trafficLimit(data,64000)<2000)
  assert.ok(context.trafficLimit([],0)>0)
})
test('the animation itself never polls or performs network requests',()=>{
  assert.doesNotMatch(src,/\b(fetch|setInterval|XMLHttpRequest|WebSocket|api)\s*\(/)
  assert.match(src,/prefers-reduced-motion/)
  assert.match(src,/document\.hidden/)
  const actions=fs.readFileSync(path.join(__dirname,'../ui/actions.js'),'utf8')
  assert.equal(actions.match(/setInterval\(poll,2000\)/g)?.length,1)
})

test('one interval scrolls continuously without rebuilding paths or leaving a hidden animation running',()=>{
  const nodes=new Map(),events={},motion={matches:false}
  let frame=null,elapsed=0,pathWrites=0
  const $=id=>{
    if(!nodes.has(id))nodes.set(id,{
      clientWidth:520,clientHeight:130,hidden:false,
      setAttribute(key,value){this[key]=value;if(key==='d')pathWrites++}
    })
    return nodes.get(id)
  }
  const document={hidden:false,addEventListener:(name,fn)=>{events[name]=fn}}
  const samples=Array.from({length:5},(_,i)=>({time:2000*i,d:i*200,u:1000-i*100}))
  const ctx=vm.createContext({
    $,page:'nodes',data:{active:true},lastStats:{count:2},samples,innerWidth:1000,
    window:{addEventListener(){}},document,matchMedia:()=>motion,number:String,
    Date:class extends Date{static now(){return 8000+elapsed}},
    performance:{now:()=>elapsed},requestAnimationFrame:fn=>{frame=fn;return 1},
    cancelAnimationFrame:()=>{frame=null}
  })
  vm.runInContext(src,ctx)
  ctx.renderGraph()
  const writes=pathWrites,offsets=[],buffer=vm.runInContext('chartBuffer',ctx)
  assert.equal(writes,4)
  for(elapsed=20;elapsed<=2000;elapsed+=20){
    assert.equal(typeof frame,'function')
    frame(elapsed)
    const matrix=$('plot-track').transform.match(/matrix\((.+)\)/)[1]
    offsets.push(Number(matrix.split(' ')[4]))
    const tip=ctx.trafficHead(samples,8000+elapsed-buffer)
    assert.equal(Number($('rate-d').textContent),tip.d)
    assert.equal(Number($('rate-u').textContent),tip.u)
  }
  assert.equal(pathWrites,writes)
  assert.ok(offsets.every((x,i)=>x>0&&(!i||x<offsets[i-1])))
  // A new sample or resize must not flash the latest value ahead of the graph.
  elapsed=2000
  const rates=()=>[$('rate-d').textContent,$('rate-u').textContent]
  const previous=rates()
  samples.push({time:10000,d:0,u:2000})
  ctx.lastStats.count=7
  ctx.renderGraph()
  assert.deepEqual(rates(),previous)
  assert.equal($('rate-count').textContent,7)
  $('chart').clientWidth=340
  ctx.renderGraph()
  assert.deepEqual(rates(),previous)
  frame(buffer)
  assert.deepEqual(rates(),['800','600'])
  frame(buffer+1000)
  assert.deepEqual(rates(),['400','1300'])
  elapsed=buffer+1020
  document.hidden=true
  events.visibilitychange()
  assert.equal(frame,null)
  motion.matches=true
  document.hidden=false
  events.visibilitychange()
  assert.equal(frame,null)
  assert.equal($('plot-track').transform,'matrix(1 0 0 1 0 0)')
  assert.deepEqual(rates(),['0','2000'])
  motion.matches=false
  ctx.renderGraph()
  assert.deepEqual(rates(),['0','2000'])
  ctx.samples=[]
  ctx.lastStats=null
  ctx.data.active=false
  ctx.renderGraph()
  assert.deepEqual(rates(),['—','—'])
  assert.equal($('rate-count').textContent,'—')
  assert.equal(frame,null)
})

test('polling interpolates real counters through unit boundaries and clears stale rates',async()=>{
  const nodes=new Map()
  const get=id=>{
    if(!nodes.has(id))nodes.set(id,{clientWidth:440,clientHeight:125,hidden:false,setAttribute(){}})
    return nodes.get(id)
  }
  let now=0,frame=null
  const ctx=vm.createContext({
    document:{getElementById:get,addEventListener(){}},window:{addEventListener(){}},
    matchMedia:()=>({matches:false}),location:{hash:'#nodes'},innerWidth:900,
    Date:class extends Date{static now(){return now}},performance:{now:()=>now},
    requestAnimationFrame:fn=>{frame=fn;return 1},cancelAnimationFrame:()=>{frame=null}
  })
  const read=name=>fs.readFileSync(path.join(__dirname,'../ui',name+'.js'),'utf8')
  vm.runInContext([read('common'),src,read('stats'),'data.active=true'].join('\n;\n'),ctx)
  const format=vm.runInContext('number',ctx)
  assert.equal(format(1023.9,true),'1.000 KB/s')
  assert.equal(format(1048575,true),'1.000 MB/s')
  assert.equal(format(51*1024,true),'51.00 KB/s')
  assert.equal(format(51*1024),'51.0 KB')
  const sample=async(time,down,up)=>{
    now=time
    ctx.api=async()=>({down,up,count:3})
    await ctx.poll()
  }
  const rates=()=>[get('rate-d').textContent,get('rate-u').textContent]
  const buffer=vm.runInContext('chartBuffer',ctx)
  await sample(0,0,0)
  assert.deepEqual(rates(),['—','—'])
  await sample(2000,0,4194304)
  assert.deepEqual(rates(),['0 B/s','2.000 MB/s'])
  assert.equal(frame,null)
  await sample(4000,4096,4194304)
  for(const [dt,expected] of [[500,['320 B/s','1.688 MB/s']],[1000,['1.000 KB/s','1.000 MB/s']],
    [1500,['1.688 KB/s','320.0 KB/s']],[2000,['2.000 KB/s','0 B/s']]]){
    now=2000+buffer+dt
    const draw=frame
    frame=null
    draw(now)
    assert.deepEqual(rates(),expected)
    assert.equal(get('rate-count').textContent,3)
  }
  assert.equal(frame,null)
  await sample(10000,8000,4300000)
  assert.deepEqual(rates(),['—','—'])
  await sample(12000,9024,4300000)
  assert.deepEqual(rates(),['512 B/s','0 B/s'])
  await sample(14000,0,0)
  assert.deepEqual(rates(),['—','—'])
  assert.equal(frame,null)
})
