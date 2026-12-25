-- SPDX-License-Identifier: GPL-3.0-only
-- Exercise the actual Lua controller with fake init, HTTP and process modules.
-- This test must never load router packages or invoke a service.
local active,boot,calls,reply,request,preflight,fail,trial
local function noop() end
local dispatcher={context={authuser="root"}}
package.loaded["luci.dispatcher"]=dispatcher
package.loaded["luci.http"]={
    header=noop,prepare_content=noop,status=function(code)reply={code=code}end,
    formvalue=function()return "test" end,write_json=function(result)reply=result end
}
package.loaded["luci.jsonc"]={parse=function(data)
    if data=="test" then return request end
    return {ok=preflight}
end}
package.loaded["nixio.fs"]={access=function(path) if path:match("advanced%-trial%.json$") then return trial end return active end}
package.loaded["nixio"]={
    nanosleep=noop,fork=function()return 1 end,waitpid=noop,
    pipe=function()
        local read=false
        return {close=noop,read=function() if not read then read=true;return "preflight" end end},
               {close=noop,write=function(_,str)return #str end}
    end
}
package.loaded["luci.sys"]={call=function(command)
    local action=assert(command:match("^/etc/init.d/hoshilinks (%a+) >/dev/null 2>&1$"))
    if action=="enabled" then return boot and 0 or 1 end
    table.insert(calls,action)
    if fail then return 1 end
    if action=="stop" then active=false
    elseif action=="start" then active=true
    elseif action=="enable" then boot=true
    elseif action=="disable" then boot=false
    else error("Unexpected action") end
    return 0
end}
assert(loadfile(assert(arg[1])))()
local function perform(op,enabled)
    calls={}
    reply=nil;request={op=op,enabled=enabled}
    luci.controller.hoshilinks.change()
    assert(reply)
    return reply.ok
end
preflight=true
for _,running in ipairs({true,false}) do
    for _,preference in ipairs({true,false}) do
        active=running;boot=preference
        assert(perform("autostart",not preference))
        assert(active==running and boot~=preference and #calls==1)
        assert(perform("autostart",preference))
        assert(perform("stop") and not active and boot==preference)
        assert(perform("start") and active and boot==preference)
        assert(not perform("autostart","true") and #calls==0)
    end
end
trial=true
for _,action in ipairs({"start","stop","autostart"}) do
    assert(not perform(action,true) and #calls==0)
end
trial=false
active=false;boot=false;preflight=false
assert(not perform("start") and #calls==0)
assert(not perform("autostart",true) and #calls==0)
active=true;fail=true
assert(not perform("autostart",true) and not boot and active)
dispatcher.context.authuser="guest"
assert(not perform("stop") and reply.code==403 and #calls==0)
print("Independent runtime and autostart checks passed")
