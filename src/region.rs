// SPDX-License-Identifier: GPL-3.0-only
//! Regional routing is a pair of data-only providers. The local store is the
//! commit point. Network I/O and decoding never hold the main configuration lock.
use crate::{Layout, R, Store, Value, atomic, check, clock, err, fs, json};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::OpenOptions,
    io::{BufRead, BufReader, Read},
    net::IpAddr,
    os::unix::fs::OpenOptionsExt,
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

const DAY: u64 = 86400;
const RETRY: u64 = 3600;
const DOMAIN: &str = "HL-CN-Domain";
const IP: &str = "HL-CN-IP";
const SOURCES: [&str; 2] = [
    "https://raw.githubusercontent.com/MetaCubeX/meta-rules-dat/meta/geo",
    "https://cdn.jsdelivr.net/gh/MetaCubeX/meta-rules-dat@meta/geo",
];
const MAX: [usize; 2] = [2 * 1024 * 1024, 256 * 1024];
const INVALID: &str = "规则文件校验失败";
const UPSTREAM: &str = "暂时无法下载完整的规则库";
const STORAGE: &str = "规则缓存不可用，请检查存储空间";
const BUSY: &str = "规则库正在更新，请稍后查看";
const NOT_LOADED: &str = "内核未完整加载分流规则";

#[derive(Clone, Serialize, Deserialize, Debug)]
struct Version {
    slot: bool,
    hash: String,
    at: u64,
    domains: usize,
    v4: usize,
    v6: usize,
}
impl Version {
    fn filenames(&self) -> [String; 2] {
        let bank = if self.slot { "b" } else { "a" };
        [format!("cn-site-{bank}.mrs"), format!("cn-ip-{bank}.mrs")]
    }
    fn read(&self, root: &Path) -> R<Files> {
        let pair = Files::read(root, self.filenames())?;
        check(pair.hash() == self.hash, INVALID)?;
        Ok(pair)
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Region {
    enabled: bool,
    automatic: bool,
    current: Option<Version>,
    previous: Option<Version>,
}
impl Default for Region {
    fn default() -> Self {
        Self {
            enabled: true,
            automatic: true,
            current: None,
            previous: None,
        }
    }
}
impl Region {
    pub fn settings(&mut self, o: &Value) -> R<()> {
        let enabled = o["enabled"].as_bool().ok_or("缺少分流设置")?;
        let automatic = o["automatic"].as_bool().ok_or("缺少自动更新设置")?;
        self.enabled = enabled;
        self.automatic = automatic;
        Ok(())
    }
    pub fn configure(&self, conf: &mut Value, rules: &mut Vec<String>) {
        let Some(v) = self.current.as_ref().filter(|_| self.enabled) else {
            return;
        };
        // A LAN client can reuse a DNS answer from before the last reload.
        // Match visible web hostnames locally, including shared CDN addresses.
        // Never change the destination or replace explicit operator settings.
        if conf.get("sniffer").is_none() {
            conf["sniffer"] = json!({
                "enable":true,"parse-pure-ip":true,"force-dns-mapping":true,
                "override-destination":false,
                "sniff":{
                    "HTTP":{"ports":[80],"override-destination":false},
                    "TLS":{"ports":[443],"override-destination":false},
                    "QUIC":{"ports":[443],"override-destination":false}
                }
            });
        }
        let [site, net] = v.filenames();
        for (name, behavior, file) in [(DOMAIN, "domain", site), (IP, "ipcidr", net)] {
            conf["rule-providers"][name] = json!({
                "type":"file","format":"mrs","behavior":behavior,"path":format!("./{file}")
            });
        }
        // Already-enabled user rules precede these. Never resolve a hostname
        // just to try the address set. Unmatched traffic uses the manual group.
        rules.push(format!("RULE-SET,{DOMAIN},DIRECT"));
        rules.push(format!("RULE-SET,{IP},DIRECT,no-resolve"));
    }
    fn next(&self, h: &Health) -> u64 {
        if !self.enabled || !self.automatic {
            return 0;
        }
        if h.failed {
            return h.at.saturating_add(RETRY);
        }
        self.current
            .as_ref()
            .map(|v| v.at.max(h.at).saturating_add(DAY))
            .unwrap_or(0)
    }
    fn due(&self, h: &Health, now: u64) -> bool {
        let next = self.next(h);
        self.enabled && self.automatic && (now >= next || next > now.saturating_add(DAY + 300))
    }
}

#[derive(Default, Deserialize, Serialize)]
struct Health {
    at: u64,
    failed: bool,
}

struct Files([Vec<u8>; 2]);
impl Files {
    fn hash(&self) -> String {
        let mut hash = Sha256::new();
        for b in &self.0 {
            hash.update((b.len() as u64).to_be_bytes());
            hash.update(b);
        }
        format!("{:x}", hash.finalize())
    }
    fn check(&self) -> R<()> {
        for (i, b) in self.0.iter().enumerate() {
            check(
                ([64 * 1024, 4096][i]..=MAX[i]).contains(&b.len())
                    && b.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]),
                INVALID,
            )?;
        }
        Ok(())
    }
    fn read(root: &Path, names: [String; 2]) -> R<Self> {
        let mut files = Self([vec![], vec![]]);
        for (i, name) in names.iter().enumerate() {
            fs::File::open(root.join(name))
                .map_err(|_| STORAGE)?
                .take((MAX[i] + 1) as u64)
                .read_to_end(&mut files.0[i])
                .map_err(|_| STORAGE)?;
        }
        files.check()?;
        Ok(files)
    }
    fn write(&self, root: &Path, ver: &Version) -> R<()> {
        for (name, bytes) in ver.filenames().iter().zip(self.0.iter()) {
            atomic(&root.join(name), bytes)?;
        }
        Ok(())
    }
}

