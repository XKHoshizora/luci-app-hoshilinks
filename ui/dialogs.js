// SPDX-License-Identifier: GPL-3.0-only
const modal=$('modal')
const field=(title,name,opts={})=>`<label>${esc(title)}<input class="input" name="${name}" value="${esc(opts.value)}" placeholder="${esc(opts.placeholder)}" type="${opts.type||'text'}" ${opts.required?'required':''} autocomplete="off" spellcheck="false" autocapitalize="off" maxlength="${opts.max||100}"></label>`
function selectField(label,k,items,selected=''){
  return `<label>${esc(label)}<select name="${k}">${Object.entries(items).map(([v,t])=>`<option value="${esc(v)}" ${String(selected)===v?'selected':''}>${esc(t)}</option>`).join('')}</select></label>`
}
const rowAction=(act,text,icon,cls='')=>`<button class="${cls}" data-act="${act}" type="button">${ic(icon)}${esc(text)}</button>`
function dialog(title,inside,save,fn,danger=false){
  openAction=fn
  modal.innerHTML=`<form id="editor" autocomplete="off"><div class="dialog-top"><h2 id="modalTitle">${esc(title)}</h2>${iconBtn('cancel','关闭','close')}</div>
    ${save?`<div class="content">${inside}<p class="error" hidden id="formError" role="alert"></p></div>
    <div class="dialog-foot">${btn('cancel','取消','','')}<button id="submit" class="btn ${danger?'danger':'main'}" type="submit">${esc(save)}</button></div>`:`<div class="menu">${inside}</div>`}</form>`
  if(!modal.open)modal.showModal()
  modal.scrollTop=0
  const el=modal.querySelector('textarea,input:not([type=hidden]),select')
  if(el&&innerWidth>675)el.focus()
}
function dismiss(){
  modal.close();modal.replaceChildren();openAction=null
}
function confirmAction(title,copy,btn,fn,danger=false){
  dialog(title,`<p>${esc(copy)}</p>`,btn,fn,danger)
}
function nodeMenu(i,n){
  const own=n.src==='Personal'
  dialog(n.name,
    (data.active&&!n.hidden?rowAction('delay:'+i,'测试延迟','test'):'')+
    rowAction('meter:'+i,n.meter?'取消计量标记':'标记为计量节点','info')+
    (own?rowAction('editNode:'+i,'编辑独立节点','edit')+rowAction('removeNode:'+i,'删除独立节点','trash','dangertext'):
      rowAction('alias:'+i,'修改本机显示名称','edit')+(n.hidden?rowAction('restore:'+i,'恢复显示','sync'):n.src==='HoshiFeed'&&i===0?'':rowAction('hide:'+i,'在本机隐藏','hide'))))
}
function editor(n){
  const mode=n?'编辑独立节点':'添加独立节点'
  dialog(mode,
    `<div class="modeSwitch"><span>粘贴链接</span><button type="button" id="manualMode">手动填写</button></div><label>${n?'替换链接（留空保留原配置）':'节点链接'}<textarea class="input" rows="4" spellcheck="false" name="links" autocomplete="off" autocorrect="off" autocapitalize="off" placeholder="${n?'只改名称时无需填写':'粘贴节点链接，支持每行一条'}" ${n?'':'required'}></textarea></label>`+
    field(n?'节点名称':'节点名称（可选）','name',{value:n?.name,placeholder:'默认读取链接中的名称',required:!!n})+
    `<p class="hint">支持 VLESS、Hysteria2、Trojan、SS、VMess 和 TUIC。链接在路由器本地处理，订阅更新不会覆盖独立节点。</p>
    <p class="hint">请仅在可信的主网络中提交。保存时会校验并重载配置，部分已有连接可能重连。</p>`,
    n?'保存修改':'导入节点',async v=>{
      const count=v.links.trim().split(/\r?\n/).filter(x=>x.trim()).length
      await save(n?'edit':'add',{id:n?.key,...v},n?'已保存独立节点':`已导入 ${count} 个独立节点`,()=>{tab='local';q='';pageNum=1;if(n)testByKey.delete(n.key)})
    })
  $('manualMode').onclick=()=>manualEditor(n)
}
function feedForm(f){
  const opts={1:'每 1 小时',3:'每 3 小时',6:'每 6 小时',12:'每 12 小时',24:'每 24 小时',48:'每 48 小时',0:'仅手动更新'}
  dialog(f?'编辑订阅':'添加订阅',field('订阅名称','name',{value:f?.name,placeholder:'便于识别的名称',required:true})+
    field(f?'替换地址（留空保留原地址）':'HTTPS 订阅地址','url',{type:'password',max:4095,placeholder:'粘贴可直接下载的 HTTPS 链接',required:!f})+
    selectField('更新周期','hours',opts,f?.hours??12)+
    '<p class="hint">仅导入节点。支持 Clash YAML、节点链接列表和 Base64 订阅，最大 512 KiB。地址仅用于路由器直接下载，不发送给转换服务。请使用受信任的来源。</p>',
    f?'保存订阅':'添加并更新',v=>save('saveFeed',{...v,id:f?.id,hours:Number(v.hours)},f?'已保存订阅':'订阅已添加'))
}
function ruleForm(r){
  dialog(r?'编辑规则':'添加规则',selectField('匹配类型','kind',rules,r?.kind||'DOMAIN-SUFFIX')+
    field('匹配内容','value',{value:r?.value,required:true,max:254,placeholder:'例如 example.org'})+
    selectField('访问方式','action',targets,r?.action||'HoshiLinks')+
    '<p class="hint" id="ruleHint"></p><p class="hint">直连会绕过代理，拦截会拒绝匹配的访问。按列表顺序生效，保存会重载配置。</p>',
    '保存规则',v=>save('saveRule',{...v,id:r?.id,enabled:r?.enabled??true},'已保存规则'))
  const input=$('editor').elements.kind
  function change(){
    $('ruleHint').textContent=({
      'DOMAIN-SUFFIX':'填写根域名，同时匹配其子域名。例如 example.org。',
      'DOMAIN':'仅匹配完整域名，不要填写协议和路径。','DOMAIN-KEYWORD':'匹配域名中包含的关键词。',
      'IP-CIDR':'填写 IPv4 地址及前缀长度。仅匹配已有目标地址，不触发额外解析。',
      'IP-CIDR6':'填写 IPv6 地址及前缀长度。仅匹配已有目标地址，不触发额外解析。',
      'NETWORK':'填写 TCP 或 UDP。','DST-PORT':'填写一个目标端口，例如 443。'
    })[input.value]
    $('editor').elements.value.placeholder=input.value.startsWith('DOMAIN')?'例如 example.org':input.value==='NETWORK'?'TCP 或 UDP':input.value==='DST-PORT'?'例如 443':'请填写地址段和前缀长度'
  }
  input.onchange=change;change()
}
modal.addEventListener('cancel',e=>{e.preventDefault();if(!pending)dismiss()})
modal.addEventListener('submit',async e=>{
  e.preventDefault()
  if(pending||!openAction)return
  const v=Object.fromEntries(new FormData(e.target))
  const button=$('submit'),label=button.textContent
  button.disabled=true;button.textContent='处理中…';$('formError').hidden=true
  try{await openAction(v);dismiss()}catch(e){
    if($('formError')){$('formError').textContent=e.message;$('formError').hidden=false}
    button.disabled=false;button.textContent=label
  }
})
