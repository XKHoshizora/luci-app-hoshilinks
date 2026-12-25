// SPDX-License-Identifier: GPL-3.0-only
//! Private input is never copied to a response, command argument or error.
use crate::{R, Value, check, err, json, valid_name};
use base64::{Engine, engine::general_purpose::*};
use percent_encoding::percent_decode_str;
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    net::{IpAddr, ToSocketAddrs},
    process::{Command, Stdio},
};
use url::Url;

fn dec(s: &str) -> R<String> {
    Ok(percent_decode_str(s)
        .decode_utf8()
        .map_err(|_| "链接编码不正确")?
        .into_owned())
}
fn b64(s: &str) -> R<String> {
    let t = s.trim_end_matches('=');
    String::from_utf8(
        STANDARD_NO_PAD
            .decode(t)
            .or_else(|_| URL_SAFE_NO_PAD.decode(t))
            .map_err(|_| "无法解析 Base64 内容")?,
    )
    .map_err(|_| "内容需要使用 UTF-8")
}
fn addr(p: &Value) -> R<()> {
    let host = p["server"].as_str().unwrap_or("");
    check(
        !host.is_empty()
            && host.len() < 255
            && !host
                .chars()
                .any(|c| c.is_whitespace() || "@/?#\\".contains(c)),
        "请检查服务器地址",
    )?;
    let port = p["port"]
        .as_u64()
        .or_else(|| p["port"].as_str()?.parse().ok())
        .unwrap_or(0);
    check((1..=65535).contains(&port), "请检查端口")?;
    Ok(())
}
fn vmess(s: &str) -> R<Value> {
    let j: Value = serde_json::from_str(&b64(s.split('#').next().unwrap_or(""))?)
        .map_err(|_| "VMess 链接缺少配置")?;
    let read = |k: &str| j[k].as_str().unwrap_or("");
    let name = if read("ps").is_empty() {
        "VMess"
    } else {
        read("ps")
    };
    let mut p = json!({"type":"vmess","name":name,"server":j["add"],"port":j["port"],
    "uuid":j["id"],"alterId":read("aid").parse::<u32>().unwrap_or(j["aid"].as_u64().unwrap_or(0) as u32),
    "cipher":if read("scy").is_empty(){"auto"}else{read("scy")},"tls":read("tls")=="tls","udp":true});
    if !read("sni").is_empty() {
        p["servername"] = j["sni"].clone()
    }
    if !read("fp").is_empty() {
        p["client-fingerprint"] = j["fp"].clone()
    }
    transport(
        &mut p,
        read("net"),
        read("path"),
        read("host"),
        read("path"),
        "",
    )?;
    Ok(p)
}
fn transport(
    p: &mut Value,
    kind: &str,
    path: &str,
    host: &str,
    service: &str,
    mode: &str,
) -> R<()> {
    let path = if path.is_empty() { "/" } else { path };
    match kind {
        "tcp" | "raw" | "" | "none" => {}
        "ws" => {
            p["network"] = json!("ws");
            p["ws-opts"] = json!({"path":path});
            if !host.is_empty() {
                p["ws-opts"]["headers"] = json!({"Host":host})
            }
        }
        "grpc" => {
            p["network"] = json!("grpc");
            p["grpc-opts"] = json!({"grpc-service-name":service.trim_start_matches('/')})
        }
        "xhttp" | "splithttp" => {
            p["network"] = json!("xhttp");
            p["xhttp-opts"] = json!({"path":path});
            if !host.is_empty() {
                p["xhttp-opts"]["host"] = json!(host)
            }
            if !mode.is_empty() {
                p["xhttp-opts"]["mode"] = json!(mode)
            }
        }
        "http" | "h2" => {
            p["network"] = json!(kind);
            let k = if kind == "h2" { "h2-opts" } else { "http-opts" };
            p[k] = json!({"path":if kind=="h2"{json!(path)}else{json!([path])}});
            if !host.is_empty() {
                if kind == "h2" {
                    p[k]["host"] = json!([host])
                } else {
                    p[k]["headers"] = json!({"Host":[host]})
                }
            }
        }
        _ => return err("暂不支持这种传输方式"),
    }
    Ok(())
}
fn shadow(s: &str) -> R<Value> {
    let (pre, frag) = s.split_once('#').unwrap_or((s, ""));
    let (body, params) = pre.split_once('?').unwrap_or((pre, ""));
    check(
        !params.contains("plugin="),
        "该 SS 插件请通过可信的 Clash 订阅导入",
    )?;
    let raw = if body.contains('@') {
        body.to_owned()
    } else {
        b64(body.trim_end_matches('/'))?
    };
    let (auth, ep) = raw.rsplit_once('@').ok_or("SS 地址不完整")?;
    let auth = dec(auth)?;
    let auth = if auth.contains(':') {
        auth
    } else {
        b64(&auth)?
    };
    let (cipher, pass) = auth.split_once(':').ok_or("SS 认证格式不正确")?;
    let u = Url::parse(&format!("ss://{ep}")).map_err(|_| "SS 地址格式错误")?;
    Ok(
        json!({"type":"ss","name":if frag.is_empty(){"Shadowsocks".to_string()}else{dec(frag)?},
    "server":u.host_str().unwrap_or("").trim_matches(['[',']']),"port":u.port(),"cipher":cipher,"password":pass,"udp":true}),
    )
}

