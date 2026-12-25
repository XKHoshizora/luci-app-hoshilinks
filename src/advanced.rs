// SPDX-License-Identifier: GPL-3.0-only
//! Only the three user-editable fields may cross the LuCI boundary. Never send a
//! core profile, a provider URL, or a control-socket response to the web client.
use crate::{Layout, R, Store, Value, atomic, check, clock, err, import, json};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::Read,
    net::IpAddr,
    os::unix::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const TRIAL: &str = "advanced-trial.json";
const REPORT: &str = "advanced-result.json";
const BACKUP: &str = "advanced-backup.json";
const INVALID: &str = "请检查 MTU、协议栈和 DNS 地址";
const DNS_ERROR: &str = "请填写公网 IP、标准 DoH 或 DoT 地址，不支持账号、参数或自定义路径";
const BUSY: &str = "高级设置正在试用，请先保留或回退";
const STALE: &str = "原设置已变化，请刷新后重新核对";
const UNSAFE: &str = "请先切换到非计量线路，再检测或试用";
const STORAGE: &str = "无法安全保存设置，已取消操作";
const EXPIRED: &str = "试用已结束，请刷新查看结果";
const DEFAULT_SECONDS: u64 = 60;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Settings {
    mtu: u16,
    stack: String,
    dns: Vec<String>,
}
fn dns_name(host: &str) -> bool {
    if let Ok(ip) = host.parse::<IpAddr>() {
        return import::public(ip);
    }
    let s = host.to_ascii_lowercase();
    s.len() <= 253
        && s.contains('.')
        && s.split('.').all(|part| {
            (1..=63).contains(&part.len())
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
        && s.rsplit('.').next().is_some_and(|tld| {
            tld.len() >= 2
                && tld.bytes().all(|b| b.is_ascii_alphabetic())
                && !matches!(
                    tld,
                    "local"
                        | "localhost"
                        | "lan"
                        | "localdomain"
                        | "invalid"
                        | "internal"
                        | "arpa"
                        | "onion"
                        | "test"
                )
        })
}
fn valid_dns(s: &str) -> bool {
    if s.len() > 290
        || !s.is_ascii()
        || s.bytes()
            .any(|b| b.is_ascii_whitespace() || b.is_ascii_control())
    {
        return false;
    }
    if let Ok(ip) = s.parse::<IpAddr>() {
        return import::public(ip);
    }
    let (authority, port) = if let Some(h) = s
        .strip_prefix("https://")
        .and_then(|v| v.strip_suffix("/dns-query"))
    {
        (h, ":443")
    } else if let Some(h) = s.strip_prefix("tls://") {
        (h, ":853")
    } else {
        return false;
    };
    let host = authority.strip_suffix(port).unwrap_or(authority);
    if let Some(ip) = host.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
        return ip
            .parse::<std::net::Ipv6Addr>()
            .is_ok_and(|v| import::public(IpAddr::V6(v)));
    }
    !host.contains(':') && dns_name(host)
}
impl Settings {
    fn parse(v: &Value) -> R<Self> {
        let fields: Self = serde_json::from_value(v.clone()).map_err(|_| INVALID)?;
        fields.validate()?;
        Ok(fields)
    }
    fn from_profile(profile: &Value) -> R<Self> {
        Self::parse(
            &json!({"mtu":profile["tun"]["mtu"],"stack":profile["tun"]["stack"],"dns":profile["dns"]["nameserver"]}),
        )
    }
    fn validate(&self) -> R<()> {
        check(
            (1280..=1500).contains(&self.mtu),
            "MTU 需要是 1280 到 1500 之间的整数",
        )?;
        check(
            matches!(self.stack.as_str(), "gvisor" | "mixed" | "system" | "mips"),
            "不支持此协议栈",
        )?;
        check(
            (1..=4).contains(&self.dns.len()),
            "请设置 1 到 4 个 DNS 服务器",
        )?;
        let mut names = HashSet::new();
        for entry in &self.dns {
            check(valid_dns(entry), DNS_ERROR)?;
            check(names.insert(entry.to_ascii_lowercase()), "DNS 地址不能重复")?;
        }
        Ok(())
    }
    fn merge(&self, mut profile: Value) -> Value {
        profile["tun"]["mtu"] = json!(self.mtu);
        profile["tun"]["stack"] = json!(self.stack);
        profile["dns"]["nameserver"] = json!(self.dns);
        profile
    }
}
fn mtu(device: &str) -> Option<u16> {
    if device.is_empty()
        || device.len() > 15
        || !device
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        || device.starts_with('.')
    {
        return None;
    }
    fs::read_to_string(format!("/sys/class/net/{device}/mtu"))
        .ok()?
        .trim()
        .parse()
        .ok()
}
fn recommend(lan: Option<u16>, wan: Option<u16>) -> u16 {
    lan.into_iter()
        .chain(wan)
        .min()
        .unwrap_or(1400)
        .clamp(1280, 1500)
}
fn links(prod: bool) -> Value {
    let (mut lan, mut wan) = (None, None);
    if prod {
        lan = mtu("br-lan");
        let routing = fs::read_to_string("/proc/net/route").unwrap_or_default();
        wan = routing
            .lines()
            .filter_map(|line| {
                let mut cols = line.split_whitespace();
                let name = cols.next()?;
                if cols.next()? == "00000000" && name != "hl-tun" && name != "lo" {
                    mtu(name)
                } else {
                    None
                }
            })
            .min()
            .or_else(|| mtu("eth0"));
    }
    json!({"lan":lan,"wan":wan,"recommended":recommend(lan,wan)})
}
#[derive(Clone, Serialize, Deserialize)]
struct Snapshot {
    at: u64,
    settings: Settings,
}
#[derive(Serialize, Deserialize)]
struct Trial {
    id: String,
    deadline: u64,
    rev: u64,
    previous: Snapshot,
    candidate: Settings,
    node: String,
    provider: String,
    phase: String,
}
fn ticks() -> u64 {
    // CLOCK_MONOTONIC is unaffected by NTP or changes to the router's date.
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) } == 0 {
        ts.tv_sec as u64
    } else {
        u64::MAX
    }
}
fn save(path: &Path, v: &impl Serialize) -> R<()> {
    atomic(path, &serde_json::to_vec(v).map_err(|_| STORAGE)?)
}
fn restore_point(base: &Path) -> Option<Snapshot> {
    let s: Snapshot = serde_json::from_slice(&fs::read(base.join(BACKUP)).ok()?).ok()?;
    s.settings.validate().ok()?;
    Some(s)
}
fn new_id() -> R<String> {
    let mut bytes = [0u8; 16];
    File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .map_err(|_| STORAGE)?;
    Ok(u128::from_ne_bytes(bytes).to_string())
}
impl Trial {
    fn remaining(&self) -> u64 {
        self.deadline.saturating_sub(ticks()).min(DEFAULT_SECONDS)
    }
    fn view(&self) -> Value {
        json!({"id":self.id,"remaining":self.remaining(),"phase":self.phase,
            "candidate":self.candidate,"previous":self.previous.settings})
    }
    fn verify(&self, template: &Value, s: &Store) -> R<()> {
        self.candidate.validate()?;
        check(
            self.rev == s.rev && Settings::from_profile(template)? == self.previous.settings,
            STALE,
        )
    }
}

