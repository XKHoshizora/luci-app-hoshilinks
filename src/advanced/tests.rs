// SPDX-License-Identifier: GPL-3.0-only
use super::*;
fn valid() -> Settings {
    Settings {
        mtu: 1400,
        stack: "gvisor".to_owned(),
        dns: vec![
            "https://dns.google/dns-query".into(),
            "tls://one.one.one.one".into(),
        ],
    }
}
#[test]
fn strict_dns_and_stack_inputs() {
    let mut a = valid();
    for mtu in [1280, 1392, 1500] {
        a.mtu = mtu;
        assert!(a.validate().is_ok());
    }
    for mtu in [0, 1279, 1501, 65535] {
        a.mtu = mtu;
        assert!(a.validate().is_err());
    }
    a = valid();
    for s in ["gvisor", "mips", "mixed", "system"] {
        a.stack = s.into();
        assert!(a.validate().is_ok())
    }
    a.stack = "GVisor".into();
    assert!(a.validate().is_err());
    let mut v = json!(valid());
    v["port"] = json!(42);
    assert!(Settings::parse(&v).is_err());
    let mut v = json!(valid());
    v["mtu"] = json!(1300.5);
    assert!(Settings::parse(&v).is_err());
    for entry in [
        "https://cloudflare-dns.com/dns-query",
        "tls://dns.google:853",
        "https://dns.google:443/dns-query",
    ] {
        assert!(valid_dns(entry))
    }
    for entry in [
        "",
        "system",
        "foo",
        "tls://localhost",
        "tls://foo.lan",
        "tls://foo.internal",
        "tls://localhost:853",
        "https://a@b.com/dns-query",
        "https://x.org/other",
        "https://x.org/dns-query#node",
        "tls://x.org:443",
        "https://x.org:8443/dns-query",
        "https://x.org/dns-query?key=bad",
        "https://x.org/../dns-query",
        "tls://foo\\bar.net",
        "tls://foo.bar\n",
        "tls://example.org#RULES",
        "tls://[::1]",
        "https://dns.google//dns-query",
    ] {
        assert!(!valid_dns(entry))
    }
    for ip in [
        std::net::Ipv4Addr::LOCALHOST,
        std::net::Ipv4Addr::UNSPECIFIED,
        std::net::Ipv4Addr::new(10, 1, 1, 1),
    ] {
        assert!(!valid_dns(&ip.to_string()))
    }
    assert!(valid_dns(&std::net::Ipv4Addr::new(1, 1, 1, 1).to_string()));
    assert!(valid_dns(
        &std::net::Ipv6Addr::new(0x2606, 0x4700, 0x4700, 0, 0, 0, 0, 0x1111).to_string()
    ));
    a = valid();
    a.dns.clear();
    assert!(a.validate().is_err());
    a.dns = vec!["tls://example.org".into(); 5];
    assert!(a.validate().is_err());
    a.dns = vec!["tls://example.org".into(), "tls://ExAmPlE.org".into()];
    assert!(a.validate().is_err());
}
#[test]
fn recommendation_and_isolated_merge() {
    assert_eq!(recommend(Some(1400), Some(1500)), 1400);
    assert_eq!(recommend(Some(1500), Some(1392)), 1392);
    assert_eq!(recommend(None, None), 1400);
    assert_eq!(recommend(None, Some(9000)), 1500);
    assert_eq!(recommend(Some(900), Some(1500)), 1280);
    let original=valid().merge(json!({"other":"preserved","tun":{"auto-route":false},"dns":{"nameserver-policy":{"local":"system"},"proxy-server-nameserver":["system"]},"proxy-providers":{"source":{"url":"hidden"}}}));
    let mut next = valid();
    next.mtu = 1320;
    next.stack = "mixed".into();
    next.dns.reverse();
    let updated = next.merge(original.clone());
    assert_eq!(Settings::from_profile(&updated).unwrap(), next);
    assert_eq!(valid().merge(updated), original);
    assert!(
        !json!(Settings::from_profile(&original).unwrap())
            .to_string()
            .contains("hidden")
    );
}
#[test]
fn trial_is_revision_bound_and_votes_are_single_use() {
    let d = std::env::temp_dir().join(format!("hl-advanced-{}", new_id().unwrap()));
    fs::create_dir(&d).unwrap();
    let layout = Layout {
        base: d.clone(),
        run: d.clone(),
        prod: false,
    };
    let s = Store::default();
    let mut trial = Trial {
        id: new_id().unwrap(),
        deadline: ticks() + 30,
        rev: s.rev,
        previous: Snapshot {
            at: clock(),
            settings: valid(),
        },
        candidate: valid(),
        node: "Fixture".into(),
        provider: "Personal".into(),
        phase: "testing".into(),
    };
    trial.candidate.mtu = 1320;
    assert!(trial.verify(&valid().merge(json!({})), &s).is_ok());
    assert!(trial.verify(&trial.candidate.merge(json!({})), &s).is_err());
    trial.rev += 1;
    assert!(trial.verify(&valid().merge(json!({})), &s).is_err());
    save(&d.join(TRIAL), &trial).unwrap();
    assert!(layout.lock().is_err());
    let reply = json!({"id":trial.id,"browser":true});
    assert!(layout.vote(&reply, true).is_err());
    trial.phase = "confirm".into();
    save(&d.join(TRIAL), &trial).unwrap();
    assert!(layout.vote(&json!({"id":trial.id}), true).is_err());
    assert!(layout.vote(&json!({"id":"wrong"}), false).is_err());
    assert!(layout.vote(&reply, true).is_ok());
    assert!(layout.vote(&reply, false).is_err());
    assert_eq!(layout.decision(&trial), Some(true));
    layout.finish_trial(&trial, "rolledBack", "test").unwrap();
    assert!(layout.lock().is_ok());
    assert!(layout.vote(&reply, true).is_err());
    assert_eq!(layout.progress().unwrap()["phase"], "rolledBack");
    trial.deadline = ticks();
    save(&d.join(TRIAL), &trial).unwrap();
    assert!(layout.vote(&reply, true).is_err());
    fs::remove_dir_all(&d).unwrap();
}
