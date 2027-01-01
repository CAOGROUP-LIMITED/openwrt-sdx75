use serde_json::{json, Value};
fn word(v: &[u8]) -> u16 {
    u16::from_le_bytes([v[0], v[1]])
}
// Decode atomically. No partial state is published on malformed TLVs.
fn decode(id: u8, tx: u16, b: &[u8]) -> Option<Value> {
    if b.len() < 7
        || b[0] != 2
        || word(&b[1..]) != tx
        || word(&b[3..]) != id as u16
        || word(&b[5..]) as usize + 7 != b.len()
    {
        return None;
    }
    let mut tags = [None; 256];
    let mut r = &b[7..];
    while !r.is_empty() {
        if r.len() < 3 {
            return None;
        }
        let n = word(&r[1..]) as usize;
        let v = r.get(3..3 + n)?;
        if tags[r[0] as usize].replace(v).is_some() {
            return None;
        }
        r = &r[3 + n..];
    }
    if tags[2]? != [0; 4] {
        return None;
    }
    let mut out = json!({});
    match id {
        0x24 => {
            let v = tags[1]?;
            if v.len() < 5 || v.len() != 5 + v[4] as usize {
                return None;
            }
            out["registration"] = json!(match v[0] {
                0 => "idle",
                1 => "registered",
                2 => "searching",
                3 => "denied",
                _ => "unknown",
            });
            if let Some(p) = tags[18] {
                if p.len() < 5 || p.len() != 5 + p[4] as usize {
                    return None;
                }
                let name = std::str::from_utf8(&p[5..]).unwrap_or("");
                if !name.is_empty() && name.chars().all(|c| !c.is_control()) {
                    out["operator"] = json!(name)
                }
            }
        }
        0x22 => {
            let [x] = tags[1]? else { return None };
            out["packet_service"] = json!(match x {
                1 => "disconnected",
                2 => "connected",
                3 => "suspended",
                _ => "unknown",
            });
        }
        0x2f => {
            let v = tags[16]?;
            if v.len() < 15 || v[8] != 1 || v[14] > 8 {
                return None;
            }
            let mut i = 15;
            for _ in 0..v[14] {
                let l = *v.get(i + 6)? as usize;
                if l > 32 {
                    return None;
                }
                i += 14 + l;
            }
            if i != v.len() {
                return None;
            }
            out["sim"] = json!(match v[9] {
                0 => "absent",
                1 => "present",
                2 => "error",
                _ => "unknown",
            });
        }
        0x43 => {
            if let Some(a) = tags[46] {
                let f = u32::from_le_bytes(a.try_into().ok()?);
                if f <= 3279165 {
                    out["arfcn"] = json!(f)
                }
            }
            if let Some(c) = tags[47] {
                if c.len() != 22 {
                    return None;
                }
                let pci = word(&c[14..]);
                let nci = u64::from_le_bytes(c[6..14].try_into().ok()?);
                if pci <= 1007 {
                    out["pci"] = json!(pci)
                }
                if nci < 1 << 36 {
                    out["nci"] = json!(nci.to_string())
                }
                out["tac_hex"] = json!(format!("{:02X}{:02X}{:02X}", c[3], c[4], c[5]));
            }
        }
        0x4f => {
            if let Some(v) = tags[23] {
                if v.len() != 4 {
                    return None;
                }
                let p = word(v) as i16;
                let s = word(&v[2..]) as i16;
                if (-140..=-44).contains(&p) {
                    out["rsrp_dbm"] = json!(p)
                }
                if (-230..=400).contains(&s) {
                    out["snr_tenth_db"] = json!(s)
                }
            }
            if let Some(v) = tags[24] {
                if v.len() != 2 {
                    return None;
                }
                let q = word(v) as i16;
                if (-43..=20).contains(&q) {
                    out["rsrq_db"] = json!(q)
                }
            }
        }
        0x31 => {
            let v = tags[1]?;
            if v.is_empty() || v.len() != 1 + 5 * v[0] as usize {
                return None;
            }
            let bands: Vec<_> = v[1..]
                .chunks_exact(5)
                .filter(|e| e[0] == 12)
                .filter_map(|e| match word(&e[1..]) {
                    250 => Some("n1"),
                    257 => Some("n28"),
                    259 => Some("n41"),
                    268 => Some("n77"),
                    269 => Some("n78"),
                    270 => Some("n79"),
                    _ => None,
                })
                .collect();
            out["nr_bands"] = json!(bands)
        }
        _ => return None,
    }
    Some(out)
}
#[cfg(feature = "qrtr_lab")]
pub use lab::collect;
#[cfg(feature = "qrtr_lab")]
mod lab {
    use super::*;
    use std::{
        fs::File,
        os::fd::{AsRawFd, FromRawFd},
    };
    #[repr(C)]
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Addr {
        family: u16,
        pad: u16,
        node: u32,
        port: u32,
    }
    fn addr(node: u32, port: u32) -> Addr {
        Addr {
            family: 42,
            pad: 0,
            node,
            port,
        }
    }
    extern "C" {
        fn socket(f: i32, t: i32, p: i32) -> i32;
        fn sendto(fd: i32, b: *const u8, n: usize, flags: i32, a: *const Addr, l: u32) -> isize;
        fn recvfrom(fd: i32, b: *mut u8, n: usize, flags: i32, a: *mut Addr, l: *mut u32) -> isize;
    }
    const CTRL: u32 = 0xfffffffe;
    fn words(w: &[u32]) -> Vec<u8> {
        w.iter().flat_map(|v| v.to_le_bytes()).collect()
    }
    fn val(b: &[u8], i: usize) -> u32 {
        u32::from_le_bytes(b[4 * i..4 * i + 4].try_into().unwrap())
    }
    fn send(s: &File, a: Addr, data: &[u8]) -> isize {
        unsafe { sendto(s.as_raw_fd(), data.as_ptr(), data.len(), 0, &a, 12) }
    }