impl Layout {
    fn trial(&self) -> R<Trial> {
        serde_json::from_slice(&fs::read(self.run.join(TRIAL)).map_err(|_| EXPIRED)?)
            .map_err(|_| STORAGE)
    }
    pub(super) fn trial_free(&self) -> R<()> {
        check(!self.run.join(TRIAL).exists(), BUSY)
    }
    // Called with panel.lock held, before starting a new core. An interrupted
    // trial must not block administration once the saved template is reloaded.
    pub(super) fn settle_restart(&self) -> R<()> {
        if !self.run.join(TRIAL).exists() {
            return Ok(());
        }
        let a = self.trial()?;
        // The watchdog may have released the lock to restart the service while
        // restoring a broken TUN. Leave its report to that process.
        if a.phase == "reverting" && ticks() < a.deadline.saturating_add(30) {
            return Ok(());
        }
        let saved = Settings::from_profile(&self.template()?)?;
        if saved == a.candidate {
            self.finish_trial(&a, "saved", "已加载上次确认的设置")?;
        } else if saved == a.previous.settings {
            self.finish_trial(&a, "rolledBack", "试用期间服务重新启动")?;
        } else {
            self.finish_trial(&a, "attention", "配置已变化，请核对上次保存的设置")?;
        }
        Ok(())
    }
    fn progress(&self) -> R<Value> {
        if self.run.join(TRIAL).exists() {
            return Ok(self.trial()?.view());
        }
        Ok(fs::read(self.run.join(REPORT))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or(Value::Null))
    }
    pub(super) fn advanced(&self, op: &str, o: &Value) -> R<Value> {
        match op {
            "advancedInfo" => {
                let template = self.template()?;
                let fields = Settings::from_profile(&template)
                    .map_err(|_| "当前配置含暂不支持的参数，已保持原状")?;
                Ok(
                    json!({"current":fields,"backup":restore_point(&self.base),"links":links(self.prod),"trial":self.progress()?}),
                )
            }
            "advancedProgress" => self.progress(),
            "advancedKeep" | "advancedUndo" => self.vote(o, op == "advancedKeep"),
            "advancedTry" | "advancedCheck" => {
                let _guard = self.lock()?;
                let s = self.store()?;
                let (node, provider) = self.probe_target(&s)?;
                let template = self.template()?;
                let fields = Settings::from_profile(&template)?;
                if op == "advancedCheck" {
                    self.verify_online(&s, &fields, &node, &provider)?;
                    return Ok(json!({"passed":true}));
                }
                check(
                    o["rev"].as_u64() == Some(s.rev) && Settings::parse(&o["before"])? == fields,
                    STALE,
                )?;
                let next = Settings::parse(&o["settings"])?;
                check(fields != next, "当前设置没有变化")?;
                let profile = s.config(next.merge(template));
                self.test(&profile)?;
                let trial = Trial {
                    id: new_id()?,
                    rev: s.rev,
                    deadline: ticks().checked_add(DEFAULT_SECONDS).ok_or(EXPIRED)?,
                    previous: Snapshot {
                        at: clock(),
                        settings: fields,
                    },
                    candidate: next,
                    node,
                    provider,
                    phase: "testing".into(),
                };
                self.launch(&trial)?;
                Ok(trial.view())
            }
            _ => err("无效的高级设置操作"),
        }
    }
    fn probe_target(&self, s: &Store) -> R<(String, String)> {
        check(self.active(), "请先启用 VPN，再测试或应用设置")?;
        let display = self.display(s)?;
        let node = display["now"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or("当前节点不可用")?;
        let item = display["nodes"]
            .as_array()
            .and_then(|a| a.iter().find(|v| v["key"] == node))
            .ok_or("找不到当前节点")?;
        check(item["meter"] == false, UNSAFE)?;
        let src = item["src"].as_str().ok_or("当前节点来源不可用")?;
        Ok((node.into(), src.into()))
    }
    fn verify_tunnel(&self, fields: &Settings, node: &str) -> R<()> {
        check(
            self.active() && self.group()?["now"] == node,
            "原节点未恢复",
        )?;
        if self.prod {
            let tun = &self.read("/configs")?["tun"];
            check(
                tun["enable"] == true
                    && tun["stack"]
                        .as_str()
                        .is_some_and(|s| s.eq_ignore_ascii_case(&fields.stack))
                    && mtu("hl-tun") == Some(fields.mtu),
                "隧道参数未生效",
            )?;
            for af in ["-4", "-6"] {
                let out = Command::new("/sbin/ip")
                    .args([af, "route", "show", "table", "19842"])
                    .output()
                    .map_err(|_| "无法读取转发状态")?;
                check(
                    out.status.success()
                        && String::from_utf8_lossy(&out.stdout)
                            .lines()
                            .any(|s| s.contains("dev hl-tun")),
                    "主网转发尚未恢复",
                )?;
            }
        }
        Ok(())
    }
    fn verify_online(&self, s: &Store, fields: &Settings, node: &str, provider: &str) -> R<()> {
        self.verify_tunnel(fields, node)?;
        self.verify_region(&s.config(fields.merge(self.template()?)))?;
        let dns = self
            .read("/dns/query?name=www.gstatic.com&type=A")
            .map_err(|_| "DNS 检测失败")?;
        check(
            dns["Status"] == 0
                && dns["Answer"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|r| r["type"] == 1 || r["Type"] == 1)),
            "DNS 未返回地址",
        )?;
        check(
            self.delay(provider, node)?["delay"]
                .as_u64()
                .is_some_and(|v| v > 0),
            "当前节点的 HTTPS 检测未通过",
        )
    }
    fn vote(&self, o: &Value, keep: bool) -> R<Value> {
        let a = self.trial()?;
        check(o["id"] == a.id && a.remaining() > 0, EXPIRED)?;
        if keep {
            check(
                a.phase == "confirm" && o["browser"] == true,
                "请先完成联网检测",
            )?
        }
        let f = self.run.join(format!("advanced-{}.vote", a.id));
        // First decision wins, even if two administrators have the page open.
        use std::io::Write;
        let mut vote = File::create_new(f).map_err(|_| "已经收到操作，请等待结果")?;
        vote.write_all(if keep { b"keep" } else { b"undo" })
            .map_err(|_| STORAGE)?;
        Ok(json!({"received":true}))
    }
    fn launch(&self, a: &Trial) -> R<()> {
        let path = self.run.join(TRIAL);
        let exe = std::env::current_exe().map_err(|_| STORAGE)?;
        // The persistent template remains the restart-safe backup throughout
        // the trial. Also snapshot just these settings in private RAM.
        save(&path, a)?;
        let mut cmd = Command::new(exe);
        cmd.arg("advanced-watch")
            .arg(&a.id)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // Separate from LuCI's 30-second timeout and the browser request.
        unsafe {
            cmd.pre_exec(|| {
                if libc::setsid() == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        if cmd.spawn().is_err() {
            let _ = fs::remove_file(path);
            return err("无法启动回退保护，未更改设置");
        }
        Ok(())
    }
    fn decision(&self, a: &Trial) -> Option<bool> {
        let path = self.run.join(format!("advanced-{}.vote", a.id));
        match fs::read(path).as_deref() {
            Ok(b"keep") => Some(true),
            Ok(b"undo") => Some(false),
            _ => None,
        }
    }
    fn commit_trial(&self, a: &Trial) -> R<()> {
        let original = self.template()?;
        let s = self.store()?;
        a.verify(&original, &s)?;
        self.verify_tunnel(&a.candidate, &a.node)?;
        check(a.remaining() > 0, EXPIRED)?;
        let candidate = a.candidate.merge(original);
        // router.json is the only boot-time commit point. Write the previous
        // values and derived runtime first; never persist an unconfirmed draft.
        let backup = self.base.join(BACKUP);
        let prior = match fs::read(&backup) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(_) => return err(STORAGE),
        };
        save(&self.run.join("runtime.json"), &s.config(candidate.clone()))?;
        save(&backup, &a.previous)?;
        let result = check(a.remaining() > 0, EXPIRED)
            .and_then(|_| save(&self.base.join("router.json"), &candidate));
        if result.is_err() {
            // No commit took place. Preserve the previous restore point too.
            if let Some(bytes) = prior {
                let _ = atomic(&backup, &bytes);
            } else {
                let _ = fs::remove_file(&backup);
            }
        }
        result
    }
    fn run_checks(&self, a: &Trial) -> R<()> {
        a.verify(&self.template()?, &self.store()?)?;
        let (node, provider) = self.probe_target(&self.store()?)?;
        check(a.node == node && a.provider == provider, STALE)?;
        let s = self.store()?;
        let next = s.config(a.candidate.merge(self.template()?));
        check(a.remaining() > 0, EXPIRED)?;
        self.apply(&next, &node)?;
        self.verify_online(&s, &a.candidate, &node, &provider)
    }
    fn bounded_probe(&self, a: &Trial) -> R<()> {
        let mut child = Command::new(std::env::current_exe().map_err(|_| STORAGE)?)
            .arg("advanced-probe")
            .arg(&a.id)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "无法启动检测")?;
        let started = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(code)) if code.success() => return Ok(()),
                Ok(Some(_)) => {
                    let mut body = Vec::new();
                    if let Some(out) = child.stdout.take() {
                        let _ = out.take(1024).read_to_end(&mut body);
                    }
                    let v: Value = serde_json::from_slice(&body).unwrap_or_default();
                    return err(match v["error"].as_str() {
                        Some("DNS 检测失败" | "DNS 未返回地址") => "DNS 检测失败",
                        Some("当前节点的 HTTPS 检测未通过") => "节点 HTTPS 检测失败",
                        Some("隧道参数未生效") => "隧道参数未生效",
                        _ => "路由器未能应用或验证新设置",
                    });
                }
                Ok(None)
                    if started.elapsed() < Duration::from_secs(35)
                        && a.remaining() > 0
                        && self.decision(a) != Some(false) =>
                {
                    thread::sleep(Duration::from_millis(180))
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return err(if self.decision(a) == Some(false) {
                        "已取消试用"
                    } else {
                        "联网检测超时"
                    });
                }
            }
        }
    }
    fn try_until_confirmed(&self, a: &mut Trial) -> R<()> {
        self.bounded_probe(a)?;
        a.phase = "confirm".to_owned();
        save(&self.run.join(TRIAL), a)?;
        loop {
            check(a.remaining() > 0, "未在时限内确认")?;
            match self.decision(a) {
                Some(true) => return self.commit_trial(a),
                Some(false) => return err("已取消试用"),
                None => thread::sleep(Duration::from_millis(180)),
            }
        }
    }
    fn rollback_trial(&self, a: &Trial) -> R<()> {
        let previous = self.template()?;
        let s = self.store()?;
        a.verify(&previous, &s)?;
        let old = s.config(previous);
        // Always try to restore forwarding, even when storage is full.
        let _ = save(&self.run.join("runtime.json"), &old);
        self.apply(&old, &a.node)?;
        self.verify_tunnel(&a.previous.settings, &a.node)
    }
    fn recover_running(&self, a: &Trial) -> R<()> {
        check(self.prod, "未能恢复测试环境")?;
        check(
            Command::new("/etc/init.d/hoshilinks")
                .arg("restart")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success()),
            "服务重载失败",
        )?;
        for _ in 0..30 {
            if self.active() && self.group().is_ok() {
                if self.group()?["now"] != a.node {
                    self.choose(&a.node)?;
                }
                return self.verify_tunnel(&a.previous.settings, &a.node);
            }
            thread::sleep(Duration::from_millis(400))
        }
        err("请检查 VPN 运行状态")
    }
    pub(super) fn worker(&self, probe: bool) -> R<Value> {
        let id = std::env::args().nth(2).ok_or(EXPIRED)?;
        let mut a = self.trial()?;
        check(a.id == id && a.id.parse::<u128>().is_ok(), EXPIRED)?;
        if probe {
            self.run_checks(&a)?;
            return Ok(json!({}));
        }
        // The initiating process holds panel.lock until its response returns.
        let start = Instant::now();
        let lock = loop {
            if let Ok(lock) = self.raw_lock() {
                break lock;
            }
            if start.elapsed() > Duration::from_secs(4) {
                self.finish_trial(&a, "rolledBack", "其他操作正在执行，未应用设置")?;
                return err(BUSY);
            }
            thread::sleep(Duration::from_millis(40))
        };
        check(self.trial()?.id == a.id, EXPIRED)?;
        let result = self.try_until_confirmed(&mut a);
        let reason = match result {
            Ok(()) => return self.finish_trial(&a, "saved", "联网检测通过，设置已保存"),
            Err(reason) => reason,
        };
        a.phase = "reverting".to_owned();
        let _ = save(&self.run.join(TRIAL), &a);
        if self.rollback_trial(&a).is_err() {
            // A new service always reads the untouched template. Its prepare
            // command needs the panel lock, so release it before restarting.
            drop(lock);
            if self.recover_running(&a).is_err() {
                return self.finish_trial(&a, "attention", "原配置已保留，请检查 VPN 运行状态");
            }
        }
        self.finish_trial(&a, "rolledBack", reason)
    }
    fn finish_trial(&self, a: &Trial, phase: &str, message: &str) -> R<Value> {
        let report = json!({"phase":phase,"id":a.id,"message":message,"at":clock()});
        let result = save(&self.run.join(REPORT), &report);
        let _ = fs::remove_file(self.run.join(format!("advanced-{}.vote", a.id)));
        if self.trial().is_ok_and(|v| v.id == a.id) {
            fs::remove_file(self.run.join(TRIAL)).map_err(|_| STORAGE)?;
        }
        result?;
        Ok(report)
    }
}
#[cfg(test)]
mod tests;
