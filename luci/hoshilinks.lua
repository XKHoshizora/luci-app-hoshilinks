-- SPDX-License-Identifier: GPL-3.0-only
module("luci.controller.hoshilinks", package.seeall)
local dispatcher = require "luci.dispatcher"
local http = require "luci.http"
local sys = require "luci.sys"
local n = require "nixio"
local fs = require "nixio.fs"
local json = require "luci.jsonc"

function index()
    entry({"admin","network","hoshilinks"}, call("show"), "HoshiLinks", 65)
    entry({"admin","network","hoshilinks","apply"}, post("change")).leaf = true
end

local function allowed()
    http.header("Cache-Control","private, no-store")
    http.header("Referrer-Policy","no-referrer")
    http.header("X-Content-Type-Options","nosniff")
    if dispatcher.context.authuser == "root" then return true end
    http.status(403, "Forbidden")
    return false
end

function show()
    if not allowed() then return end
    http.header("Content-Security-Policy","default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self' https://www.gstatic.com/generate_204; form-action 'self'; base-uri 'none'; frame-ancestors 'self'; img-src data:")
    http.prepare_content("text/html; charset=UTF-8")
    require("luci.template").render("hoshilinks",{
        csrf=dispatcher.context.authtoken,
        dest=dispatcher.build_url("admin","network","hoshilinks","apply"),
        back=dispatcher.build_url("admin","status","overview")
    })
end

-- Pipe the JSON body to a fixed executable, never through a shell or argv.
local function call_helper(payload)
    local inp,send=n.pipe()
    local recv,out=n.pipe()
    if not inp or not recv then return nil end
    local pid=n.fork()
    if pid==0 then
        n.chdir("/")
        local null=n.open("/dev/null","w+")
        if not null then os.exit(1) end
        n.dup(inp,n.stdin)
        n.dup(out,n.stdout)
        n.dup(null,n.stderr)
        inp:close(); send:close(); recv:close(); out:close(); null:close()
        n.exec("/usr/bin/timeout","30","/etc/hoshilinks/hlctl")
        os.exit(1)
    end
    inp:close(); out:close()
    if not pid then send:close(); recv:close(); return nil end
    local offset=1
    while offset<=#payload do
        local count=send:write(payload:sub(offset,offset+4095))
        if not count or count==0 then break end
        offset=offset+count
    end
    send:close()
    local parts,len={},0
    while len<=4*1024*1024 do
        local buf=recv:read(8192)
        if not buf or #buf==0 then break end
        len=len+#buf
        parts[#parts+1]=buf
    end
    recv:close()
    n.waitpid(pid)
    return table.concat(parts)
end

local function started()
    return fs.access("/var/run/hoshilinks/active") and fs.access("/sys/class/net/hl-tun") or false
end

function change()
    if not allowed() then return end
    http.prepare_content("application/json; charset=UTF-8")
    local payload=http.formvalue("payload")
    if type(payload)~="string" or #payload>65536 then
        http.write_json({ok=false,error="请求过大，请分批导入"})
        return
    end
    local obj=json.parse(payload)
    if type(obj)~="table" or type(obj.op)~="string" then
        http.write_json({ok=false,error="无效请求"})
        return
    end
    local op=obj.op
    -- Boot policy and the current session are independent. Only fixed commands
    -- run here and neither "start" nor "stop" changes the boot setting.
    if op=="autostart" or op=="start" or op=="stop" then
        if fs.access("/var/run/hoshilinks/advanced-trial.json") then
            http.write_json({ok=false,error="高级设置正在试用，请先保留或回退"})
            return
        end
        local boot=op=="autostart"
        if boot and type(obj.enabled)~="boolean" then
            http.write_json({ok=false,error="请指定是否开机自启"})
            return
        end
        local want=(boot and obj.enabled) or op=="start"
        local function boot_on()
            return sys.call("/etc/init.d/hoshilinks enabled >/dev/null 2>&1")==0
        end
        local function matches()
            if boot then return boot_on()==want end
            return started()==want
        end
        if want and not started() then
            local cfg=call_helper('{"op":"preflight"}')
            local result=cfg and json.parse(cfg)
            if not result or not result.ok then
                http.write_json({ok=false,error=result and result.error or "配置预检失败，请确认已添加节点"})
                return
            end
        end
        local cmd
        if boot then
            cmd=want and "/etc/init.d/hoshilinks enable" or "/etc/init.d/hoshilinks disable"
        else
            cmd=want and "/etc/init.d/hoshilinks start" or "/etc/init.d/hoshilinks stop"
        end
        local ok=matches()
        if not ok or op=="stop" then
            ok=sys.call(cmd.." >/dev/null 2>&1")==0
            if not boot then
                for i=1,12 do
                    if matches() then break end
                    n.nanosleep(1)
                end
                if want and not matches() then
                    sys.call("/etc/init.d/hoshilinks stop >/dev/null 2>&1")
                end
            end
        end
        if ok and matches() then http.write_json({ok=true})
        else http.write_json({ok=false,error=boot and "开机设置未生效，请刷新后重试" or "VPN 状态未确认，请稍后刷新"}) end
        return
    end
    local raw=call_helper(payload)
    if not raw or #raw<10 or raw:sub(1,1)~="{" then
        http.write_json({ok=false,error="管理进程没有响应，请稍后重试"})
        return
    end
    if op=="status" then
        local boot=sys.call("/etc/init.d/hoshilinks enabled >/dev/null 2>&1")==0
        raw='{"boot":'..tostring(boot)..','..raw:sub(2)
    end
    http.write(raw)
end
