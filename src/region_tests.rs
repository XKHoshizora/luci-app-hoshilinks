// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use std::{os::unix::fs::DirBuilderExt, path::PathBuf, process::Child};

fn dummy() -> Version {
    Version {
        slot: true,
        hash: String::new(),
        at: 7200,
        domains: 50000,
        v4: 3000,
        v6: 900,
    }
}
fn template() -> Value {
    json!({
        "mode":"rule","log-level":"silent","allow-lan":false,
        "external-controller-unix":"control.sock","tun":{"enable":false},"dns":{"enable":false},
        "proxy-groups":[{"name":"HoshiLinks","type":"select","use":["HoshiFeed"]}],
        "proxy-providers":{"HoshiFeed":{"type":"inline","payload":[
            {"name":"First","type":"trojan","password":"fixture","server":"demo.invalid","port":443},
            {"name":"Second","type":"trojan","password":"fixture","server":"demo.invalid","port":443}
        ],"health-check":{"enable":false}}},"rules":["MATCH,HoshiLinks"]
    })
}
fn local_rules(s: &mut Store) {
    for (value, action, enabled) in [
        ("example.cn", "HoshiLinks", true),
        ("inactive.invalid", "DIRECT", false),
        ("blocked.cn", "REJECT", true),
    ] {
        s.rule_change(
            "saveRule",
            &json!({"kind":"DOMAIN-SUFFIX","value":value,"action":action,"enabled":enabled}),
        )
        .unwrap();
    }
}

#[test]
fn custom_before_region_before_catchall() {
    let mut s = Store::default();
    local_rules(&mut s);
    let orig = s.config(template());
    assert_eq!(
        orig["rules"],
        json!([
            "DOMAIN-SUFFIX,example.cn,HoshiLinks",
            "DOMAIN-SUFFIX,blocked.cn,REJECT",
            "MATCH,HoshiLinks"
        ])
    );
    s.region.current = Some(dummy());
    let active = s.config(template());
    assert_eq!(
        active["rules"],
        json!([
            "DOMAIN-SUFFIX,example.cn,HoshiLinks",
            "DOMAIN-SUFFIX,blocked.cn,REJECT",
            "RULE-SET,HL-CN-Domain,DIRECT",
            "RULE-SET,HL-CN-IP,DIRECT,no-resolve",
            "MATCH,HoshiLinks"
        ])
    );
    for item in [DOMAIN, IP] {
        let p = &active["rule-providers"][item];
        assert_eq!(p["type"], "file");
        assert!(p.get("url").is_none());
    }
    assert_eq!(active["proxy-groups"], orig["proxy-groups"]);
    assert_eq!(active["dns"], orig["dns"]);
    assert_eq!(active["sniffer"]["parse-pure-ip"], true);
    assert_eq!(active["sniffer"]["override-destination"], false);
    for kind in ["HTTP", "TLS", "QUIC"] {
        assert_eq!(
            active["sniffer"]["sniff"][kind]["override-destination"],
            false
        );
    }
    let mut custom = template();
    custom["sniffer"] = json!({"enable":false});
    assert_eq!(s.config(custom)["sniffer"], json!({"enable":false}));
    s.region.automatic = false;
    assert_eq!(s.config(template()), active);
    s.region.enabled = false;
    assert_eq!(s.config(template()), orig);
}

#[test]
fn default_for_existing_stores_and_retry_schedule() {
    let mut doc = json!(Store::default());
    doc.as_object_mut().unwrap().remove("region");
    let mut area = serde_json::from_value::<Store>(doc).unwrap().region;
    let h = Health::default();
    assert!(area.due(&h, 100));
    area.current = Some(dummy());
    assert!(!area.due(&h, 7200 + DAY - 1));
    assert!(area.due(&h, 7200 + DAY));
    let checked = Health {
        at: 7800,
        failed: false,
    };
    assert!(!area.due(&checked, 7200 + DAY));
    assert!(area.due(&checked, 7800 + DAY));
    let fail = Health {
        at: 6000,
        failed: true,
    };
    assert!(!area.due(&fail, 6000 + RETRY - 1));
    assert!(area.due(&fail, 6000 + RETRY));
    assert!(area.settings(&json!({"enabled":"yes"})).is_err());
    area.settings(&json!({"enabled":true,"automatic":false}))
        .unwrap();
    assert!(!area.due(&fail, 10 * DAY));
    assert_eq!(area.next(&h), 0);
    area.enabled = false;
    area.automatic = true;
    assert!(!area.due(&h, 10 * DAY));
}
#[test]
fn refuses_empty_wildcard_or_incomplete_input() {
    assert!(Files([vec![], vec![]]).check().is_err());
    assert!(check_domains("+.cn\n+.qq.com\n+.baidu.com\n".as_bytes()).is_err());
    assert!(check_domains("+.cn\n+.qq.com\n+.baidu.com\n+.com\n".as_bytes()).is_err());
    assert!(check_nets("::/0\n".as_bytes()).is_err());
    assert!(check_nets("bad-input\n".as_bytes()).is_err());
}

