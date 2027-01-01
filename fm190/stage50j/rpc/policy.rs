// Pure policy: no socket, route, modem, or timer side effects.
use serde_json::{json, Value};
#[derive(Debug, Clone, PartialEq)]
struct Profile {
    mode: String,
    band: String,
    deployment: String,
    apn: String,
    mask: u8,
    auto: bool,
    reconnect: bool,
}
fn valid(s: &str) -> bool {
    s.is_empty()
        || (s.len() <= 150
            && s.split('.').all(|x| {
                (1..=63).contains(&x.len())
                    && !x.starts_with('-')
                    && !x.ends_with('-')
                    && x.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            }))
}
fn parse(src: &str) -> Option<Profile> {
    let mut values = std::collections::BTreeMap::new();
    for line in src.lines() {
        let (k, v) = line.split_once('=')?;
        let v = v
            .strip_prefix("'")
            .and_then(|x| x.strip_suffix("'"))
            .unwrap_or(v);
        if values.insert(k, v).is_some() {
            return None;
        }
    }
    if values.remove("fm190.wan")? != "profile" {
        return None;
    }
    let apn = values.remove("fm190.wan.apn").unwrap_or("");
    if !valid(apn) {
        return None;
    }
    let mask = match values.remove("fm190.wan.family")? {
        "ipv4" => 1,
        "ipv6" => 2,
        "dual" => 3,
        _ => return None,
    };
    // Preferences are stored only; do not submit them to the modem.
    let mode = values.remove("fm190.wan.mode").unwrap_or("auto");
    let band = values.remove("fm190.wan.band").unwrap_or("auto");
    if !matches!(mode, "auto" | "lte" | "nr" | "lte_nr")
        || !matches!(band, "auto" | "n1" | "n28" | "n41" | "n77" | "n78" | "n79")
        || (mode == "lte" && band != "auto")
    {
        return None;
    }
    // Offline preference only. NSA needs a possible LTE anchor; never force an RF mode.
    let deployment = values.remove("fm190.wan.deployment").unwrap_or("auto");
    if !matches!(deployment, "auto" | "sa" | "nsa")
        || (mode == "lte" && deployment != "auto")
        || (mode == "nr" && deployment == "nsa")
    {
        return None;
    }
    let flag = |s: &str| match s {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    };
    let auto = flag(values.remove("fm190.wan.auto")?)?;
    let reconnect = flag(values.remove("fm190.wan.reconnect")?)?;
    if !values.is_empty() {
        return None;
    }
    Some(Profile {
        apn: apn.into(),
        mode: mode.into(),
        band: band.into(),
        deployment: deployment.into(),
        mask,
        auto,
        reconnect,
    })
}
fn load() -> Option<Profile> {
    let out = std::process::Command::new("/sbin/uci")
        .args(["-q", "-X", "show", "fm190"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    parse(std::str::from_utf8(&out.stdout).ok()?)
}
pub fn summary() -> Value {
    match load() {
        None => json!({"valid":false,"active":false}),
        Some(p) => {
            json!({"valid":true,"active":false,"family":(["","ipv4","ipv6","dual"][p.mask as usize]),"auto":p.auto,"reconnect":p.reconnect,"mode":p.mode,"band":p.band,"deployment":p.deployment,"custom_apn":!p.apn.is_empty()})
        }
    }
}
#[cfg(any(test, feature = "qrtr_lab"))]
mod engine {
    use super::*;
    #[derive(Default, Clone, Copy)]
    struct Leg {
        fail: u8,
        due: u64,
        pending: Option<(u64, u64)>,
        up: bool,
        ever: bool,
    }
    #[derive(Default)]
    struct Plan {
        legs: [Leg; 2],
        seq: u64,
        stopped: bool,
        manual: bool,
    }
    impl Leg {
        fn fail(&mut self, now: u64) {
            self.pending = None;
            self.up = false;
            self.fail += 1;
            self.due = now.saturating_add(5 << (self.fail - 1));
        }
    }
    impl Plan {
        fn stop(&mut self) {
            self.stopped = true;
            self.manual = false;
            self.legs = Default::default()
        }
        fn start(&mut self) {
            if self.legs.iter().all(|l| !l.up && l.pending.is_none()) {
                self.legs = Default::default()
            }
            self.stopped = false;
            self.manual = true
        }
        fn tick(&mut self, p: &Profile, ready: bool, now: u64) -> Vec<(usize, u64)> {
            let mut a = vec![];
            for (i, l) in self.legs.iter_mut().enumerate() {
                if self.stopped || p.mask & (1 << i) == 0 {
                    *l = Leg::default();
                    continue;
                }
                if !ready {
                    if l.up || l.pending.is_some() {
                        l.fail(now)
                    }
                    continue;
                }
                if l.pending.is_some_and(|(_, d)| now >= d) {
                    l.fail(now)
                }
                if l.up
                    || l.pending.is_some()
                    || now < l.due
                    || l.fail >= 5
                    || !(p.auto || self.manual)
                    || (!p.reconnect && (l.ever || l.fail > 0))
                {
                    continue;
                }
                self.seq += 1;
                l.pending = Some((self.seq, now + 30));
                a.push((i, self.seq))
            }
            a
        }
        fn finish(&mut self, (i, id): (usize, u64), ok: bool, now: u64) -> bool {
            let l = &mut self.legs[i];
            let Some((token, deadline)) = l.pending else {
                return false;
            };
            if id != token || now >= deadline {
                return false;
            }
            if ok {
                l.up = true;
                l.ever = true;
                l.pending = None;
                l.fail = 0
            } else {
                l.fail(now)
            }
            true
        }
    }
    // Drive synthetic events only, with monotonic seconds and per-family tokens.
    pub(super) fn exercise() -> usize {
        let mut cases = 0;
        for mask in 1..=3u8 {
            for auto in [false, true] {
                for reconnect in [false, true] {
                    let p = Profile {
                        mode: "auto".into(),
                        band: "auto".into(),
                        deployment: "auto".into(),
                        apn: String::new(),
                        mask,
                        auto,
                        reconnect,
                    };
                    let mut m = Plan::default();
                    assert!(m.tick(&p, false, 0).is_empty());
                    let mut a = m.tick(&p, true, 1);
                    if !auto {
                        assert!(a.is_empty());
                        m.start();
                        a = m.tick(&p, true, 1)
                    }
                    assert_eq!(a.len(), mask.count_ones() as usize);
                    assert!(m.tick(&p, true, 2).is_empty());
                    for &e in &a {
                        assert!(m.finish(e, true, 3))
                    }
                    let i = a[0].0;
                    m.legs[i].fail(4);
                    assert!(m.tick(&p, true, 8).is_empty());
                    let r = m.tick(&p, true, 9);
                    assert_eq!(r.len(), reconnect as usize);
                    if reconnect {
                        assert_eq!(r[0].0, i);
                        assert!(!m.finish(a[0], true, 10));
                        if mask == 3 {
                            assert!(m.legs[1].up)
                        }
                    }
                    m.stop();
                    assert!(m.tick(&p, true, 1000).is_empty());
                    if reconnect {
                        assert!(!m.finish(r[0], true, 1001))
                    }
                    cases += 1;
                }
            }
        }
        let p = Profile {
            mode: "auto".into(),
            band: "auto".into(),
            deployment: "auto".into(),
            apn: String::new(),
            mask: 1,
            auto: true,
            reconnect: true,
        };
        let mut m = Plan::default();
        let e = m.tick(&p, true, 0)[0];
        assert!(!m.finish(e, true, 30));
        assert!(m.tick(&p, true, 30).is_empty());
        for t in [35, 45, 65, 105] {
            let e = m.tick(&p, true, t)[0];
            assert!(m.finish(e, false, t))
        }
        assert!(m.tick(&p, true, 999).is_empty());
        m.start();
        let e = m.tick(&p, true, 1000)[0];
        assert!(m.tick(&p, false, 1001).is_empty());
        assert!(!m.finish(e, true, 1002));
        cases + 1
    }
}
#[cfg(feature = "qrtr_lab")]
pub fn exercise() -> usize {
    engine::exercise()
}
#[test]
fn transitions() {
    assert_eq!(engine::exercise(), 13)
}
#[test]
fn profiles() {
    let base =
        "fm190.wan=profile\nfm190.wan.family=dual\nfm190.wan.auto=1\nfm190.wan.reconnect=0\n";
    assert!(parse(base).is_some());
    for a in ["a.b", "internet", "test-1.net", ""] {
        assert!(valid(a))
    }
    for a in [
        "a..b",
        "-a",
        "a-",
        ".a",
        "a.",
        "a b",
        "x'",
        "x\ny",
        "中",
        "a/b",
        &"x".repeat(64),
    ] {
        assert!(!valid(a))
    }
    for n in [48, 49] {
        assert_eq!(
            valid(&format!(
                "{}.{}.{}",
                "a".repeat(50),
                "b".repeat(50),
                "c".repeat(n)
            )),
            n == 48
        );
    }
    for m in ["auto", "nr", "lte_nr", "lte", "other"] {
        for b in ["auto", "n78", "n0"] {
            assert_eq!(
                parse(&format!("{base}fm190.wan.mode={m}\nfm190.wan.band={b}\n")).is_some(),
                m != "other" && b != "n0" && (m != "lte" || b == "auto")
            );
        }
    }
    assert!(parse(&base.replace("dual", "bad")).is_none());
    assert!(parse(&base.replace("auto=1", "auto=2")).is_none());
}
#[test]
fn profile_grid() {
    let mut accepted = 0;
    for m in ["auto", "nr", "lte_nr", "lte"] {
        for b in ["auto", "n1", "n28", "n41", "n77", "n78", "n79"] {
            for a in ["auto", "sa", "nsa", "invalid"] {
                let x=format!("fm190.wan=profile\nfm190.wan.family=dual\nfm190.wan.auto=0\nfm190.wan.reconnect=0\nfm190.wan.mode={m}\nfm190.wan.band={b}\nfm190.wan.deployment={a}");
                let ok = match m {
                    "lte" => b == "auto" && a == "auto",
                    "nr" => a == "auto" || a == "sa",
                    _ => a != "invalid",
                };
                assert_eq!(parse(&x).is_some(), ok);
                assert!(parse(&format!("{x}\nfm190.wan.mode=auto")).is_none());
                accepted += usize::from(ok);
            }
        }
    }
    assert_eq!(accepted, 57);
}