    fn read(s: &File, peer: Addr) -> Option<Vec<u8>> {
        let mut b = vec![0; 8192];
        let mut from = addr(0, 0);
        let mut len = 12;
        let n = unsafe {
            recvfrom(
                s.as_raw_fd(),
                b.as_mut_ptr(),
                b.len(),
                0x20 | 0x40,
                &mut from,
                &mut len,
            )
        };
        if n < 0 || n as usize > b.len() || from != peer || len != 12 {
            return None;
        }
        b.truncate(n as usize);
        Some(b)
    }
    fn wait(s: &File, p: Addr) -> Option<Vec<u8>> {
        for _ in 0..30 {
            if let Some(v) = read(s, p) {
                return Some(v);
            }
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
        None
    }
    pub fn collect(mut v: Value) -> Value {
        if !std::fs::read_to_string("/proc/cmdline")
            .unwrap_or_default()
            .split_whitespace()
            .any(|x| x == "fm_qmi_lab=1")
            || !std::path::Path::new("/tmp/qrtr-tun").exists()
        {
            return v;
        }
        v["lab"] = json!(true);
        for (svc, ids) in [
            (3, &[0x24u8, 0x4f, 0x31, 0x43][..]),
            (1, &[0x22][..]),
            (11, &[0x2f][..]),
        ] {
            let fd = unsafe { socket(42, 2, 0) };
            if fd < 0 {
                continue;
            }
            let s = unsafe { File::from_raw_fd(fd) };
            let ns = addr(1, CTRL);
            if send(&s, ns, &words(&[10, svc, 0, 0, 0])) != 20 {
                continue;
            }
            let Some(ann) = wait(&s, ns) else { continue };
            if ann != words(&[4, svc, 1, 73, 7000 + svc]) {
                continue;
            }
            let peer = addr(val(&ann, 3), val(&ann, 4));
            for &id in ids {
                let tx = 0x1500 + id as u16;
                if send(&s, peer, &[0, id, 21, id, 0, 0, 0]) != 7 {
                    continue;
                }
                if let Some(fields) = wait(&s, peer).and_then(|b| decode(id, tx, &b)) {
                    v.as_object_mut()
                        .unwrap()
                        .extend(fields.as_object().unwrap().clone())
                }
            }
        }
        v
    }
}
#[test]
fn validate() {
    let b = [
        2, 1, 0, 79, 0, 19, 0, 2, 4, 0, 0, 0, 0, 0, 23, 4, 0, 0, 128, 0, 128, 24, 2, 0, 0, 128,
    ];
    assert_eq!(decode(79, 1, &b), Some(json!({})));
    for i in 0..b.len() {
        assert!(decode(79, 1, &b[..i]).is_none())
    }
    for i in [0, 1, 3, 5, 10, 15, 22] {
        let mut a = b;
        a[i] ^= 1;
        assert!(decode(79, 1, &a).is_none())
    }
    let mut a = b;
    a[21] = 25; // Unknown optional extensions must be ignored.
    assert_eq!(decode(79, 1, &a), Some(json!({})));
    a[21] = 23;
    assert!(decode(79, 1, &a).is_none());
}
