// SPDX-License-Identifier: GPL-3.0-only
mod advanced;
mod core;
mod import;
mod region;
mod state;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use state::Store;
use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
type R<T> = Result<T, &'static str>;
fn err<T>(s: &'static str) -> R<T> {
    Err(s)
}
fn check(test: bool, msg: &'static str) -> R<()> {
    if test { Ok(()) } else { err(msg) }
}
fn valid_name(s: &str) -> R<()> {
    check(
        !s.trim().is_empty()
            && s.chars().count() <= 100
            && !s
                .chars()
                .any(|c| c.is_control() || ('\u{202a}'..='\u{202e}').contains(&c))
            && !s.contains("://"),
        "名称需为 1 到 100 个字符，请勿填写链接",
    )
}
fn clock() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn has_source(config: &Value) -> bool {
    config["proxy-groups"][0]["use"]
        .as_array()
        .is_some_and(|v| !v.is_empty())
}
const NO_NODES: &str = "请先添加至少一个独立节点或订阅";
fn atomic(file: &Path, bytes: &[u8]) -> R<()> {
    let tmp = file.with_extension("pending");
    let mut f = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(&tmp)
        .map_err(|_| "无法创建临时配置")?;
    f.write_all(bytes)
        .and_then(|_| f.sync_all())
        .and_then(|_| fs::rename(&tmp, file))
        .map_err(|_| "存储写入失败")?;
    if let Some(dir) = file.parent() {
        let _ = File::open(dir).and_then(|d| d.sync_all());
    }
    Ok(())
}
struct Layout {
    base: PathBuf,
    run: PathBuf,
    prod: bool,
}
impl Layout {
    fn detect() -> R<Self> {
        let exe = std::env::current_exe().map_err(|_| "路径异常")?;
        let base = exe.parent().ok_or("路径异常")?.to_path_buf();
        let prod = base == Path::new("/etc/hoshilinks");
        let run = if prod {
            PathBuf::from("/var/run/hoshilinks")
        } else {
            base.join("run-test")
        };
        fs::create_dir_all(&run).map_err(|_| "无法创建运行目录")?;
        Ok(Layout { base, run, prod })
    }
    fn lock(&self) -> R<File> {
        let f = self.raw_lock()?;
        self.trial_free()?;
        Ok(f)
    }
    fn raw_lock(&self) -> R<File> {
        let f = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .mode(0o600)
            .open(self.run.join("panel.lock"))
            .map_err(|_| "无法创建锁")?;
        f.try_lock().map_err(|_| "另一个操作正在进行，请稍后重试")?;
        Ok(f)
    }
    fn store(&self) -> R<Store> {
        match fs::read(self.base.join("store.json")) {
            Ok(buf) => serde_json::from_slice(&buf).map_err(|_| "本地节点库读取失败，未覆盖原数据"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Store::default()),
            _ => err("本地节点库不可用"),
        }
    }
    fn template(&self) -> R<Value> {
        let bytes = fs::read(self.base.join("router.json")).map_err(|_| "找不到原始配置")?;
        let base: Value = serde_json::from_slice(&bytes).map_err(|_| "原始配置损坏")?;
        let group = &base["proxy-groups"][0];
        let sources = &base["proxy-providers"];
        check(
            group["name"] == "HoshiLinks"
                && group["type"] == "select"
                && ((group["use"] == json!([]) && sources == &json!({}))
                    || (group["use"] == json!(["HoshiFeed"]) && sources["HoshiFeed"].is_object())),
            "原配置结构不兼容",
        )?;
        Ok(base)
    }
    fn active(&self) -> bool {
        self.run.join("active").exists()
            && (!self.prod || Path::new("/sys/class/net/hl-tun").exists())
    }
    fn refresh_at(&self, id: &str) -> u64 {
        if !id.starts_with("HLF") || !id[3..].bytes().all(|c| c.is_ascii_digit()) {
            return 0;
        }
        fs::read_to_string(self.run.join(id))
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0)
    }
    fn display(&self, s: &Store) -> R<Value> {
        let g = self.group().ok();
        let alive = g.is_some() && self.active();
        let mut nodes = vec![];
        let mut feeds = vec![];
        let mut seen = HashSet::new();
        let mut add = |src: &str,
                       key: &str,
                       raw: &str,
                       kind: &str,
                       last: Option<u64>,
                       meter: bool| {
            if key.is_empty() || !seen.insert(key.to_owned()) {
                return;
            }
            let name = s.labels.get(key).map(String::as_str).unwrap_or(raw);
            nodes.push(json!({"key":key,"name":name,"original":raw,"src":src,"kind":kind,"meter":meter,"hidden":s.hidden.contains_key(key),"ms":last.filter(|n|*n!=0)}));
        };
        let template = self.template()?;
        let has_primary = has_source(&template);
        let provider = if g.is_some() && has_primary {
            self.read("/providers/proxies/HoshiFeed").ok()
        } else {
            None
        };
        let mut total = 0;
        if let Some(a) = provider.as_ref().and_then(|p| p["proxies"].as_array()) {
            for p in a {
                let k = p["name"].as_str().unwrap_or("");
                let delay = p["history"]
                    .as_array()
                    .and_then(|a| a.last())
                    .and_then(|v| v["delay"].as_u64());
                let meter = s.metered.contains_key(k);
                add(
                    "HoshiFeed",
                    k,
                    k,
                    p["type"].as_str().unwrap_or(""),
                    delay,
                    meter,
                );
            }
            total = a.len();
        }
        if has_primary {
            let interval = template["proxy-providers"]["HoshiFeed"]["interval"]
                .as_u64()
                .unwrap_or(0);
            feeds.push(json!({"id":"HoshiFeed","name":"HoshiLinks","builtin":true,"hours":interval/3600,"at":provider.as_ref().and_then(|p|p["updatedAt"].as_str()),"count":total}));
        }
        for f in &s.feeds {
            let at = f.at.max(self.refresh_at(&f.id));
            feeds.push(json!({"id":f.id,"name":f.name,"hours":f.hours,"at":at,"count":f.proxies.len(),"failed":self.run.join(format!("{}.fail",f.id)).exists()}));
            for p in &f.proxies {
                let n = p["name"].as_str().unwrap_or("");
                add(
                    &f.id,
                    &format!("{}|{}", f.id, n),
                    n,
                    p["type"].as_str().unwrap_or(""),
                    None,
                    s.metered.contains_key(&format!("{}|{}", f.id, n)),
                );
            }
        }
        for n in &s.local {
            add(
                "Personal",
                &n.id,
                n.proxy["name"].as_str().unwrap_or(""),
                n.proxy["type"].as_str().unwrap_or(""),
                None,
                s.metered.contains_key(&n.id),
            )
        }
        let now = g.as_ref().and_then(|v| v["now"].as_str()).unwrap_or("");
        Ok(
            json!({"active":alive,"now":now,"nodes":nodes,"feeds":feeds,"rules":s.rules,"region":self.region_status(&s.region),"rev":s.rev,"starting":g.is_none()&&self.active(),"configured":has_primary||!s.local.is_empty()||!s.feeds.is_empty()}),
        )
    }
    fn write(&self, s: &Store, want: &str) -> R<()> {
        let bytes = serde_json::to_vec(s).map_err(|_| "无法编码节点库")?;
        check(
            bytes.len() <= 3 * 1024 * 1024,
            "配置超过 3 MiB，请精简订阅以保护路由器内存",
        )?;
        let template = self.template()?;
        let old = self.store()?.config(template.clone());
        let next = s.config(template);
        let active = self.active();
        let changed = old != next;
        let dst = self.base.join("store.json");
        check(
            !active || has_source(&next),
            "请暂停服务后再移除最后一个来源",
        )?;
        if changed && has_source(&next) {
            self.test(&next)?;
            if active && let Err(e) = self.apply(&next, want) {
                self.apply(&old, want)
                    .map_err(|_| "自动恢复未确认，请重新启用服务以载入原配置")?;
                return err(e);
            }
        }
        if let Err(e) = atomic(&dst, &bytes) {
            if active && changed {
                self.apply(&old, want)?
            }
            return err(e);
        }
        Ok(())
    }
    fn refreshed(&self, id: &str) -> R<()> {
        check(
            id.starts_with("HLF") && id[3..].bytes().all(|b| b.is_ascii_digit()),
            "无效的订阅标识",
        )?;
        atomic(&self.run.join(id), clock().to_string().as_bytes())?;
        let _ = fs::remove_file(self.run.join(format!("{id}.fail")));
        Ok(())
    }
    fn perform(&self, o: &Value) -> R<Value> {
        let op = o["op"].as_str().unwrap_or("");
        if op.starts_with("advanced") {
            return self.advanced(op, o);
        }
        if op == "traffic" || op == "connections" {
            return self.traffic(op == "connections");
        }
        if op == "status" {
            return self.display(&self.store()?);
        }
        if op == "updateRegion" {
            return self.update_region(false, false);
        }
        let _lock = if op != "delay" {
            Some(self.lock()?)
        } else {
            None
        };
        let mut s = self.store()?;
        if op == "preflight" {
            let profile = self.restore_region()?.config(self.template()?);
            check(has_source(&profile), NO_NODES)?;
            self.test(&profile)?;
            return Ok(json!({}));
        }
        if op != "delay" && op != "refresh" && op != "select" {
            check(
                o["rev"].as_u64() == Some(s.rev),
                "配置已发生变化，请刷新页面后再保存",
            )?
        }
        let id = o["id"].as_str().unwrap_or("");
        if op == "refresh" && id == "HoshiFeed" {
            self.refresh()?;
            return Ok(json!({}));
        }
        let g = if self.active() {
            Some(self.group()?)
        } else {
            None
        };
        let now = g.as_ref().and_then(|v| v["now"].as_str()).unwrap_or("");
        let mut refreshed = None;
        match op {
            "delay" | "select" | "hide" | "alias" | "restore" | "meter" => {
                let view = self.display(&s)?;
                let item = view["nodes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|v| v["key"] == id)
                    .ok_or("线路已变化，请刷新页面")?;
                let src = item["src"].as_str().unwrap();
                if op == "select" || op == "delay" {
                    check(
                        view["active"] == true && item["hidden"] != true,
                        "请先启用服务或恢复该节点",
                    )?;
                    check(
                        item["meter"] != true || o["confirmed"] == true,
                        "请单独确认计量节点操作",
                    )?;
                    if op == "delay" {
                        return self.delay(src, id);
                    }
                    self.choose(id)?;
                    return Ok(json!({}));
                }
                check(src != "Personal" || op == "meter", "请在独立节点中编辑")?;
                if op == "meter" {
                    if o["enabled"].as_bool().ok_or("缺少计量设置")? {
                        s.metered.insert(id.to_owned(), src.to_owned());
                    } else {
                        s.metered.remove(id);
                    }
                } else if op == "hide" {
                    check(id != now, "请先切换到另一条线路")?;
                    check(
                        !(src == "HoshiFeed" && view["nodes"][0]["key"] == id),
                        "默认主线路不可隐藏",
                    )?;
                    s.hidden.insert(id.into(), src.into());
                } else if op == "restore" {
                    s.hidden.remove(id);
                } else {
                    let new = o["name"].as_str().unwrap_or("").trim();
                    if new.is_empty() || item["original"] == new {
                        s.labels.remove(id);
                    } else {
                        valid_name(new)?;
                        s.labels.insert(id.into(), new.into());
                    }
                }
            }
            "add" | "edit" | "delete" => s.local_change(op, o, now)?,
            "saveFeed" | "feedDelete" | "refresh" => {
                let rev = serde_json::to_vec(&s).unwrap();
                s.feed_change(op, o, now)?;
                if op == "refresh" || op == "saveFeed" {
                    let uid = if id.is_empty() {
                        &s.feeds.last().ok_or("订阅不存在")?.id
                    } else {
                        id
                    };
                    if op == "refresh" || !o["url"].as_str().unwrap_or("").trim().is_empty() {
                        refreshed = Some(uid.to_owned());
                    }
                }
                if serde_json::to_vec(&s).unwrap() == rev {
                    if let Some(uid) = refreshed {
                        self.refreshed(&uid)?;
                    }
                    return Ok(json!({}));
                }
            }
            "regionSettings" => s.region.settings(o)?,
            "saveRule" | "dropRule" | "toggleRule" | "moveRule" => s.rule_change(op, o)?,
            _ => return err("未知操作"),
        }
        s.rev += 1;
        self.write(&s, now)?;
        if let Some(uid) = refreshed {
            self.refreshed(&uid)?;
        }
        if op == "feedDelete" {
            let _ = fs::remove_file(self.run.join(id));
            let _ = fs::remove_file(self.run.join(format!("{id}.fail")));
        }
        Ok(json!({"rev":s.rev}))
    }
}

