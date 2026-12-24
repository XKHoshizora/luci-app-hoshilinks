// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
const HY: &str = "hy2://sample@demo.invalid?sni=demo.invalid#%E7%BA%BF%E8%B7%AF";
#[test]
fn encoded_auth_and_names() {
    let p = import::link(HY).unwrap();
    assert_eq!(p["name"], "线路");
    assert_eq!(p["port"], 443);
    assert_eq!(p["type"], "hysteria2");
    let p = import::link(
        "trojan://i%40j%23p@relay.invalid:444?type=ws&path=%2Fdemo&host=site.invalid#demo",
    )
    .unwrap();
    assert_eq!(p["password"], "i@j#p");
    assert_eq!(p["ws-opts"]["path"], "/demo");
    let p=import::link("vless://demo@site.invalid:443?type=xhttp&mode=packet-up&host=relay.invalid&path=%2Fexample&security=tls#XHTTP").unwrap();
    assert_eq!(p["xhttp-opts"]["mode"], "packet-up");
    let p=import::link("vless://demo@site.invalid:443?security=reality&pbk=sample&sid=00&sni=site.invalid&flow=xtls-rprx-vision#Vision").unwrap();
    assert_eq!(p["reality-opts"]["support-x25519mlkem768"], true);
    assert_eq!(p["flow"], "xtls-rprx-vision");
    assert_eq!(p["client-fingerprint"], "chrome");
    let p = import::link("tuic://demo:sample@demo.invalid:443#demo").unwrap();
    assert_eq!(p["type"], "tuic");
}
#[test]
fn legacy_forms_and_yaml() {
    let auth = STANDARD.encode("aes-128-gcm:sample");
    let old = STANDARD.encode("aes-128-gcm:sample@demo.invalid:443");
    let ss = import::link(&format!("ss://{auth}@demo.invalid:443#test")).unwrap();
    assert_eq!(ss, import::link(&format!("ss://{old}#test")).unwrap());
    let vm=STANDARD.encode(r#"{"ps":"vm","add":"demo.invalid","port":"443","net":"ws","path":"/demo","id":"sample","tls":"tls"}"#);
    let p = import::link(&format!("vmess://{vm}")).unwrap();
    assert_eq!(p["network"], "ws");
    assert_eq!(p["port"], 443);
    assert_eq!(
        import::parse_feed(&STANDARD.encode(HY)).unwrap(),
        import::parse_feed(HY).unwrap()
    );
    let yaml = "proxies:\n- name: test\n  server: sample.invalid\n  port: 443\n  type: trojan\n  password: example\nrules:\n- MATCH,DIRECT";
    let p = import::parse_feed(yaml).unwrap();
    assert!(p.len() == 1 && p[0].get("rules").is_none());
    assert!(
        import::parse_feed(
            &(yaml.replace("type: trojan", "type: trojan\n  dialer-proxy: blocked"))
        )
        .is_err()
    );
}
#[test]
fn reject_invalid() {
    for s in [
        "",
        "ftp://demo.invalid",
        "vless://u@d.invalid?security=reality",
        "vless://u@d.invalid?type=bad",
        "hy2://@d.invalid",
        "ss://nope",
        "vmess://nope",
        "hy2://user@demo.invalid?insecure=1",
    ] {
        assert!(import::link(s).is_err())
    }
    for s in [
        "http://d.invalid",
        "file:///tmp/example",
        "https://localhost",
        "https://router.lan",
        "https://localhost/abc\nxyz",
    ] {
        assert!(import::fetch(s).is_err())
    }
    assert!(import::parse_feed("proxies: []").is_err());
}
#[test]
fn independent_and_refresh() {
    let mut s = Store::default();
    s.local_change(
        "add",
        &json!({"links":format!("{HY}\n{HY}\n{HY}\n{HY}")}),
        "",
    )
    .unwrap();
    assert_eq!(s.local.len(), 4);
    let key = s.local[0].id.clone();
    s.local_change("edit", &json!({"id":key,"name":"Manual"}), "")
        .unwrap();
    assert_eq!(s.local[0].proxy["name"], "Manual");
    assert!(s.local_change("delete", &json!({"id":key}), &key).is_err());
    let c=s.config(json!({"proxy-providers":{"HoshiFeed":{"type":"http","interval":43200}},"proxy-groups":[{"type":"select","use":["HoshiFeed"]}]}));
    assert_eq!(
        c["proxy-groups"][0]["use"],
        json!(["HoshiFeed", "Personal"])
    );
    assert_eq!(c["proxy-providers"]["HoshiFeed"]["interval"], 43200);
    assert_eq!(c["rules"], json!(["MATCH,HoshiLinks"]));
    assert!(
        !c["proxy-providers"]["Personal"]["health-check"]["enable"]
            .as_bool()
            .unwrap()
    );
}
#[test]
fn guard_rules() {
    let mut s = Store::default();
    for (k, v) in [
        ("DOMAIN", "demo.invalid,REJECT"),
        ("NETWORK", "all"),
        ("DST-PORT", "0"),
        ("IP-CIDR", "invalid"),
        ("DOMAIN-SUFFIX", "https://demo.invalid"),
    ] {
        assert!(
            s.rule_change(
                "saveRule",
                &json!({"kind":k,"value":v,"action":"HoshiLinks"})
            )
            .is_err()
        );
    }
    s.rule_change(
        "saveRule",
        &json!({"kind":"DOMAIN-SUFFIX","value":"demo.invalid","action":"DIRECT"}),
    )
    .unwrap();
    let c = s.config(json!({"proxy-providers":{},"proxy-groups":[{"use":[]}]}));
    assert_eq!(
        c["rules"],
        json!(["DOMAIN-SUFFIX,demo.invalid,DIRECT", "MATCH,HoshiLinks"])
    );
}

#[test]
fn panel_extensions() {
    let p=import::link("vless://demo@node.invalid?type=xhttp&security=tls&extra=%7B%22mode%22%3A%22packet-up%22%2C%22xPaddingBytes%22%3A%22100-200%22%7D#example").unwrap();
    assert_eq!(p["xhttp-opts"]["mode"], "packet-up");
    assert_eq!(p["xhttp-opts"]["x-padding-bytes"], "100-200");
}