pub fn link(line: &str) -> R<Value> {
    let line = line.trim();
    check(
        line.len() <= 12288 && !line.chars().any(|c| c.is_control()),
        "单条链接过长或包含换行",
    )?;
    let (scheme, s) = line.split_once("://").ok_or("请粘贴完整的节点链接")?;
    let scheme = scheme.to_ascii_lowercase();
    let kind = match scheme.as_str() {
        "hy2" => "hysteria2",
        k => k,
    };
    let mut p = match kind {
        "ss" => shadow(s)?,
        "vmess" if !s.contains('@') => vmess(s)?,
        "vless" | "trojan" | "hysteria2" | "vmess" | "tuic" => {
            let u = Url::parse(line).map_err(|_| "链接格式错误")?;
            let q = u.query_pairs().collect::<BTreeMap<_, _>>();
            let get = |k: &str| q.get(k).map(|s| s.as_ref()).unwrap_or("");
            check(
                !["insecure", "allowInsecure", "skip-cert-verify"]
                    .iter()
                    .any(|k| matches!(get(k), "1" | "true" | "yes")),
                "为保证证书校验，不能导入要求跳过验证的链接",
            )?;
            let name = dec(u.fragment().filter(|s| !s.is_empty()).unwrap_or(kind))?;
            let mut p = json!({"type":kind,"name":name,"server":u.host_str().unwrap_or("").trim_matches(['[',']']),"port":u.port().unwrap_or(443),"udp":true});
            let auth = dec(u.username())?;
            check(!auth.is_empty(), "节点缺少认证信息")?;
            let extra = u.password().map(dec).transpose()?;
            if matches!(kind, "vless" | "vmess" | "tuic") {
                p["uuid"] = json!(auth)
            }
            if matches!(kind, "hysteria2" | "trojan") {
                p["password"] = json!(if let Some(pw) = extra.as_ref() {
                    format!("{auth}:{pw}")
                } else {
                    auth
                })
            }
            if kind == "tuic" {
                p["password"] = json!(extra.ok_or("缺少 TUIC 密码")?)
            }
            let sni = if get("sni").is_empty() {
                get("peer")
            } else {
                get("sni")
            };
            if !sni.is_empty() {
                p[if matches!(kind, "vmess" | "vless") {
                    "servername"
                } else {
                    "sni"
                }] = json!(sni)
            }
            if !get("alpn").is_empty() {
                p["alpn"] = json!(get("alpn").split(',').collect::<Vec<_>>())
            }
            if matches!(kind, "vless" | "vmess" | "trojan") {
                let sec = get("security");
                check(
                    matches!(sec, "" | "none" | "tls" | "reality"),
                    "无法识别链接的安全设置",
                )?;
                if kind != "trojan" {
                    p["tls"] = json!(matches!(sec, "tls" | "reality"))
                }
                if kind == "vmess" {
                    p["cipher"] = json!("auto");
                    p["alterId"] = json!(0)
                }
                if !get("fp").is_empty() {
                    p["client-fingerprint"] = json!(get("fp"))
                }
                if !get("flow").is_empty() {
                    p["flow"] = json!(get("flow"))
                }
                if sec == "reality" {
                    check(
                        !get("pbk").is_empty() && !sni.is_empty(),
                        "REALITY 缺少公钥或服务器名称",
                    )?;
                    p["reality-opts"] = json!({"public-key":get("pbk"),"short-id":get("sid"),"support-x25519mlkem768":!matches!(get("support-x25519mlkem768"),"false"|"0")});
                    if get("fp").is_empty() {
                        p["client-fingerprint"] = json!("chrome")
                    }
                }
                if kind == "vless" && !matches!(get("encryption"), "" | "none") {
                    p["encryption"] = json!(get("encryption"))
                }
                transport(
                    &mut p,
                    get("type"),
                    get("path"),
                    get("host"),
                    get("serviceName"),
                    get("mode"),
                )?;
                if p["network"] == "xhttp" {
                    let x = &mut p["xhttp-opts"];
                    for key in ["x_padding_bytes", "xPaddingBytes"] {
                        if !get(key).is_empty() {
                            x["x-padding-bytes"] = json!(get(key))
                        }
                    }
                    if !get("extra").is_empty() {
                        let opts: Value = serde_json::from_str(get("extra"))
                            .map_err(|_| "XHTTP 扩展参数格式错误")?;
                        let obj = opts.as_object().ok_or("XHTTP 扩展参数必须为对象")?;
                        for (field, v) in obj {
                            let name = match field.as_str() {
                                "mode" | "host" | "path" => field.as_str(),
                                "xPaddingBytes" | "x-padding-bytes" => "x-padding-bytes",
                                "noGRPCHeader" => "no-grpc-header",
                                "noSSEHeader" => "no-sse-header",
                                _ => {
                                    return err(
                                        "部分 XHTTP 扩展参数无法安全导入，请改用原始 Clash 订阅",
                                    );
                                }
                            };
                            if !v.is_null() {
                                x[name] = v.clone()
                            }
                        }
                    }
                } else if !get("extra").is_empty() {
                    return err("含扩展传输参数的链接请使用 Clash 订阅，避免丢失设置");
                }
            } else {
                for (from, to) in [
                    ("obfs", "obfs"),
                    ("obfs-password", "obfs-password"),
                    ("mport", "ports"),
                    ("pinSHA256", "fingerprint"),
                    ("congestion_control", "congestion-controller"),
                ] {
                    if !get(from).is_empty() {
                        p[to] = json!(get(from))
                    }
                }
            }
            p
        }
        _ => return err("支持 VLESS、Hysteria2、Trojan、SS、VMess 和 TUIC 链接"),
    };
    normalize(&mut p)?;
    Ok(p)
}