fn start() -> R<Value> {
    let l = Layout::detect()?;
    let arg = std::env::args().nth(1).unwrap_or_default();
    match arg.as_str() {
        "advanced-watch" | "advanced-probe" => return l.worker(arg == "advanced-probe"),
        "prepare" => {
            let _guard = l.raw_lock()?;
            l.settle_restart()?;
            let conf = l.restore_region()?.config(l.template()?);
            check(has_source(&conf), NO_NODES)?;
            atomic(
                &l.run.join("runtime.json"),
                &serde_json::to_vec(&conf).unwrap(),
            )?;
            return Ok(json!({}));
        }
        "ready" => {
            l.group()?;
            l.verify_region(&l.store()?.config(l.template()?))?;
            return Ok(json!({}));
        }
        "region-import" => return l.update_region(false, true),
        "sync" => {
            if !l.active() {
                return Ok(json!({}));
            }
            let _ = l.update_region(true, false);
            for f in l.store()?.feeds {
                let tick = l.refresh_at(&f.id).max(f.at);
                if f.hours > 0
                    && (clock() >= tick + f.hours * 3600 || tick > clock() + 300)
                    && l.perform(&json!({"id":&f.id,"op":"refresh"})).is_err()
                {
                    let _ = atomic(&l.run.join(format!("{}.fail", f.id)), b"1");
                }
            }
            return Ok(json!({}));
        }
        "" => {}
        _ => return err("无效命令"),
    }
    let mut buf = Vec::new();
    std::io::stdin()
        .take(65537)
        .read_to_end(&mut buf)
        .map_err(|_| "请求读取失败")?;
    check(buf.len() <= 65536, "请分批添加节点")?;
    let v: Value = serde_json::from_slice(&buf).map_err(|_| "无法解析请求")?;
    l.perform(&v)
}
fn main() {
    // Files containing private data and volatile runtime files must be owner-only.
    unsafe {
        libc::umask(0o077);
    }
    std::panic::set_hook(Box::new(|_| {}));
    match start() {
        Ok(v) => println!("{}", json!({"ok":true,"data":v})),
        Err(e) => {
            println!("{}", json!({"ok":false,"error":e}));
            std::process::exit(1)
        }
    }
}

#[cfg(test)]
mod live_core;
#[cfg(test)]
mod tests;
