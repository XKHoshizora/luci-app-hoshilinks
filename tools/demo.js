// SPDX-License-Identifier: GPL-3.0-only
// Fixture only. tools/package.py never includes this file in the device bundle.
async function clientProbe(){throw Error('离线演示不进行联网检测。')}
const demoStart=Date.now()
const demoState={
  active:!demoEmpty,configured:!demoEmpty,boot:!demoEmpty,rev:1,now:demoEmpty?'':'n1',
  feeds:demoEmpty?[]:[{id:'travel',name:'旅行订阅',hours:12,at:Math.floor(demoStart/1000)-500,count:3}],
  nodes:demoEmpty?[]:[
    {key:'n1',name:'Tokyo · Vision',src:'travel',kind:'vless',ms:38},
    {key:'n2',name:'Singapore · HY2',src:'travel',kind:'hysteria2',ms:71},
    {key:'n3',name:'Berlin · TLS',src:'travel',kind:'trojan',meter:true},
    {key:'n4',name:'Osaka · Home',src:'Personal',kind:'ss',ms:45}
  ],
  region:{enabled:true,automatic:true,cached:!demoEmpty,failed:false,
    checked:demoEmpty?0:Math.floor(demoStart/1000)-2100,updated:demoEmpty?0:Math.floor(demoStart/1000)-2100,
    next:demoEmpty?0:Math.floor(demoStart/1000)+84300,domains:108690,v4:4111,v6:1293},
  rules:demoEmpty?[]:[
    {id:'r1',kind:'DOMAIN-SUFFIX',value:'example.org',action:'DIRECT',enabled:true},
    {id:'r2',kind:'DOMAIN',value:'video.example.net',action:'HoshiLinks',enabled:true}
  ]
}
const demoList=['news.example.org','docs.example.com','video.example.net','example.org'].map((host,i)=>({
  host,port:443,network:i===0?'udp':'tcp',node:i%3?'n1':'DIRECT',up:18080*(i+1),down:572400*(i+1),
  start:new Date(demoStart-(i+4)*11000).toISOString(),rule:i%3?'Match':'DomainSuffix'
}))
function seedDemo(){
  for(let i=0;i<=30;i++){
    const d=890000+177500*Math.sin(i*.83)+264000*Math.sin(i*.31+3.6)+12500*i
    samples.push({time:Date.now()-(30-i)*2000,d,u:41400+12300*Math.sin(i*1.35)})
  }
  lastStats={time:Date.now(),down:0,up:0,count:demoList.length}
}
async function api(op){
  if(op==='status')return demoState
  if(op==='advancedInfo')return {
    current:{mtu:1400,stack:'gvisor',dns:['https://dns.google/dns-query','https://cloudflare-dns.com/dns-query']},
    links:{lan:1400,wan:1400,recommended:1400},trial:null,
    backup:{at:Math.floor(demoStart/1000)-7200,settings:{mtu:1380,stack:'mixed',dns:['tls://dns.google']}}
  }
  const elapsed=(Date.now()-demoStart)/1000
  if(['connections','traffic'].includes(op))return {
    count:demoList.length,connections:demoList,down:Math.round(1250024*elapsed+200000*Math.sin(elapsed)),
    up:Math.round(44102*elapsed+10000*Math.cos(elapsed))
  }
  throw Error('当前为只读演示。请勿在这里输入真实凭据。')
}
