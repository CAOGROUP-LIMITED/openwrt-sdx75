#[allow(dead_code)]
#[path = "../../stage49w/lib.rs"]
mod policy;
use policy::{Class, Decision, Ledger, Limits};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Component, Path},
    time::{SystemTime, UNIX_EPOCH},
};
type R<T = ()> = Result<T, Box<dyn std::error::Error>>;
const M: u64 = 1 << 20;
const LIMIT: Limits = Limits {
    capacity: 72 * M,
    reserve: 16 * M,
    cache: 4 * M,
    ram: 0,
    bytes_per_hour: 64 * M,
    ops_per_hour: 64,
    gap: 0,
};
const MAX: u64 = 16 * M;
const HELP:&str="fm190-app 0.10.0-dev private\n--sandbox /absolute/.../fm190-sandbox {status|recover|install ID VERSION in-FILE|rollback ID|uninstall ID|cache KEY ...}";
fn check(ok: bool, msg: &'static str) -> R {
    if ok {
        Ok(())
    } else {
        Err(msg.into())
    }
}
fn valid(s: &str) -> bool {
    (1..=48).contains(&s.len())
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}
fn digest(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn hash(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}
fn cut(_s: &str) {
    #[cfg(feature = "fault")]
    if env::var("FM_CUT").as_deref() == Ok(_s) {
        std::process::exit(77)
    }
}
// Pin each directory before resolving the next component. All subsequent names are flat.
fn enter(s: &str) -> R<File> {
    let path = Path::new(s);
    check(
        path.is_absolute() && path.file_name() == Some("fm190-sandbox".as_ref()),
        "need absolute fm190-sandbox",
    )?;
    let mut root = File::open("/")?;
    env::set_current_dir("/")?;
    for c in path.components().skip(1) {
        let Component::Normal(name) = c else {
            return Err("invalid path".into());
        };
        check(
            !matches!(name.to_str(), Some("dev" | "proc" | "sys")),
            "reserved path",
        )?;
        root = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
            .open(name)?;
        use std::os::fd::AsRawFd;
        if unsafe { libc::fchdir(root.as_raw_fd()) } != 0 {
            return Err(io::Error::last_os_error().into());
        }
    }
    let m = root.metadata()?;
    check(
        m.uid() == unsafe { libc::geteuid() } && m.mode() & 0o7777 == 0o700,
        "need owner-only directory mode 0700",
    )?;
    root.try_lock()?;
    Ok(root)
}
fn meta(n: &str) -> R<Option<u64>> {
    match fs::symlink_metadata(n) {
        Ok(m) => {
            check(
                m.is_file()
                    && m.nlink() == 1
                    && m.uid() == unsafe { libc::geteuid() }
                    && m.mode() & 0o022 == 0,
                "unsafe entry",
            )?;
            Ok(Some(m.len()))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}
fn read(n: &str, max: u64) -> R<Vec<u8>> {
    let size = meta(n)?.ok_or("missing regular file")?;
    check(size > 0 && size <= max, "size outside limit")?;
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(n)?;
    let mut b = Vec::new();
    f.take(max + 1).read_to_end(&mut b)?;
    check(b.len() as u64 == size, "changed file")?;
    Ok(b)
}
fn atomic(dir: &File, name: &str, b: &[u8], mode: u32) -> R {
    meta(name)?;
    let mut f = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(mode)
        .open(".pending")?;
    f.write_all(b)?;
    f.sync_all()?;
    drop(f);
    check(read(".pending", MAX)? == b, "readback failed")?;
    if name == "index" {
        cut("index-ready")
    } else if name != "wear" {
        cut("payload-ready")
    }
    fs::rename(".pending", name)?;
    dir.sync_all()?;
    cut(if name == "index" {
        "committed"
    } else if name == "wear" {
        "charged"
    } else {
        "published"
    });
    Ok(())
}
fn sealed(s: &str) -> String {
    format!("{}\n{}", digest(s.as_bytes()), s)
}
fn load(n: &str) -> R<String> {
    let data = String::from_utf8(read(n, 128 * 1024)?)?;
    let (h, s) = data.split_once('\n').ok_or("bad record")?;
    check(digest(s.as_bytes()) == h, "record checksum")?;
    Ok(s.into())
}
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct App(String, String, String);
impl App {
    fn blob(&self) -> String {
        format!("app-{}", self.2)
    }
    fn line(&self) -> String {
        format!("{} {} {}\n", self.0, self.1, self.2)
    }
}
fn parse(s: &str) -> R<Vec<App>> {
    s.lines()
        .map(|line| {
            let a: Vec<_> = line.split(' ').collect();
            check(
                a.len() == 3 && valid(a[0]) && valid(a[1]) && hash(a[2]),
                "bad manifest",
            )?;
            Ok(App(a[0].into(), a[1].into(), a[2].into()))
        })
        .collect()
}
type Db = BTreeMap<String, Vec<App>>;
fn encode(db: &Db) -> String {
    sealed(&db.values().flatten().map(App::line).collect::<String>())
}
fn pins() -> R<BTreeSet<App>> {
    Ok(parse(&String::from_utf8(read("trusted", 128 * 1024)?)?)?
        .into_iter()
        .collect())
}
fn database() -> R<Db> {
    let mut db = Db::new();
    if meta("index")?.is_some() {
        for a in parse(&load("index")?)? {
            let v = db.entry(a.0.clone()).or_default();
            check(v.len() < 2 && !v.contains(&a), "bad generations")?;
            v.push(a)
        }
    }
    Ok(db)
}
fn verify(db: &Db) -> R {
    if db.is_empty() {
        return Ok(());
    }
    let allowed = pins()?;
    for a in db.values().flatten() {
        check(
            allowed.contains(a) && digest(&read(&a.blob(), MAX)?) == a.2,
            "untrusted or corrupt generation",
        )?
    }
    Ok(())
}
fn scan(db: &Db, clean: bool, dir: &File) -> R<u64> {
    let live: BTreeSet<_> = db.values().flatten().map(App::blob).collect();
    let mut used = 0u64;
    let mut dirty = false;
    for e in fs::read_dir(".")? {
        let name = e?.file_name().into_string().map_err(|_| "bad entry")?;
        let size = meta(&name)?.ok_or("missing entry")?;
        let orphan = name == ".pending"
            || name.strip_prefix("app-").is_some_and(hash) && !live.contains(&name);
        if orphan && clean {
            fs::remove_file(name)?;
            dirty = true;
            cut("gc")
        } else {
            used = used.checked_add(size).ok_or("size overflow")?
        }
    }
    if dirty {
        dir.sync_all()?
    }
    Ok(used)
}
fn charge(dir: &File, n: u64) -> R {
    let hour = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() / 3600;
    let (mut bytes, mut ops) = (0, 0);
    if meta("wear")?.is_some() {
        let x = load("wear")?
            .split_whitespace()
            .map(str::parse::<u64>)
            .collect::<Result<Vec<_>, _>>()?;
        check(x.len() == 3 && x[0] <= hour, "clock or wear record")?;
        if x[0] == hour {
            bytes = x[1];
            ops = x[2]
        }
    }
    check(
        ops < (LIMIT.ops_per_hour as u64) && bytes <= LIMIT.bytes_per_hour - n,
        "hourly quota",
    )?;
    atomic(
        dir,
        "wear",
        sealed(&format!("{hour} {} {}\n", bytes + n, ops + 1)).as_bytes(),
        0o600,
    )
}
fn ledger<T>(r: Result<T, policy::Reject>) -> R<T> {
    Ok(r.map_err(|e| format!("policy: {e:?}"))?)
}
fn cache(names: &[String]) -> R {
    let mut l = ledger(Ledger::new(LIMIT, 0))?;
    let mut mem: BTreeMap<&String, Vec<u8>> = BTreeMap::new();
    for name in names {
        if let Some(data) = mem.get(name) {
            println!("hit {name} {}", digest(data));
            continue;
        }
        check(
            valid(name) && name.starts_with("in-") && !mem.contains_key(name),
            "bad cache key",
        )?;
        let n = meta(name)?.ok_or("missing input")?;
        check(
            ledger(l.plan(0, Class::Cache, n, 0, false))? == Decision::Volatile,
            "nonvolatile",
        )?;
        let data = read(name, n)?;
        println!("{name} {n} {}", digest(&data));
        mem.insert(name, data);
    }
    println!(
        "RAM bytes={} no writeback",
        mem.values().map(Vec::len).sum::<usize>()
    );
    Ok(())
}
fn run() -> R {
    let args: Vec<_> = env::args().skip(1).collect();
    if args == ["--help"] || args == ["--version"] {
        println!("{HELP}");
        return Ok(());
    }
    check(args.len() >= 3 && args[0] == "--sandbox", HELP)?;
    let dir = enter(&args[1])?;
    let cmd = &args[2];
    let rest = &args[3..];
    if cmd == "cache" && !rest.is_empty() {
        return cache(rest);
    }
    let mut db = database()?;
    let mut payload = None;
    match (cmd.as_str(), rest) {
        ("status" | "recover", []) => {
            verify(&db)?;
            let used = scan(&db, cmd == "recover", &dir)?;
            println!(
                "used={used} peak_limit={} cache={}",
                LIMIT.capacity - LIMIT.reserve,
                LIMIT.cache
            );
            for v in db.values() {
                for (i, a) in v.iter().enumerate() {
                    println!("{} {} {} {}", ["active", "previous"][i], a.0, a.1, a.blob())
                }
            }
            return Ok(());
        }
        ("install", [id, ver, file])
            if valid(id) && valid(ver) && valid(file) && file.starts_with("in-") =>
        {
            let data = read(file, MAX)?;
            let a = App(id.clone(), ver.clone(), digest(&data));
            check(pins()?.contains(&a), "not on trusted allowlist")?;
            verify(&db)?;
            let v = db.entry(id.clone()).or_default();
            if v.first() == Some(&a) {
                println!("unchanged");
                return Ok(());
            }
            let dest = a.blob();
            if meta(&dest)?.is_none() {
                payload = Some((dest, data))
            } else {
                check(read(&dest, MAX)? == data, "bad stored blob")?
            }
            v.insert(0, a);
            v.truncate(2)
        }
        ("rollback", [id]) if valid(id) => {
            let v = db.get_mut(id).ok_or("missing app")?;
            check(v.len() == 2, "no previous generation")?;
            v.swap(0, 1)
        }
        ("uninstall", [id]) if valid(id) => {
            db.remove(id).ok_or("missing app")?;
        }
        _ => return Err(HELP.into()),
    }
    check(meta(".pending")?.is_none(), "recover first")?;
    let used = scan(&db, false, &dir)?;
    let record = encode(&db);
    check(record.len() <= 128 * 1024, "index full")?;
    let n = record.len() as u64 + payload.as_ref().map_or(0, |(_, b)| b.len() as u64) + 256;
    let mut l = ledger(Ledger::new(LIMIT, used))?;
    let Decision::Reserved(token) = ledger(l.plan(0, Class::Package, n, 0, true))? else {
        return Err("reservation".into());
    };
    let result = (|| -> R {
        charge(&dir, n)?;
        if let Some((dest, b)) = payload {
            atomic(&dir, &dest, &b, 0o500)?
        }
        verify(&db)?;
        atomic(&dir, "index", record.as_bytes(), 0o600)?;
        check(database()? == db, "commit mismatch")?;
        scan(&db, true, &dir)?;
        Ok(())
    })();
    ledger(l.settle(token, result.is_ok()))?;
    result?;
    println!("committed");
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("fm190-app: {e}");
        std::process::exit(1)
    }
}