struct Lab {
    dir: PathBuf,
    child: Option<Child>,
}
impl Drop for Lab {
    fn drop(&mut self) {
        if let Some(ref mut c) = self.child {
            let _ = c.kill();
            let _ = c.wait();
        }
        let _ = fs::remove_dir_all(&self.dir);
    }
}
#[test]
#[ignore = "Use a verified host Mihomo and a pair of upstream CN MRS files"]
fn offline_pair_and_hot_reload() {
    let core = PathBuf::from(std::env::var_os("HOSHILINKS_TEST_CORE").unwrap());
    let src = PathBuf::from(std::env::var_os("HOSHILINKS_TEST_RULES").unwrap());
    assert!(core.is_absolute() && core.is_file() && src.is_absolute());
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let base = Path::new("/tmp").join(format!("hlr-{}-{nanos}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&base).unwrap();
    let mut lab = Lab {
        dir: base.clone(),
        child: None,
    };
    let ctl = Layout {
        run: base.join("run"),
        base,
        prod: false,
    };
    fs::create_dir(&ctl.run).unwrap();
    let cfg = template();
    let mut state = Store::default();
    local_rules(&mut state);
    let start = state.config(cfg.clone());
    for (root, file, data) in [
        (&ctl.base, "router.json", cfg),
        (&ctl.base, "store.json", json!(state)),
        (&ctl.run, "runtime.json", start),
    ] {
        atomic(&root.join(file), &serde_json::to_vec(&data).unwrap()).unwrap();
    }
    lab.child = Some(
        Command::new(core)
            .arg("-d")
            .arg(&ctl.run)
            .arg("-f")
            .arg(ctl.run.join("runtime.json"))
            .current_dir(&ctl.run)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    for _ in 0..150 {
        if ctl.group().is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    ctl.choose("Second").unwrap();
    atomic(&ctl.run.join("active"), b"ok").unwrap();
    let seed = |source: &str, dest: &str| {
        fs::copy(src.join(source), ctl.run.join(dest)).unwrap();
    };
    seed("geosite.mrs", "seed-site.mrs");
    seed("geoip.mrs", "seed-ip.mrs");
    assert_eq!(ctl.update_region(false, true).unwrap()["changed"], true);
    let snapshot = ctl.store().unwrap();
    assert_eq!(snapshot.rev, 1);
    assert_eq!(ctl.group().unwrap()["now"], "Second");
    assert_eq!(ctl.update_region(false, true).unwrap()["changed"], false);
    assert_eq!(ctl.store().unwrap().rev, 1);
    assert_eq!(ctl.update_region(true, false).unwrap()["skipped"], true);
    let effective = || {
        ctl.read("/rules").unwrap()["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| (r["type"].clone(), r["payload"].clone(), r["proxy"].clone()))
            .collect::<Vec<_>>()
    };
    let live = effective();
    assert_eq!(live.len(), 5);
    assert_eq!(live[0].2, "HoshiLinks");
    assert_eq!(live[1].2, "REJECT");
    assert_eq!(live[2].1, DOMAIN);
    assert_eq!(live[3].1, IP);
    assert_eq!(live[4].0, "Match");
    let current = snapshot.region.current.unwrap();
    assert!(current.v6 > 300 && current.v4 > 2000 && current.domains > 30000);
    // Neither half of an invalid pair may replace live data.
    seed("geoip.mrs", "seed-site.mrs");
    assert!(ctl.update_region(false, true).is_err());
    assert_eq!(ctl.store().unwrap().rev, 1);
    assert_eq!(effective(), live);
    assert!(ctl.region_health().failed);
    seed("geosite.mrs", "seed-site.mrs");
    assert_eq!(ctl.update_region(false, true).unwrap()["changed"], false);
    assert!(!ctl.region_health().failed);
    for (i, (enabled, automatic)) in [(true, false), (false, false), (true, true)]
        .into_iter()
        .enumerate()
    {
        let r = json!({"op":"regionSettings","enabled":enabled,"automatic":automatic,"rev":i+1});
        ctl.perform(&r).unwrap();
        assert!(ctl.perform(&r).is_err());
        assert_eq!(effective().len(), if enabled { 5 } else { 3 });
        assert_eq!(ctl.group().unwrap()["now"], "Second");
    }
    assert_eq!(effective(), live);
    // Simulate reboot without network and make sure the cache loads offline.
    let mut child = lab.child.take().unwrap();
    child.kill().unwrap();
    child.wait().unwrap();
    fs::remove_file(ctl.run.join("active")).unwrap();
    for f in current.filenames() {
        fs::remove_file(ctl.run.join(f)).unwrap()
    }
    let store = ctl.restore_region().unwrap();
    current.read(&ctl.run).unwrap();
    assert_eq!(store.rules.len(), 3);
    // A damaged active bank must never turn into a partial direct rule.
    let mut fallback = current.clone();
    fallback.slot = !current.slot;
    current
        .read(&ctl.base)
        .unwrap()
        .write(&ctl.base, &fallback)
        .unwrap();
    let mut store = store;
    store.region.previous = Some(fallback.clone());
    atomic(
        &ctl.base.join("store.json"),
        &serde_json::to_vec(&store).unwrap(),
    )
    .unwrap();
    fs::write(ctl.base.join(&current.filenames()[0]), b"broken").unwrap();
    assert_eq!(
        ctl.restore_region().unwrap().region.current.unwrap().slot,
        fallback.slot
    );
    fs::write(ctl.base.join(&fallback.filenames()[1]), b"broken").unwrap();
    let safe = ctl.restore_region().unwrap().config(template());
    assert_eq!(safe["rules"].as_array().unwrap().len(), 3);
    assert_eq!(safe["rules"][2], "MATCH,HoshiLinks");
    assert!(safe["rule-providers"].is_null());
}