fn safe_fields(v: &Value, depth: usize) -> bool {
    if depth > 10 {
        return false;
    }
    match v {
        Value::Array(a) => a.len() <= 128 && a.iter().all(|s| safe_fields(s, depth + 1)),
        Value::Object(m) => m.iter().all(|(k, v)| {
            !matches!(
                k.to_lowercase().as_str(),
                "dialer-proxy"
                    | "interface-name"
                    | "routing-mark"
                    | "ip-version-override"
                    | "private-key-path"
                    | "certificate"
                    | "private-key"
                    | "ca"
                    | "ca-str"
                    | "plugin-path"
                    | "client-cert"
                    | "client-key"
                    | "ech-opts"
                    | "provider-name"
                    | "smux-opts"
                    | "dns-server"
                    | "packet-addr-override"
            ) && safe_fields(v, depth + 1)
        }),
        Value::String(s) => s.len() <= 16384 && !s.contains(['\0', '\r', '\n']),
        _ => true,
    }
}
fn normalize(p: &mut Value) -> R<()> {
    check(safe_fields(p, 0), "订阅中含有不支持的本机文件或路由设置")?;
    valid_name(p["name"].as_str().unwrap_or(""))?;
    addr(p)?;
    check(
        p["skip-cert-verify"].is_null() || p["skip-cert-verify"] == false,
        "该节点要求跳过证书校验",
    )?;
    if let Some(port) = p["port"].as_str().and_then(|x| x.parse::<u16>().ok()) {
        p["port"] = json!(port)
    }
    let k = p["type"].as_str().unwrap_or("");
    let need = match k {
        "vless" | "vmess" => "uuid",
        "hysteria2" | "ss" | "trojan" | "tuic" | "anytls" | "ssr" => "password",
        "hysteria" | "http" | "socks5" | "snell" | "mieru" => return Ok(()),
        _ => return err("订阅中包含暂不支持的协议"),
    };
    check(
        p[need].as_str().is_some_and(|x| !x.is_empty()),
        "节点认证信息不完整",
    )
}
#[derive(Deserialize)]
struct Source {
    proxies: Vec<Value>,
}

