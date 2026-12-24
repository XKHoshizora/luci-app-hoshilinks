// SPDX-License-Identifier: GPL-3.0-only
use crate::{import, *};
use std::collections::{BTreeMap, HashSet};

#[derive(Default, Serialize, Deserialize, Clone)]
pub struct Store {
    pub rev: u64,
    seq: u64,
    pub local: Vec<Local>,
    pub feeds: Vec<Feed>,
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub region: crate::region::Region,
    pub labels: BTreeMap<String, String>,
    pub hidden: BTreeMap<String, String>,
    // Internal IDs stay stable when local nodes are renamed.
    #[serde(default)]
    pub metered: BTreeMap<String, String>,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Local {
    pub id: String,
    pub proxy: Value,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Feed {
    pub id: String,
    pub name: String,
    pub url: String,
    pub hours: u64,
    pub at: u64,
    pub proxies: Vec<Value>,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Rule {
    pub id: String,
    kind: String,
    value: String,
    action: String,
    enabled: bool,
}

fn required(s: &Value, k: &str) -> R<String> {
    let s = s[k].as_str().unwrap_or("").trim();
    check(!s.is_empty() && s.len() < 4097, "请补全必填项")?;
    Ok(s.into())
}
fn rule(id: String, obj: &Value) -> R<Rule> {
    let kind = required(obj, "kind")?;
    let mut value = required(obj, "value")?;
    let action = required(obj, "action")?;
    check(
        matches!(action.as_str(), "DIRECT" | "REJECT" | "HoshiLinks"),
        "请选择有效的动作",
    )?;
    check(
        value.len() < 255 && !value.contains([',', '\n', '\r']),
        "规则应只含一个匹配条件",
    )?;
    match kind.as_str() {
        "DOMAIN" | "DOMAIN-SUFFIX" | "DOMAIN-KEYWORD" => {
            value = value.to_ascii_lowercase();
            check(
                value.split('.').all(|part| {
                    !part.is_empty()
                        && part.len() <= 63
                        && part
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
                }),
                "请输入域名或关键词，不含协议、通配符和路径",
            )?;
        }
        "IP-CIDR" | "IP-CIDR6" => {
            let (host, prefix) = value.split_once('/').ok_or("地址段需填写前缀长度")?;
            let a = host
                .parse::<std::net::IpAddr>()
                .map_err(|_| "请输入有效地址段")?;
            check(
                (kind == "IP-CIDR") == a.is_ipv4()
                    && prefix
                        .parse::<u8>()
                        .is_ok_and(|p| p <= if a.is_ipv4() { 32 } else { 128 }),
                "地址段类型或前缀长度错误",
            )?;
        }
        "DST-PORT" => check(
            value.parse::<u16>().is_ok_and(|v| v != 0),
            "请输入 1 至 65535 的端口",
        )?,
        "NETWORK" => {
            value = value.to_ascii_uppercase();
            check(matches!(value.as_str(), "TCP" | "UDP"), "请输入 TCP 或 UDP")?
        }
        _ => return err("暂不支持这种规则"),
    }
    Ok(Rule {
        id,
        kind,
        value,
        action,
        enabled: obj["enabled"].as_bool().unwrap_or(true),
    })
}

impl Store {
    pub fn config(&self, mut data: Value) -> Value {
        // Both external sources and local nodes remain behind the original manual group.
        let mut add = |id: &str, nodes: Vec<Value>| {
            if nodes.is_empty() {
                return;
            }
            data["proxy-providers"][id] =
                json!({"type":"inline","payload":nodes,"health-check":{"enable":false}});
            data["proxy-groups"][0]["use"]
                .as_array_mut()
                .unwrap()
                .push(json!(id));
        };
        for feed in &self.feeds {
            add(
                &feed.id,
                feed.proxies
                    .iter()
                    .map(|p| {
                        let mut q = p.clone();
                        q["name"] =
                            json!(format!("{}|{}", feed.id, p["name"].as_str().unwrap_or("")));
                        q
                    })
                    .collect(),
            );
        }
        add(
            "Personal",
            self.local
                .iter()
                .map(|n| {
                    let mut p = n.proxy.clone();
                    p["name"] = json!(&n.id);
                    p
                })
                .collect(),
        );
        let mut rules: Vec<String> = self
            .rules
            .iter()
            .filter(|r| r.enabled)
            .map(|r| {
                format!(
                    "{},{},{}{}",
                    r.kind,
                    r.value,
                    r.action,
                    if r.kind.starts_with("IP-CIDR") {
                        ",no-resolve"
                    } else {
                        ""
                    }
                )
            })
            .collect();
        self.region.configure(&mut data, &mut rules);
        rules.push("MATCH,HoshiLinks".into());
        data["rules"] = json!(rules);
        data
    }
    fn id(&mut self, k: &str) -> String {
        self.seq += 1;
        format!("HL{k}{}", self.seq)
    }
    pub fn local_change(&mut self, op: &str, o: &Value, active: &str) -> R<()> {
        let id = o["id"].as_str().unwrap_or("");
        let name = o["name"].as_str().unwrap_or("").trim();
        let lines = o["links"].as_str().unwrap_or("").trim();
        let names: HashSet<String> = self
            .local
            .iter()
            .filter(|n| n.id != id || op == "add")
            .map(|n| n.proxy["name"].as_str().unwrap_or("").to_lowercase())
            .collect();
        match op {
            "add" => {
                let mut names = names;
                let values = lines
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .collect::<Vec<_>>();
                check(!values.is_empty(), "请粘贴节点链接")?;
                check(
                    name.is_empty() || values.len() == 1,
                    "批量导入时请让每条链接使用自己的名称",
                )?;
                for line in values {
                    let mut p = import::link(line)?;
                    if !name.is_empty() {
                        valid_name(name)?;
                        p["name"] = json!(name)
                    }
                    let base = p["name"].as_str().unwrap_or("").to_string();
                    let mut unique = base.clone();
                    let mut i = 1;
                    while !names.insert(unique.to_lowercase()) {
                        i += 1;
                        unique = format!("{base} ({i})")
                    }
                    valid_name(&unique)?;
                    p["name"] = json!(unique);
                    let new_id = self.id("N");
                    self.local.push(Local {
                        id: new_id,
                        proxy: p,
                    });
                }
            }
            "edit" => {
                let n = self
                    .local
                    .iter_mut()
                    .find(|n| n.id == id)
                    .ok_or("节点已被移除")?;
                valid_name(name)?;
                check(!names.contains(&name.to_lowercase()), "已存在同名独立节点")?;
                if !lines.is_empty() {
                    check(lines.lines().count() == 1, "请只粘贴一个替换链接")?;
                    n.proxy = import::link(lines)?
                }
                n.proxy["name"] = json!(name);
            }
            "delete" => {
                check(id != active, "请先切换到其他线路")?;
                let i = self
                    .local
                    .iter()
                    .position(|n| n.id == id)
                    .ok_or("节点不存在")?;
                self.local.remove(i);
                self.metered.remove(id);
            }
            _ => return err("未知操作"),
        }
        Ok(())
    }
    pub fn feed_change(&mut self, op: &str, o: &Value, active: &str) -> R<()> {
        let id = o["id"].as_str().unwrap_or("");
        check(id != "HoshiFeed", "原始订阅受保护")?;
        let found = self.feeds.iter().position(|f| f.id == id);
        if op == "feedDelete" {
            let i = found.ok_or("订阅不存在")?;
            check(
                !active.starts_with(&format!("{id}|")),
                "请先切换到其他订阅的线路",
            )?;
            self.feeds.remove(i);
            self.hidden.retain(|_, v| v != id);
            self.metered.retain(|_, v| v != id);
            self.labels.retain(|k, _| !k.starts_with(&format!("{id}|")));
            return Ok(());
        }
        let (name, hours, url) = if op == "refresh" {
            let f = &self.feeds[found.ok_or("订阅不存在")?];
            (f.name.clone(), f.hours, f.url.clone())
        } else {
            let name = required(o, "name")?;
            valid_name(&name)?;
            let hours = o["hours"].as_u64().unwrap_or(12);
            check([1, 3, 6, 12, 24, 48, 0].contains(&hours), "无效的更新周期")?;
            let mut url = o["url"].as_str().unwrap_or("").trim().to_owned();
            if !id.is_empty() {
                let old = &mut self.feeds[found.ok_or("订阅不存在")?];
                if url.is_empty() {
                    url = old.url.clone()
                }
            }
            check(!url.is_empty(), "请填写订阅直链")?;
            (name, hours, url)
        };
        check(
            !name.eq_ignore_ascii_case("HoshiLinks")
                && !self.feeds.iter().any(|f| {
                    f.id != id && (f.url == url || f.name.to_lowercase() == name.to_lowercase())
                }),
            "订阅名称或地址已存在",
        )?;
        if let Some(i) = found
            && self.feeds[i].url == url
            && op != "refresh"
        {
            self.feeds[i].name = name;
            self.feeds[i].hours = hours;
            return Ok(());
        }
        let proxies = import::fetch(&url)?;
        if let Some(i) = found {
            check(
                !active.starts_with(&format!("{id}|"))
                    || proxies
                        .iter()
                        .any(|p| format!("{id}|{}", p["name"].as_str().unwrap_or("")) == active),
                "更新会移除当前线路，请先切换到其他线路",
            )?;
            let old = &mut self.feeds[i];
            old.name = name;
            old.hours = hours;
            old.url = url;
            if old.proxies != proxies {
                old.proxies = proxies;
                old.at = clock()
            }
        } else {
            let id = self.id("F");
            self.feeds.push(Feed {
                id,
                name,
                hours,
                url,
                at: clock(),
                proxies,
            });
        }
        Ok(())
    }
    pub fn rule_change(&mut self, op: &str, o: &Value) -> R<()> {
        let id = o["id"].as_str().unwrap_or("");
        if op == "saveRule" && id.is_empty() {
            let key = self.id("R");
            self.rules.push(rule(key, o)?);
            return Ok(());
        }
        let i = self
            .rules
            .iter()
            .position(|r| r.id == id)
            .ok_or("规则不存在")?;
        match op {
            "saveRule" => self.rules[i] = rule(id.to_owned(), o)?,
            "dropRule" => {
                self.rules.remove(i);
            }
            "toggleRule" => self.rules[i].enabled = !self.rules[i].enabled,
            "moveRule" => {
                let j = match o["dir"].as_i64() {
                    Some(1) => i + 1,
                    Some(-1) if i > 0 => i - 1,
                    _ => return err("无法移动"),
                };
                check(j < self.rules.len(), "已到末尾")?;
                self.rules.swap(i, j);
            }
            _ => return err("未知规则操作"),
        }
        Ok(())
    }
}
