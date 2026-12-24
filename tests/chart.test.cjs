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
  const writes=pathWrites,offsets=[]
  assert.equal(writes,4)
  for(elapsed=20;elapsed<=2000;elapsed+=20){
    assert.equal(typeof frame,'function')
    frame(elapsed)
    const matrix=$('plot-track').transform.match(/matrix\((.+)\)/)[1]
    offsets.push(Number(matrix.split(' ')[4]))
  }
  assert.equal(pathWrites,writes)
  assert.ok(offsets.every((x,i)=>x>0&&(!i||x<offsets[i-1])))
  document.hidden=true
  events.visibilitychange()
  assert.equal(frame,null)
  motion.matches=true
  document.hidden=false
  events.visibilitychange()
  assert.equal(frame,null)
  assert.equal($('plot-track').transform,'matrix(1 0 0 1 0 0)')
})
