// SPDX-License-Identifier: GPL-3.0-only
//! Fixed operations only; the browser never gets control-socket access.
use crate::{Layout, R, Value, check, err, json};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Deserialize;
use std::{
    io::{Read, Write},
    os::unix::net::UnixStream,
    process::{Command, Stdio},
    time::Duration,
};

impl Layout {
    fn request(&self, method: &str, path: &str, body: Value) -> R<Vec<u8>> {
        let s = self.run.join("control.sock");
        let mut socket = UnixStream::connect(s).map_err(|_| "Mihomo 尚未就绪")?;
        let timeout = if path.starts_with("/providers/proxies/") && method == "PUT" {
            18
        } else if path.starts_with("/configs") {
            12
        } else {
            7
        };
        let _ = socket.set_read_timeout(Some(Duration::from_secs(timeout)));
        let _ = socket.set_write_timeout(Some(Duration::from_secs(4)));
        let data = if body.is_null() {
            String::new()
        } else {
            body.to_string()
        };
        write!(socket,"{method} {path} HTTP/1.0\r\nHost: localhost\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{data}",data.len()).map_err(|_|"无法发送本地请求")?;
        let mut buf = vec![];
        socket
            .take(12 * 1024 * 1024)
            .read_to_end(&mut buf)
            .map_err(|_| "内核响应超时")?;
        check(
            buf.starts_with(b"HTTP/1.0 2") || buf.starts_with(b"HTTP/1.1 2"),
            "内核未接受操作，请核对配置",
        )?;
        let n = buf
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .ok_or("无效的本地响应")?;
        buf.drain(..n + 4);
        Ok(buf)
    }
    pub fn read(&self, path: &str) -> R<Value> {
        serde_json::from_slice(&self.request("GET", path, Value::Null)?)
            .map_err(|_| "内核响应不完整")
    }
    pub fn group(&self) -> R<Value> {
        let g = self.read("/proxies/HoshiLinks")?;
        check(
            g["type"] == "Selector" && g["all"].as_array().is_some_and(|a| !a.is_empty()),
            "手选组不可用",
        )?;
        Ok(g)
    }
    pub fn choose(&self, key: &str) -> R<()> {
        self.request("PUT", "/proxies/HoshiLinks", json!({"name":key}))?;
        check(self.group()?["now"] == key, "线路未切换")
    }
    pub fn refresh(&self) -> R<()> {
        self.request("PUT", "/providers/proxies/HoshiFeed", Value::Null)
            .map_err(|_| "更新失败，请检查订阅服务和证书")?;
        Ok(())
    }
    pub fn delay(&self, src: &str, key: &str) -> R<Value> {
        let p = format!(
            "/providers/proxies/{src}/{}/healthcheck?timeout=4500&url=https%3A%2F%2Fwww.gstatic.com%2Fgenerate_204&expected=204",
            utf8_percent_encode(key, NON_ALPHANUMERIC)
        );
        let ms = self.read(&p).ok().and_then(|v| v["delay"].as_u64());
        Ok(json!({"delay":ms}))
    }
    pub(crate) fn checker(&self) -> Command {
        #[cfg(any(test, debug_assertions))]
        if !self.prod
            && let Some(path) = std::env::var_os("HOSHILINKS_TEST_CORE")
        {
            return Command::new(path);
        }
        let mut command = Command::new("/usr/bin/timeout");
        command.args(["10", "/usr/bin/mihomo"]);
        command
    }
    pub fn test(&self, conf: &Value) -> R<()> {
        let temp = self.run.join("candidate.json");
        crate::atomic(&temp, &serde_json::to_vec(conf).unwrap())?;
        let result = self
            .checker()
            .arg("-d")
            .arg(&self.run)
            .arg("-f")
            .arg(&temp)
            .arg("-t")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = std::fs::remove_file(temp);
        check(
            result.is_ok_and(|s| s.success()),
            "配置未通过 Mihomo 校验，已保留原配置",
        )
    }
    pub fn apply(&self, conf: &Value, want: &str) -> R<()> {
        self.request(
            "PUT",
            "/configs?force=false",
            json!({"payload":conf.to_string()}),
        )?;
        for _ in 0..16 {
            if let Ok(g) = self.group() {
                let all = g["all"].as_array().unwrap();
                if want.is_empty() {
                    return self.verify_region(conf);
                }
                if all.iter().any(|s| s == want) {
                    // Reassert existing routes only if a TUN reload discarded the interface routes.
                    if self.prod {
                        let intact = ["-4", "-6"].iter().all(|af| {
                            Command::new("/sbin/ip")
                                .args([*af, "route", "show", "table", "19842"])
                                .stderr(Stdio::null())
                                .output()
                                .is_ok_and(|out| {
                                    out.status.success()
                                        && String::from_utf8_lossy(&out.stdout)
                                            .lines()
                                            .any(|l| l.contains("dev hl-tun"))
                                })
                        });
                        if !intact {
                            check(
                                Command::new(self.base.join("policy"))
                                    .arg("up")
                                    .stdin(Stdio::null())
                                    .stdout(Stdio::null())
                                    .stderr(Stdio::null())
                                    .status()
                                    .is_ok_and(|s| s.success()),
                                "路由未恢复，请检查服务",
                            )?;
                        }
                    }
                    if g["now"] != want {
                        self.choose(want)?
                    }
                    return self.verify_region(conf);
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        err("无法保留所选线路，请先切回主力再操作")
    }
    pub fn traffic(&self, detail: bool) -> R<Value> {
        #[derive(Deserialize, Default)]
        #[serde(default)]
        struct Meta {
            host: String,
            network: String,
            #[serde(rename = "destinationPort")]
            port: Value,
        }
        #[derive(Deserialize, Default)]
        #[serde(default)]
        struct Conn {
            metadata: Meta,
            chains: Vec<String>,
            rule: String,
            start: String,
            upload: u64,
            download: u64,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Snapshot {
            download_total: u64,
            upload_total: u64,
            connections: Option<Vec<Conn>>,
        }
        let raw = self.request("GET", "/connections", Value::Null)?;
        let snap: Snapshot = serde_json::from_slice(&raw).map_err(|_| "连接统计暂不可用")?;
        let items = snap.connections.unwrap_or_default();
        let mut list = Vec::new();
        if detail {
            for c in &items {
                let h = &c.metadata.host;
                let safe = if !h.is_empty()
                    && h.len() < 254
                    && !h.contains(['@', '/', '?', ':'])
                    && h.parse::<std::net::IpAddr>().is_err()
                {
                    h.as_str()
                } else {
                    "未提供域名"
                };
                list.push(json!({"host":safe,"network":c.metadata.network,"port":c.metadata.port,"up":c.upload,"down":c.download,
                "node":c.chains.first(),"rule":c.rule,"start":c.start}));
            }
        }
        Ok(
            json!({"down":snap.download_total,"up":snap.upload_total,"count":items.len(),"connections":list}),
        )
    }
}
