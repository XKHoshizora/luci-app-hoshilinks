// SPDX-License-Identifier: GPL-3.0-only
// Exercise the production template offline. Every network request is intercepted.
const { chromium } = require('playwright')
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const { execFileSync } = require('node:child_process')
const root = path.resolve(__dirname, '..')
const template = execFileSync(process.env.PYTHON || 'python3',
    ['-c', 'from tools.package import render; print(render())'], { cwd:root, encoding:'utf8' })
const controller = fs.readFileSync(path.join(root,'luci','hoshilinks.lua'),'utf8')
const csp = controller.match(/http\.header\("Content-Security-Policy","([^"]+)"\)/)[1]
const pageUrl = 'http://router.test/dashboard'
let browser
async function run(width){
 const ctx=await browser.newContext({viewport:{width,height:width<640?860:1020},locale:'zh-CN',deviceScaleFactor:1})
 const tab=await ctx.newPage()
 tab.setDefaultTimeout(5500)
 const errors=[],requests=[]
 tab.on('pageerror',e=>errors.push(e.message))
 tab.on('console',m=>{if(['error','warning'].includes(m.type())&&!m.text().includes('ERR_FAILED'))errors.push(m.text())})
 let current={mtu:1400,stack:'gvisor',dns:['https://dns.google/dns-query','https://cloudflare-dns.com/dns-query']},backup={settings:{mtu:1380,stack:'mixed',dns:['tls://dns.google']},at:Math.round(Date.now()/1000)-3600}
 let info={current,backup,links:{lan:1400,wan:1400,recommended:1400},trial:null}
 let clientFail=false,meter=false,running=true,trialNo=0
 const fixture=template.replaceAll('<%=pcdata(dest)%>','/apply').replaceAll('<%=pcdata(csrf)%>','test-only').replaceAll('<%=pcdata(back)%>','/admin')
 assert(!fixture.includes('<%'))
 await tab.route('**/*',async route=>{
    const req=route.request(),url=req.url()
    if(url===pageUrl)return route.fulfill({contentType:'text/html',headers:{'Content-Security-Policy':csp},body:fixture})
    if(url.startsWith('https://www.gstatic.com/generate_204?hl=')){
      assert(!req.headers().referer&&!req.headers().cookie)
      requests.push('browser')
      if(clientFail)return route.abort()
      return route.fulfill({status:204})
    }
    if(url.endsWith('/apply')){
      const fields=new URLSearchParams(req.postData())
      assert.equal(fields.get('token'),'test-only')
      const q=JSON.parse(fields.get('payload'))
      let reply={},now=Math.floor(Date.now()/1000)
      requests.push(q.op)
      if(q.op==='status')reply={active:running,configured:true,rev:7,now:'n1',nodes:[{key:'n1',name:'Tokyo · Vision',src:'travel',kind:'vless',meter},{key:'n2',name:'Berlin · TLS',src:'travel',kind:'trojan',meter:true}],rules:[],feeds:[{id:'travel',name:'旅行订阅',hours:12,at:now,count:2}],region:{enabled:true,automatic:true,cached:true,checked:now,domains:95000,v4:3800,v6:1100,updated:now,next:now+84300}}
      else if(q.op==='advancedInfo')reply=info
      else if(q.op==='advancedCheck')reply={passed:true}
      else if(q.op==='advancedTry'){
        assert.deepEqual(q.before,info.current)
        assert.equal(q.rev,7)
        reply=info.trial={id:String(++trialNo),phase:'testing',remaining:60,previous:info.current,candidate:q.settings}
      }else if(q.op==='advancedProgress'){
        if(info.trial.phase==='testing')info.trial.phase='confirm'
        reply=info.trial
      }else if(q.op==='advancedKeep'||q.op==='advancedUndo'){
        assert.equal(q.id,info.trial.id)
        const save=q.op==='advancedKeep'
        if(save){
          assert.equal(q.browser,true)
          info.backup={settings:info.current,at:now};info.current=info.trial.candidate
        }
        info.trial={id:q.id,phase:save?'saved':'rolledBack',at:now,message:save?'联网检测通过，设置已保存':'已取消试用'}
      }else if(q.op==='traffic'||q.op==='connections')reply={count:5,down:now*1024,up:now*48,connections:[]}
      else throw Error(q.op)
      return route.fulfill({json:{ok:true,data:reply,boot:true}})
    }
    throw Error('Unexpected network request')
 })
 const button=(s)=>tab.getByRole('button',{name:s,exact:true})
 const link=(s)=>tab.getByRole('link',{name:s,exact:true})
 const wait=s=>tab.getByText(s,{exact:false}).first().waitFor({state:'visible'})
 const mtu=tab.getByLabel('隧道 MTU',{exact:true})
 const checkFrame=async()=>{
    const dims=await tab.evaluate(()=>({viewport:innerWidth,full:document.documentElement.scrollWidth,scroll:document.body.scrollWidth,form:document.querySelector('#panel').getBoundingClientRect().right,overflow:[...document.querySelectorAll('nav a, .advRow, .advMtuRow, .advStrip, .advOptions, .advBottom, .advDnsList, .advTrial')].filter(el=>el.scrollWidth>el.clientWidth+2).map(el=>el.className||el.tagName)}))
    assert(dims.full<=width&&dims.form<=width&&dims.scroll<=width,'layout overflow '+JSON.stringify(dims))
    assert.deepEqual(dims.overflow,[])
 }
 await tab.goto(pageUrl+'#nodes');await wait('节点管理')
 await link('高级设置').click();await mtu.waitFor()
 assert.equal(await tab.title(),'高级设置 · HoshiLinks')
 assert(tab.url().endsWith('#advanced'))
 assert(!await tab.locator('body').innerText().then(s=>s.includes('Runtime Error')))
 assert.equal(await mtu.inputValue(),'1400')
 assert(await tab.locator('.advDnsRow textarea').evaluateAll(items=>items.length===2&&items.every(e=>e.scrollHeight<=e.clientHeight+2&&e.scrollWidth<=e.clientWidth+2)))
 assert(await button('应用并检测').isDisabled());assert(!requests.includes('browser'))
 await checkFrame()
 if([1440,390].includes(width)){
    await mtu.fill('900')
    await wait('MTU 需要是');assert(await button('应用并检测').isDisabled())
    await button('使用推荐值 1400').click()
    await button('添加服务器').click()
    const server=tab.getByLabel('DNS 服务器 3',{exact:true})
    await server.fill(current.dns[0]);await wait('DNS 地址不能重复')
    await server.fill('tls://dns.google')
    await button('移除第 3 个 DNS 服务器').click()
    await button('载入备份').click()
    assert.equal(await mtu.inputValue(),'1380')
    assert(await tab.getByRole('radio',{name:'Mixed'}).isChecked())
    assert(!requests.includes('advancedTry'))
    await button('放弃修改').click()
    await tab.waitForFunction(()=>document.querySelector('#advMtu')?.value==='1400')
    await tab.getByText('Mixed',{exact:true}).click()
    await mtu.fill('1360')
    await link('分流规则').click();await wait('自定义规则')
    await link('高级设置').click();await mtu.waitFor()
    assert.equal(await mtu.inputValue(),'1360')
    await button('应用并检测').click();await wait('试用新设置');await button('开始试用').click()
    await wait('联网检测通过');await checkFrame()
    assert(await button('保留设置').isEnabled())
    await button('保留设置').click()
    await wait('设置已保存');assert.equal(info.current.mtu,1360)
    await button('载入备份').click();assert.equal(await mtu.inputValue(),'1400')
    await button('应用并检测').click();await button('开始试用').click()
    await button('立即回退').click();await wait('已回退到原设置')
    assert.equal(info.current.mtu,1360)
    await button('测试当前连接').click();await button('开始检测').click();await wait('浏览器联网检测均已通过')
    clientFail=true
    await mtu.fill('1300')
    await button('应用并检测').click();await button('开始试用').click()
    await wait('浏览器联网检测未通过，已回退到原设置')
    await mtu.waitFor();assert.equal(info.current.mtu,1360)
    assert.equal(requests.filter(k=>k==='advancedUndo').length,2)
    clientFail=false
    meter=true;await tab.reload();await mtu.waitFor();await wait('当前为计量节点')
    assert(await button('测试当前连接').isDisabled())
    meter=false;running=false;await tab.reload();await mtu.waitFor();await wait('请先在节点页启用 VPN')
    assert(await button('测试当前连接').isDisabled())
    await checkFrame()
    for(const name of ['订阅','实时连接','节点']){
       await link(name).click()
       await tab.waitForFunction(n=>document.querySelector('#heading').textContent.includes(n),name)
    }
 }
 assert.deepEqual(errors,[])
 console.log('ok',width,'mock exchanges',requests.length)
 await ctx.close()
}
;(async()=>{
 browser=await chromium.launch({headless:true,executablePath:process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH})
 for(const width of [1440,390,320,360,414,600,768,831,946,1024,1121,1200,1920])await run(width)
})().catch(e=>{console.error(e);process.exitCode=1}).finally(async()=>{await browser?.close()})