pub fn parse_feed(s: &str) -> R<Vec<Value>> {
    let text = s.trim_start_matches('\u{feff}').trim();
    let mut a = if text.starts_with('{') || text.lines().any(|l| l.starts_with("proxies:")) {
        let src: Source = serde_saphyr::from_str(text)
            .map_err(|_| "无法解析订阅，请使用 Clash YAML 或节点链接列表")?;
        src.proxies
    } else {
        let raw = if text.contains("://") {
            text.to_owned()
        } else {
            b64(&text.split_whitespace().collect::<String>())?
        };
        raw.lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(link)
            .collect::<R<Vec<_>>>()?
    };
    check(!a.is_empty(), "未发现可用节点，已保留上一次的配置")?;
    let mut names = std::collections::HashSet::new();
    for p in &mut a {
        normalize(p)?;
        check(
            names.insert(p["name"].as_str().unwrap_or("").to_owned()),
            "订阅内有重名节点，请在源端修正",
        )?;
    }
    Ok(a)
}

pub(crate) fn public(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(a) => {
            let [i, j, _, _] = a.octets();
            !a.is_unspecified()
                && !a.is_loopback()
                && !a.is_private()
                && !a.is_link_local()
                && !a.is_documentation()
                && i > 0
                && i < 224
                && !(i == 100 && (64..128).contains(&j))
                && !(i == 198 && matches!(j, 18 | 19))
                && !(i == 192 && j == 0)
        }
        IpAddr::V6(a) => {
            let s = a.segments();
            (s[0] & 0xe000) == 0x2000
                && s[0] != 0x2002
                && !(s[0] == 0x2001 && (s[1] <= 0x1ff || s[1] == 0xdb8))
        }
    }
}
pub fn fetch(url: &str) -> R<Vec<Value>> {
    check(
        url.len() < 4096
            && !url.contains(['"', '\\'])
            && !url.chars().any(|c| c.is_control() || c.is_whitespace()),
        "订阅地址格式不正确",
    )?;
    let u = Url::parse(url).map_err(|_| "请输入完整的 HTTPS 订阅地址")?;
    check(
        u.scheme() == "https"
            && u.username().is_empty()
            && u.password().is_none()
            && u.fragment().is_none(),
        "请使用 HTTPS 订阅直链",
    )?;
    let host = u.domain().ok_or("请输入公开的订阅域名")?;
    check(
        host.contains('.') && !host.ends_with(".lan") && !host.ends_with(".local"),
        "仅支持公开订阅域名",
    )?;
    let port = u.port_or_known_default().unwrap_or(443);
    let mut ips = (host, port)
        .to_socket_addrs()
        .map_err(|_| "无法解析订阅域名")?
        .map(|s| s.ip())
        .collect::<Vec<_>>();
    check(
        !ips.is_empty() && ips.iter().all(|a| public(*a)),
        "订阅域名须解析到公网",
    )?;
    ips.sort_by_key(|ip| ip.is_ipv6());
    let ips = ips
        .iter()
        .take(6)
        .map(|i| {
            if i.is_ipv4() {
                i.to_string()
            } else {
                format!("[{i}]")
            }
        })
        .collect::<Vec<_>>()
        .join(",");
    let cfg = format!(
        "resolve = \"{host}:{port}:{ips}\"\nurl = \"{}\"\n",
        u.as_str()
    );
    const MAX: usize = 524288;
    let mut child = Command::new("/usr/bin/curl")
        .env_clear()
        .args([
            "-q",
            "-fsS",
            "--globoff",
            "--proto",
            "=https",
            "--max-time",
            "12",
            "--connect-timeout",
            "6",
            "--max-filesize",
            "524288",
            "--user-agent",
            "Mihomo/1.19.36",
            "--write-out",
            "\n%{http_code}",
            "--config",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "下载工具不可用")?;
    let mut bytes = Vec::new();
    let sent = child
        .stdin
        .take()
        .unwrap()
        .write_all(cfg.as_bytes())
        .is_ok();
    let read = child
        .stdout
        .take()
        .unwrap()
        .take((MAX + 5) as u64)
        .read_to_end(&mut bytes);
    let ok = child.wait().is_ok_and(|s| s.success());
    check(bytes.len() <= MAX + 4, "订阅超过 512 KiB")?;
    check(
        sent && ok && read.is_ok() && bytes.ends_with(b"\n200"),
        "订阅获取失败，请检查直链、证书、访问权限和大小",
    )?;
    let s = std::str::from_utf8(&bytes[..bytes.len() - 4]).map_err(|_| "订阅内容不是 UTF-8")?;
    parse_feed(s)
}
