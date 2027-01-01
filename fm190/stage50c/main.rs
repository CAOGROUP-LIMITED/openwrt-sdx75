#![forbid(unsafe_code)]
use stage49s::{decode, Status};
use stage49t::{Gate, Plan, Profile};
use stage49u::{Guard, Heartbeat, Sample};
use std::{
    collections::BTreeMap,
    env,
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
const U: &str = "unknown";
const OUT: &str = "/tmp/fm190-runtime.json";
const INPUT: &str = "/tmp/fm190-observation.kv";
const LIMIT: u64 = 8192;
fn read_snapshot(path: &Path) -> Option<String> {
    // Linux O_NOFOLLOW | O_NONBLOCK (arm64 uses different O_NOFOLLOW).
    #[cfg(target_arch = "aarch64")]
    const NOFOLLOW: i32 = 0x8000;
    #[cfg(not(target_arch = "aarch64"))]
    const NOFOLLOW: i32 = 0x20000;
    let valid =
        |m: fs::Metadata| m.is_file() && m.uid() == 0 && m.mode() & 0o022 == 0 && m.len() <= LIMIT;
    if !valid(fs::symlink_metadata(path).ok()?) {
        return None;
    }
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(NOFOLLOW | 0x800)
        .open(path)
        .ok()?;
    if !valid(f.metadata().ok()?) {
        return None;
    }
    let mut s = String::new();
    f.take(LIMIT + 1).read_to_string(&mut s).ok()?;
    (s.len() <= LIMIT as usize).then_some(s)
}
fn publish(path: &Path, data: &str) -> io::Result<()> {
    let tmp = path.with_file_name(format!(
        ".fm190d.{}.{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let result = f
        .write_all(data.as_bytes())
        .and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
type Fields<'a> = BTreeMap<&'a str, &'a str>;
fn parse(s: &str) -> Option<Fields<'_>> {
    let mut m = Fields::new();
    for field in s.split_ascii_whitespace() {
        let (k, v) = field.split_once('=')?;
        if k.is_empty() || v.is_empty() || m.insert(k, v).is_some() {
            return None;
        }
    }
    Some(m)
}
fn flag(s: &str) -> Option<bool> {
    match s {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}
fn tri(x: Option<bool>) -> &'static str {
    match x {
        Some(true) => "yes",
        Some(false) => "no",
        _ => U,
    }
}
fn check(xs: &[Option<bool>]) -> &'static str {
    if xs.contains(&Some(false)) {
        "blocked"
    } else if xs.contains(&None) {
        U
    } else {
        "met"
    }
}
fn indication(service: u32, s: &str) -> Option<Status> {
    if !s.is_ascii() || s.len() % 2 != 0 {
        return None;
    }
    let b: Vec<u8> = (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16))
        .collect::<Result<_, _>>()
        .ok()?;
    decode(service, None, &b).ok()
}
fn apn(s: &str) -> &str {
    if s.len() <= 150
        && s.split('.').all(|l| {
            !l.is_empty()
                && l.len() <= 63
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
    {
        s
    } else {
        U
    }
}
#[derive(Default)]
struct Monitor {
    guard: Guard,
    plan: Plan,
    seq: u64,
}
impl Monitor {
    fn render(&mut self, s: &str, wall: u64, now: u64, replay: bool) -> String {
        self.seq += 1;
        let mut m = parse(s).unwrap_or_default();
        let age = m
            .get("at")
            .and_then(|v| v.parse().ok())
            .and_then(|t| wall.checked_sub(t));
        let source = if replay {
            "replay"
        } else if age.is_some_and(|a| a <= 5) {
            "snapshot"
        } else {
            "none"
        };
        if !age.is_some_and(|a| a <= 5) {
            m.clear()
        }
        let get = |k: &str| m.get(k).copied().unwrap_or("");
        let bit = |k: &str| flag(get(k));
        let at = now.saturating_sub(age.unwrap_or_default());
        let zones = ["z0", "z1"].map(|k| get(k).parse().ok().map(|mc| Sample { at, mc }));
        let beat = match (bit("kernel"), bit("userspace")) {
            (Some(false), _) | (_, Some(false)) | (Some(true), Some(true)) => Some(Heartbeat {
                at,
                kernel_ok: bit("kernel") == Some(true),
                userspace_ok: bit("userspace") == Some(true),
                handoff: bit("handoff") == Some(true),
            }),
            _ => None,
        };
        let verdict = self.guard.check(now, zones, beat);
        let heat = format!("{:?}", verdict.heat).to_lowercase();
        let watch = format!("{:?}", verdict.watch).to_lowercase();
        let sim = match indication(11, get("uim")) {
            Some(Status::Card(0)) => "absent",
            Some(Status::Card(1)) => "present",
            Some(Status::Card(2)) => "error",
            _ => U,
        };
        let ready = match sim {
            "present" => bit("ready"),
            "absent" | "error" => Some(false),
            _ => None,
        };
        let (reg, ps) = match indication(3, get("nas")) {
            Some(Status::Nas { registration, ps }) => (
                match registration {
                    0 => "unregistered",
                    1 => "registered",
                    2 => "searching",
                    3 => "denied",
                    _ => U,
                },
                match ps {
                    1 => Some(true),
                    2 => Some(false),
                    _ => None,
                },
            ),
            _ => (U, None),
        };
        let rat = match get("rat") {
            r @ ("SA" | "NSA" | "LTE") => r,
            _ => U,
        };
        let band = get("band");
        let band = if matches!(
            (rat, band.as_bytes().first()),
            ("SA" | "NSA", Some(b'n')) | ("LTE", Some(b'B'))
        ) && band.len() <= 4
            && !band[1..].starts_with('0')
            && band[1..].bytes().all(|c| c.is_ascii_digit())
            && band.len() > 1
        {
            band
        } else {
            U
        };
        let cell = get("cell")
            .parse::<u64>()
            .ok()
            .filter(|v| rat != U && *v < 1u64 << if rat == "LTE" { 28 } else { 36 })
            .map_or("null".into(), |n| n.to_string());
        let bridge = check(&[bit("lan"), bit("l2"), bit("isolated"), bit("management")]);
        let mut gates = [Gate::default(); 2];
        let [v4,v6]=[0,1].map(|i|{
 let f=["4","6"][i];let b=|k:&str|bit(&format!("{k}{f}"));
 let bearer=match indication(1,get(&format!("wds{f}"))){Some(Status::Wds(1))=>"disconnected",Some(Status::Wds(2))=>"connected",Some(Status::Wds(3))=>"suspended",Some(Status::Wds(4))=>"authenticating",_=>U};
 gates[i]=Gate{sim_ready:ready==Some(true),registered:reg=="registered",packet_attached:ps==Some(true),service:bearer!=U,safe:verdict.permits_load()};
 let addr=b("addr");let route=b("route");let up=(bearer!=U).then_some(bearer=="connected");
 let routing=check(&[up,addr,route,bit("lan"),b("forward"),b("firewall")]);
 let pass=check(&[up,addr,route,bit("lan"),bit("single"),bit("management"),b("handover"),b("no_nat")]);
 format!(r#"{{"bearer":"{bearer}","address":"{}","default_route":"{}","reachability":"unknown","routing":"{routing}","ip_passthrough":"{pass}"}}"#,tri(addr),tri(route))
 });
        // No manual offers and no executor. Refuse to continue on policy regression.
        assert_eq!(self.plan.tick(now, gates), [None, None]);
        format!(
            r#"{{"version":"0.10.0-dev","mode":"observe","source":"{source}","timestamp":{wall},"sequence":{},"auto_dial":false,"reconnect":false,"hardware_control":false,"sim":"{sim}","sim_ready":"{}","registration":"{reg}","packet_attached":"{}","apn":"{}","rat":"{rat}","band":"{band}","cell":{cell},"ipv4":{v4},"ipv6":{v6},"bridge":"{bridge}","thermal":"{heat}","heartbeat":"{watch}"}}"#,
            self.seq,
            tri(ready),
            tri(ps),
            apn(get("apn"))
        ) + "\n"
    }
}
fn main() -> io::Result<()> {
    let mut monitor = Monitor {
        plan: Plan::new(Profile {
            auto: false,
            reconnect: false,
        }),
        ..Monitor::default()
    };
    let args: Vec<_> = env::args().skip(1).collect();
    if args == ["--replay"] {
        let mut data = String::new();
        io::stdin().take(1048577).read_to_string(&mut data)?;
        if data.len() > 1048576 || data.trim().is_empty() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        for line in data.lines() {
            if line.len() > LIMIT as usize {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let (t, s) = line.split_once(' ').ok_or(io::ErrorKind::InvalidData)?;
            let t = t.parse().map_err(|_| io::ErrorKind::InvalidData)?;
            print!("{}", monitor.render(s, t, t, true));
        }
        return Ok(());
    }
    let mut once = false;
    let mut input = Path::new(INPUT);
    let mut output = Path::new(OUT);
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--once" => once = true,
            "--input" => input = Path::new(it.next().ok_or(io::ErrorKind::InvalidInput)?),
            "--output" => output = Path::new(it.next().ok_or(io::ErrorKind::InvalidInput)?),
            "--version" => {
                println!("fm190d 0.10.0-dev");
                return Ok(());
            }
            _ => return Err(io::ErrorKind::InvalidInput.into()),
        }
    }
    let start = Instant::now();
    loop {
        let s = read_snapshot(input).unwrap_or_default();
        let wall = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let json = monitor.render(&s, wall, 10 + start.elapsed().as_secs(), false);
        publish(output, &json)?;
        if once {
            print!("{json}");
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}
