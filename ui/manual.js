// SPDX-License-Identifier: GPL-3.0-only
// Convert the structured form to the same local parser input as the paste workflow.
function structured(v){
  const raw=v.server.trim().replace(/^\[(.*)\]$/,'$1')
  if(!raw||/[\/\\?#\s@%]/.test(raw)||raw.includes(':')&&!/^[\da-f:.]+$/i.test(raw))throw Error('服务器一栏仅填写域名或地址，不含端口或路径。')
  const port=Number(v.port)
  if(!Number.isInteger(port)||port<1||port>65535)throw Error('请输入 1 至 65535 的端口。')
  const host=raw.includes(':')?'['+raw+']':raw
  const cred=encodeURIComponent(v.auth),sni=v.sni?.trim()||raw
  const query=new URLSearchParams({sni})
  let type=v.protocol,user=cred
  if(type==='reality'){
    type='vless'
    Object.entries({security:'reality',type:'tcp',flow:'xtls-rprx-vision',fp:'chrome',pbk:v.pbk.trim(),sid:v.sid.trim()}).forEach(([k,x])=>query.set(k,x))
  }else if(type==='xhttp'){
    type='vless'
    Object.entries({security:'tls',type:'xhttp',path:v.path.trim(),host:v.host.trim()||sni,mode:v.mode}).forEach(([k,x])=>query.set(k,x))
  }else if(type==='ss'){
    user=encodeURIComponent(v.cipher)+':'+cred
    query.delete('sni')
  }
  return `${type}://${user}@${host}:${port}?${query.toString()}#${encodeURIComponent(v.name.trim())}`
}
function manualEditor(n){
  const protocols={reality:'VLESS · TCP · REALITY Vision',xhttp:'VLESS · XHTTP · TLS',hysteria2:'Hysteria2',trojan:'Trojan · TLS',ss:'Shadowsocks'}
  const extra=()=>{const k=$('editor').elements.protocol.value
    let value=field(k==='xhttp'||k==='reality'?'UUID':'密码','auth',{type:'password',required:true,max:2048})
    if(k!=='ss')value+=field('服务器名称 SNI','sni',{placeholder:'例如 example.org',required:k==='reality',max:253})
    if(k==='reality')value+=field('REALITY 公钥','pbk',{required:true})+field('Short ID','sid',{placeholder:'可留空'})
    if(k==='xhttp')value+=field('请求路径','path',{required:true,value:'/',max:2048})+field('请求域名 Host','host',{placeholder:'默认与 SNI 相同',max:253})+selectField('传输模式','mode',{auto:'自动','packet-up':'packet-up','stream-up':'stream-up','stream-one':'stream-one'},'packet-up')
    if(k==='ss')value+=selectField('加密方式','cipher',{'aes-128-gcm':'AES-128-GCM','aes-256-gcm':'AES-256-GCM','chacha20-ietf-poly1305':'ChaCha20-IETF-Poly1305'})
    $('protocolFields').innerHTML=value
  }
  dialog(n?'替换独立节点参数':'手动填写节点',`<div class="modeSwitch"><button type="button" id="pasteMode">粘贴链接</button><span>手动填写</span></div>`+
    field('节点名称','name',{value:n?.name,required:true,placeholder:'例如 旅行备用'})+selectField('协议','protocol',protocols)+
    `<div class="addressFields">${field('服务器','server',{required:true,placeholder:'域名或地址',max:253})}${field('端口','port',{value:443,type:'number',required:true})}</div><div id="protocolFields"></div>`+
    '<p class="hint">仅在可信主网络填写，保存后不回显凭据。'+(n?'此操作会替换所选节点的参数。':'其他协议可用链接导入。')+'</p>',n?'保存修改':'添加节点',async v=>{
      const links=structured(v)
      await save(n?'edit':'add',{id:n?.key,name:v.name,links},n?'已更新独立节点':'已添加独立节点',()=>{tab='local';q='';pageNum=1;if(n)testByKey.delete(n.key)})
    })
  $('editor').elements.protocol.onchange=extra;extra()
  $('pasteMode').onclick=()=>editor(n)
}
