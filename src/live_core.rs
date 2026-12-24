// SPDX-License-Identifier: GPL-3.0-only
//! Optional Unix-only integration test. No system DNS, TUN, proxy port or real subscriber data.
use crate::*;
use std::{
    os::unix::fs::DirBuilderExt,
    process::{Child, Command, Stdio},
};

struct Lab {
    path: PathBuf,
    worker: Option<Child>,
}
impl Drop for Lab {
    fn drop(&mut self) {
        if let Some(ref mut worker) = self.worker {
            let _ = worker.kill();
            let _ = worker.wait();
        }
        let _ = fs::remove_dir_all(&self.path);
    }
}
fn setup() -> (Lab, Layout) {
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = PathBuf::from("/tmp").join(format!("hl-{}-{t}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
    let lab = Lab {
        path: path.clone(),
        worker: None,
    };
    let layout = Layout {
        base: path.clone(),
        run: path.join("run-test"),
        prod: false,
    };
    fs::create_dir(&layout.run).unwrap();
    let base = json!({
        "mode":"rule","allow-lan":false,"log-level":"silent",
        "external-controller-unix":"control.sock",
        "proxy-groups":[{"name":"HoshiLinks","type":"select","use":[]}],
        "proxy-providers":{}, "rules":["MATCH,HoshiLinks"],
        "tun":{"enable":false}, "dns":{"enable":false}
    });
    atomic(
        &path.join("router.json"),
        &serde_json::to_vec(&base).unwrap(),
    )
    .unwrap();
    (lab, layout)
}

#[test]
fn first_boot_and_invalid_batches() {
    let (_lab, ctl) = setup();
    let view = ctl.perform(&json!({"op":"status"})).unwrap();
    assert_eq!(view["configured"], false);
    assert_eq!(view["feeds"], json!([]));
    assert_eq!(view["region"]["enabled"], true);
    assert_eq!(view["region"]["automatic"], true);
    assert_eq!(view["region"]["cached"], false);
    assert_eq!(ctl.perform(&json!({"op":"preflight"})), Err(NO_NODES));
    assert!(
        ctl.perform(
            &json!({"op":"add","rev":0,"links":"hy2://fixture@demo.invalid#demo\nincomplete"})
        )
        .is_err()
    );
    assert!(!ctl.base.join("store.json").exists());
    assert!(ctl.perform(&json!({"op":"saveRule","rev":0,"kind":"DOMAIN","value":"demo.invalid","action":"DIRECT"})).is_ok());
    assert!(ctl.perform(&json!({"op":"saveRule","rev":0,"kind":"DOMAIN","value":"stale.invalid","action":"DIRECT"})).is_err());
    assert_eq!(ctl.store().unwrap().rules.len(), 1);
}

#[test]
#[ignore = "Set HOSHILINKS_TEST_CORE to a trusted, native Mihomo executable"]
fn isolated_mihomo() {
    let core = PathBuf::from(
        std::env::var_os("HOSHILINKS_TEST_CORE")
            .expect("Pass an absolute path to a verified Mihomo executable"),
    );
    assert!(core.is_absolute() && core.is_file());
    let (mut lab, ctl) = setup();
    let entries = (0..55)
        .map(|i| format!("trojan://fixture@node-{i}.invalid:443#entry-{i}"))
        .collect::<Vec<_>>()
        .join("\n");
    let perform = |mut v: Value| {
        v["rev"] = json!(ctl.store().unwrap().rev);
        ctl.perform(&v)
    };
    perform(json!({"op":"add","links":entries})).unwrap();
    perform(json!({"op":"preflight"})).unwrap();
    let state = perform(json!({"op":"status"})).unwrap();
    assert_eq!(state["nodes"].as_array().unwrap().len(), 55);
    assert!(!state.to_string().contains("fixture"));
    let first = &state["nodes"][0]["key"];
    let next = &state["nodes"][1]["key"];
    let config = ctl.store().unwrap().config(ctl.template().unwrap());
    let path = ctl.run.join("runtime.json");
    atomic(&path, &serde_json::to_vec(&config).unwrap()).unwrap();
    lab.worker = Some(
        Command::new(core)
            .arg("-d")
            .arg(&ctl.run)
            .arg("-f")
            .arg(&path)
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
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    atomic(&ctl.run.join("active"), b"ok").unwrap();
    assert_eq!(&ctl.group().unwrap()["now"], first);
    perform(json!({"op":"meter","id":next,"enabled":true})).unwrap();
    assert!(perform(json!({"op":"select","id":next})).is_err());
    assert!(perform(json!({"op":"delay","id":next})).is_err());
    perform(json!({"op":"select","id":next,"confirmed":true})).unwrap();
    assert!(perform(json!({"op":"delete","id":next})).is_err());
    perform(json!({"op":"edit","id":next,"name":"Renamed"})).unwrap();
    perform(
        json!({"op":"saveRule","kind":"DOMAIN-SUFFIX","value":"demo.invalid","action":"REJECT"}),
    )
    .unwrap();
    let rules = ctl.read("/rules").unwrap();
    assert_eq!(rules["rules"][0]["payload"], "demo.invalid");
    assert_eq!(rules["rules"][0]["proxy"], "REJECT");
    assert_eq!(&ctl.group().unwrap()["now"], next);
    assert_eq!(perform(json!({"op":"connections"})).unwrap()["count"], 0);
    let data = perform(json!({"op":"status"})).unwrap();
    assert_eq!(data["nodes"][1]["meter"], true);
    assert_eq!(data["nodes"][1]["name"], "Renamed");
    perform(json!({"op":"dropRule","id":data["rules"][0]["id"]})).unwrap();
    perform(json!({"op":"select","id":first})).unwrap();
    perform(json!({"op":"delete","id":next})).unwrap();
    assert!(ctl.store().unwrap().metered.is_empty());
    assert_eq!(ctl.group().unwrap()["all"].as_array().unwrap().len(), 54);
}

#[test]
#[ignore = "Use local CN MRS fixtures and a verified native Mihomo"]
fn offline_public_first_install() {
    let (_lab, ctl) = setup();
    let src = PathBuf::from(std::env::var_os("HOSHILINKS_TEST_RULES").unwrap());
    assert!(src.is_absolute());
    for (input, output) in [
        ("geosite.mrs", "seed-site.mrs"),
        ("geoip.mrs", "seed-ip.mrs"),
    ] {
        fs::copy(src.join(input), ctl.run.join(output)).unwrap();
    }
    // Fetching rules must not create a node or enable an empty installation.
    assert_eq!(ctl.update_region(false, true).unwrap()["changed"], true);
    assert!(!ctl.active());
    assert_eq!(ctl.perform(&json!({"op":"preflight"})), Err(NO_NODES));
    assert_eq!(
        ctl.perform(&json!({"op":"status"})).unwrap()["configured"],
        false
    );
    let add = |mut op: Value| {
        op["rev"] = json!(ctl.store().unwrap().rev);
        ctl.perform(&op).unwrap();
    };
    add(
        json!({"op":"saveRule","kind":"DOMAIN-SUFFIX","value":"demo.cn","action":"REJECT","enabled":true}),
    );
    add(json!({"op":"add","links":"trojan://fixture@demo.invalid:443#First"}));
    ctl.perform(&json!({"op":"preflight"})).unwrap();
    let profile = || ctl.store().unwrap().config(ctl.template().unwrap());
    let first = profile();
    assert_eq!(first["proxy-groups"][0]["use"], json!(["Personal"]));
    assert!(first["proxy-providers"].get("HoshiFeed").is_none());
    assert_eq!(first["rules"].as_array().unwrap().len(), 4);
    assert_eq!(first["rules"][0], "DOMAIN-SUFFIX,demo.cn,REJECT");
    assert_eq!(first["rules"][3], "MATCH,HoshiLinks");
    add(json!({"op":"regionSettings","enabled":false,"automatic":true}));
    assert_eq!(
        profile()["rules"],
        json!(["DOMAIN-SUFFIX,demo.cn,REJECT", "MATCH,HoshiLinks"])
    );
    assert!(profile().get("sniffer").is_none());
    add(json!({"op":"regionSettings","enabled":true,"automatic":false}));
    assert_eq!(profile(), first);
    assert!(!ctl.active());
}
