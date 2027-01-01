mod policy;
#[cfg(any(test, feature = "qrtr_lab"))]
mod radio;
mod status;
use serde_json::{json, Value};
use std::{
    fs,
    io::{self, Read},
    path::Path,
};
// Read only kernel exports. Never infer registration from a network device.
fn number(p: &Path, key: &str) -> Option<u64> {
    fs::read_to_string(p.join(key)).ok()?.trim().parse().ok()
}
// Limit public runtime fields. Never treat an old, simulated or incomplete observation as live.
fn runtime(p: &Path) -> Option<Value> {
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    let f = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(p)
        .ok()?;
    let meta = f.metadata().ok()?;
    if !meta.is_file()
        || meta.uid() != 0
        || meta.mode() & 0o022 != 0
        || meta.len() > 16384
        || meta.modified().ok()?.elapsed().ok()?.as_secs() > 5
    {
        return None;
    }
    let v: Value = serde_json::from_reader(f.take(16385)).ok()?;
    if v["version"] != env!("CARGO_PKG_VERSION") || v["mode"] != "observe" || !matches!(v["source"].as_str(),Some("none"|"snapshot")) {
        return None;
    }
    Some(json!({"version":v["version"],"observer":true}))
}
#[test]
fn deny_invalid_runtime() {
    use std::os::unix::fs::MetadataExt;
    let d = std::env::temp_dir().join(format!("fm-runtime-{}", std::process::id()));
    fs::create_dir(&d).unwrap();
    let p = d.join("ok");
    for x in ["null", "{}", r#"{"version":"0.10.0-dev","observer":false}"#] {
        fs::write(&p, x).unwrap();
        assert!(runtime(&p).is_none());
    }
    fs::write(
        &p,
        r#"{"version":"0.10.0-dev","mode":"observe","source":"none","private":"not_for_rpc"}"#,
    )
    .unwrap();
    if fs::metadata(&p).unwrap().uid() == 0 {
        assert!(runtime(&p).unwrap().get("private").is_none());
    }
    std::os::unix::fs::symlink(&p, d.join("alias")).unwrap();
    assert!(runtime(&d.join("alias")).is_none());
    fs::remove_dir_all(d).unwrap();
}
fn snapshot(sys: &Path) -> Value {
    let net = sys.join("class/net");
    let parent = net.join("rmnet_ipa0");
    let idx = number(&parent, "ifindex").filter(|v| *v > 0);
    let mut links = vec![];
    // Include sparse OEM muxes. Never count a link based on its name alone.
    for i in (0..8).chain([15, 16]) {
        let name = format!("rmnet_data{i}");
        let p = net.join(&name);
        let Some(id) = number(&p, "ifindex").filter(|n| *n > 0 && Some(*n) != idx) else {
            continue;
        };
        let before = number(&p, "iflink");
        let rx = number(&p, "statistics/rx_bytes");
        let tx = number(&p, "statistics/tx_bytes");
        let mtu = number(&p, "mtu");
        let linked = idx.is_some() && before == idx && number(&p, "iflink") == idx;
        if number(&p, "ifindex") != Some(id) {
            continue;
        }
        links.push(json!({"name":name,"linked":linked,"mtu":mtu,"rx":rx.map(|n|n.to_string()),"tx":tx.map(|n|n.to_string())}));
    }
    // Do not merge statistics across an IPA parent replacement.
    let stable = idx.is_some() && number(&parent, "ifindex") == idx;
    if !stable {
        for l in &mut links {
            l["linked"] = json!(false);
        }
    }
    let mut zones = vec![];
    for i in 0..64 {
        let p = sys.join(format!("class/thermal/thermal_zone{i}"));
        if let Ok(t) = fs::read_to_string(p.join("temp")) {
            if let Ok(v) = t.trim().parse::<i32>() {
                if (-50000..=160000).contains(&v) {
                    let mut z = json!({"zone":i,"mc":v});
                    if let Ok(raw) = fs::read_to_string(p.join("type")) {
                        let label = raw.trim();
                        if (1..=32).contains(&label.len())
                            && label
                                .bytes()
                                .all(|c| c.is_ascii_alphanumeric() || b"_- .".contains(&c))
                        {
                            z["sensor"] = json!(label);
                        }
                    }
                    zones.push(z);
                }
            }
        }
    }
    let stats = status::summary(&links);
    json!({"runtime":if sys==Path::new("/sys"){runtime(Path::new("/tmp/fm190-runtime.json"))}else{None},"stats":stats,"version":env!("CARGO_PKG_VERSION"),"profile":policy::summary(),"readonly":true,"registration":"unknown","sim":"unknown","ipa":stable,"links":links,"thermal":zones})
}
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        #[cfg(feature = "qrtr_lab")]
        ["simulate"]
            if fs::read_to_string("/proc/cmdline")
                .unwrap_or_default()
                .split_whitespace()
                .any(|v| v == "fm_qmi_lab=1") =>
        {
            println!("POLICY_OK {}", policy::exercise())
        }
        ["list"] => println!("{}", json!({"status":{}})),
        ["call", "status"] => {
            let mut b = Vec::new();
            io::stdin().take(4097).read_to_end(&mut b).unwrap();
            if b.len() > 4096
                || !matches!(serde_json::from_slice::<Value>(&b), Ok(Value::Object(_)))
            {
                std::process::exit(2)
            }
            let data = snapshot(Path::new("/sys"));
            #[cfg(feature = "qrtr_lab")]
            let data = radio::collect(data);
            println!("{}", data)
        }
        _ => std::process::exit(3),
    }
}
#[test]
fn counters() {
    let r = std::env::temp_dir().join(format!("fm15-{}", std::process::id()));
    fs::create_dir(&r).unwrap();
    assert_eq!(snapshot(&r)["ipa"], false);
    for (k, s) in [
        ("net/rmnet_ipa0/ifindex", "5"),
        ("net/rmnet_data0/ifindex", "6"),
        ("net/rmnet_data0/iflink", "5"),
        (
            "net/rmnet_data0/statistics/rx_bytes",
            "18446744073709551615",
        ),
        ("net/rmnet_data0/mtu", "bad"),
        ("thermal/thermal_zone0/temp", "-3000"),
        ("thermal/thermal_zone1/temp", "999999"),
    ] {
        let p = r.join("class").join(k);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, s).unwrap();
    }
    let v = snapshot(&r);
    let l = &v["links"][0];
    assert_eq!(l["rx"], u64::MAX.to_string());
    assert!(l["mtu"].is_null());
    assert_eq!(l["linked"], true);
    assert_eq!(v["thermal"], json!([{"zone":0,"mc":-3000}]));
    fs::remove_dir_all(r).unwrap();
}
#[test]
fn sparse_muxes() {
    let root = std::env::temp_dir().join(format!("sparse-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let put = |key: &str, v: &str| {
        let p = root.join("class").join(key);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, v).unwrap();
    };
    put("net/rmnet_ipa0/ifindex", "14");
    for i in [0, 1, 2, 3, 4, 5, 8, 14, 15, 16, 17] {
        for (k, v) in [
            ("ifindex", (i + 20).to_string()),
            ("iflink", "14".into()),
            ("statistics/rx_bytes", u64::MAX.to_string()),
            ("statistics/tx_bytes", "1".into()),
        ] {
            put(&format!("net/rmnet_data{i}/{k}"), &v);
        }
    }
    for i in 0..39 {
        put(
            &format!("thermal/thermal_zone{i}/type"),
            if i == 38 { "<bad>" } else { "cpuss-0" },
        );
        put(&format!("thermal/thermal_zone{i}/temp"), "41250");
    }
    let a = snapshot(&root);
    assert_eq!(a["links"].as_array().unwrap().len(), 8);
    assert_eq!(a["stats"]["rx_total"], (8 * u64::MAX as u128).to_string());
    assert_eq!(a["thermal"][0]["sensor"], "cpuss-0");
    assert!(a["thermal"][38]["sensor"].is_null());
    put("net/rmnet_data15/iflink", "99");
    assert_eq!(snapshot(&root)["stats"]["tx_total"], "7");
    put("net/rmnet_data16/statistics/tx_bytes", "bad");
    assert!(snapshot(&root)["stats"]["tx_total"].is_null());
    put("net/rmnet_ipa0/ifindex", "0");
    assert!(snapshot(&root)["stats"]["rx_total"].is_null());
    fs::remove_dir_all(root).unwrap();
}