fn fetch(source: &str, index: usize) -> R<Vec<u8>> {
    let family = ["geosite", "geoip"][index];
    let url = format!("{source}/{family}/cn.mrs");
    // Fixed HTTPS hosts only. Do not use an inherited system proxy, cookies,
    // user configuration or redirects. Bound streamed bodies even without a size header.
    let mut cmd = Command::new("/usr/bin/curl")
        .env_clear()
        .args([
            "-q",
            "-fsS",
            "--proto",
            "=https",
            "--max-time",
            "6",
            "--connect-timeout",
            "3",
            "--max-filesize",
            &MAX[index].to_string(),
            "--write-out",
            "\n%{http_code}",
            &url,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| UPSTREAM)?;
    let mut bytes = Vec::new();
    let received = cmd
        .stdout
        .take()
        .unwrap()
        .take((MAX[index] + 5) as u64)
        .read_to_end(&mut bytes);
    check(
        cmd.wait().is_ok_and(|v| v.success())
            && received.is_ok()
            && bytes.len() <= MAX[index] + 4
            && bytes.ends_with(b"\n200"),
        UPSTREAM,
    )?;
    bytes.truncate(bytes.len() - 4);
    Ok(bytes)
}
fn download() -> R<Files> {
    for source in SOURCES {
        let pair = std::thread::scope(|s| {
            let domains = s.spawn(|| fetch(source, 0));
            let nets = fetch(source, 1);
            match (domains.join(), nets) {
                (Ok(Ok(d)), Ok(n)) => Some(Files([d, n])),
                _ => None,
            }
        });
        if let Some(f) = pair
            && f.check().is_ok()
        {
            return Ok(f);
        }
    }
    err(UPSTREAM)
}

fn check_domains(reader: impl BufRead) -> R<usize> {
    let mut count = 0;
    let mut sentinels = [false; 3];
    for line in reader.lines() {
        let line = line.map_err(|_| INVALID)?;
        if line.is_empty() {
            continue;
        }
        check(
            line.len() <= 255
                && !matches!(
                    line.as_str(),
                    "+" | "*"
                        | "."
                        | "+."
                        | "+.com"
                        | "+.net"
                        | "+.org"
                        | "+.google.com"
                        | "+.github.com"
                        | "+.example.org"
                ),
            INVALID,
        )?;
        count += 1;
        for (i, s) in ["+.cn", "+.qq.com", "+.baidu.com"].iter().enumerate() {
            sentinels[i] |= line == *s;
        }
    }
    check(
        (30_000..=350_000).contains(&count) && sentinels.iter().all(|b| *b),
        INVALID,
    )?;
    Ok(count)
}

fn check_nets(reader: impl BufRead) -> R<(usize, usize)> {
    let (mut v4, mut v6) = (0, 0);
    let mut cn = false;
    for line in reader.lines() {
        let line = line.map_err(|_| INVALID)?;
        if line.is_empty() {
            continue;
        }
        let (ip, bits) = line.split_once('/').ok_or(INVALID)?;
        let prefix = bits.parse::<u8>().map_err(|_| INVALID)?;
        match ip.parse::<IpAddr>().map_err(|_| INVALID)? {
            IpAddr::V4(a) => {
                check((8..=32).contains(&prefix), INVALID)?;
                let mask = u32::MAX << (32 - prefix);
                let inside = |octets| u32::from_be_bytes(octets) & mask == u32::from(a) & mask;
                check(!inside([8, 8, 8, 8]) && !inside([1, 1, 1, 1]), INVALID)?;
                cn |= inside([223, 5, 5, 5]);
                v4 += 1;
            }
            IpAddr::V6(a) => {
                check(
                    (12..=128).contains(&prefix) && a.segments()[0] & 0xe000 == 0x2000,
                    INVALID,
                )?;
                v6 += 1;
            }
        }
    }
    check(
        cn && (2000..=32_000).contains(&v4) && (300..=16_000).contains(&v6),
        INVALID,
    )?;
    Ok((v4, v6))
}

impl Layout {
    fn region_health(&self) -> Health {
        fs::read(self.run.join("region-health.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
    fn record_check(&self, failed: bool) {
        let _ = atomic(
            &self.run.join("region-health.json"),
            &serde_json::to_vec(&Health {
                at: clock(),
                failed,
            })
            .unwrap(),
        );
    }
    pub fn region_status(&self, area: &Region) -> Value {
        let h = self.region_health();
        let ver = area.current.as_ref();
        let at = ver.map_or(0, |v| v.at);
        json!({
            "enabled":area.enabled,"automatic":area.automatic,"cached":ver.is_some(),
            "checked":h.at.max(at),"updated":at,"failed":h.failed,"next":area.next(&h),
            "domains":ver.map_or(0,|v|v.domains),"v4":ver.map_or(0,|v|v.v4),
            "v6":ver.map_or(0,|v|v.v6)
        })
    }

    // Invoked at boot, not on every control query. Integrity-check the pair before
    // placing it in Mihomo's private home. Recover the prior bank on storage damage.
    pub fn restore_region(&self) -> R<Store> {
        let mut s = self.store()?;
        let Some(v) = &s.region.current else {
            return Ok(s);
        };
        if let Ok(files) = v.read(&self.base) {
            files.write(&self.run, v)?;
            return Ok(s);
        }
        s.region.current = None;
        if let Some(old) = s.region.previous.take()
            && let Ok(files) = old.read(&self.base)
        {
            files.write(&self.run, &old)?;
            s.region.current = Some(old);
        }
        s.rev += 1;
        atomic(
            &self.base.join("store.json"),
            &serde_json::to_vec(&s).unwrap(),
        )?;
        self.record_check(true);
        Ok(s)
    }

    fn decoded<T>(
        &self,
        kind: &str,
        bytes: &[u8],
        inspect: impl FnOnce(BufReader<fs::File>) -> R<T>,
    ) -> R<T> {
        // -t alone need not read the whole provider. Decode each binary with
        // the installed core and reject malformed or unexpectedly broad rules.
        let input = self.run.join("region-check.mrs");
        let output = self.run.join("region-check.txt");
        let _ = fs::remove_file(&output);
        atomic(&input, bytes)?;
        let result = (|| {
            use std::os::unix::process::CommandExt;
            let mut cmd = self.checker();
            cmd.args(["convert-ruleset", kind, "mrs"])
                .arg(&input)
                .arg(&output)
                .current_dir(&self.run)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            // SAFETY: the child does only setrlimit here, before exec. No
            // allocation or locks. Do not allow a compressed file to fill tmpfs.
            unsafe {
                cmd.pre_exec(|| {
                    let limit = libc::rlimit {
                        rlim_cur: 6 * 1024 * 1024,
                        rlim_max: 6 * 1024 * 1024,
                    };
                    if libc::setrlimit(libc::RLIMIT_FSIZE, &limit) != 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                    Ok(())
                });
            }
            check(cmd.status().is_ok_and(|s| s.success()), INVALID)?;
            inspect(BufReader::new(
                fs::File::open(&output).map_err(|_| INVALID)?,
            ))
        })();
        let _ = fs::remove_file(input);
        let _ = fs::remove_file(output);
        result
    }

    pub fn verify_region(&self, conf: &Value) -> R<()> {
        if conf["rule-providers"][DOMAIN].is_null() {
            return Ok(());
        }
        for _ in 0..10 {
            if let Ok(loaded) = self.read("/providers/rules") {
                let info = &loaded["providers"];
                let good = |key: &str, kind: &str, min: u64| {
                    info[key]["behavior"] == kind
                        && info[key]["ruleCount"].as_u64().is_some_and(|v| v >= min)
                };
                if good(DOMAIN, "Domain", 30000) && good(IP, "IPCIDR", 2300) {
                    return Ok(());
                }
            }
            std::thread::sleep(Duration::from_millis(80));
        }
        err(NOT_LOADED)
    }

    pub fn update_region(&self, background: bool, seed: bool) -> R<Value> {
        let job = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(self.run.join("region.lock"))
            .map_err(|_| STORAGE)?;
        job.try_lock().map_err(|_| BUSY)?;
        let before = self.store()?.region;
        if background && (!self.active() || !before.due(&self.region_health(), clock())) {
            return Ok(json!({"skipped":true}));
        }
        check(before.enabled, "请先启用国内直连")?;
        let result = (|| {
            let files = if seed {
                Files::read(&self.run, ["seed-site.mrs".into(), "seed-ip.mrs".into()])?
            } else {
                download()?
            };
            self.install_region(files, background)
        })();
        if !result.as_ref().is_ok_and(|v| v["skipped"] == true) {
            self.record_check(result.is_err());
        }
        result
    }
    fn install_region(&self, files: Files, background: bool) -> R<Value> {
        files.check()?;
        let digest = files.hash();
        let before = self.store()?.region;
        if let Some(ver) = &before.current
            && ver.hash == digest
            && ver.read(&self.base).is_ok()
            && ver.read(&self.run).is_ok()
        {
            return Ok(json!({"changed":false}));
        }
        let domains = self.decoded("domain", &files.0[0], check_domains)?;
        let (v4, v6) = self.decoded("ipcidr", &files.0[1], check_nets)?;
        // Merge with the latest local store after the network round-trip. A
        // manual edit or a pause during a download must not be lost.
        let _lock = self.lock()?;
        let mut s = self.store()?;
        if background && (!self.active() || !s.region.automatic || !s.region.enabled) {
            return Ok(json!({"skipped":true}));
        }
        check(s.region.enabled, "国内直连已关闭")?;
        let old = s.region.current.as_ref();
        if let Some(old) = old {
            check(
                domains * 10 >= old.domains * 7 && v4 * 10 >= old.v4 * 7 && v6 * 10 >= old.v6 * 7,
                "新规则数量异常减少，已保留原版本",
            )?;
        }
        let want = if self.active() {
            self.group()?["now"]
                .as_str()
                .ok_or("当前线路暂时不可用")?
                .to_owned()
        } else {
            String::new()
        };
        let next = Version {
            slot: !old.is_some_and(|v| v.slot),
            hash: digest,
            at: clock(),
            domains,
            v4,
            v6,
        };
        // Never overwrite the active bank. Only the final store rename marks
        // this pair as current, after the existing test/apply/rollback path.
        files.write(&self.run, &next)?;
        files.write(&self.base, &next)?;
        let _ = next.read(&self.base)?;
        s.region.previous = s.region.current.replace(next);
        s.rev += 1;
        self.write(&s, &want)?;
        Ok(json!({"changed":true}))
    }
}

#[cfg(test)]
#[path = "region_tests.rs"]
mod tests;
