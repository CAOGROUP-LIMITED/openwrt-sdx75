// Native only, one thread. Actual dispatch + lease + provider + Rust fm_words.
use std::{mem::zeroed, ptr};
type P = *mut u8;
#[repr(C)]
struct Link {
    next: *mut Link,
    prev: *mut Link,
}
#[repr(C)]
struct Client {
    kind: i32,
    id: u8,
    traffic: i32,
    list: Link,
    priv_: P,
    test: bool,
    net: P,
}
#[repr(C)]
struct Intf {
    c: *mut Client,
    event: bool,
    net: P,
}
#[repr(C)]
struct Rtk {
    bar: u64,
    size: u32,
    q: u8,
    tail: u64,
    num: u8,
}
#[repr(C)]
struct Setup {
    valid: bool,
    ring: u64,
    sg: P,
    len: u32,
    pool: bool,
    base: u64,
    pool_sg: P,
    n: u32,
    data: *mut [u64; 2],
    size: u32,
    notify: P,
    priv_: P,
    rtk: Rtk,
    db: u64,
    val: u32,
}
#[repr(C)]
struct Pipe {
    link: Link,
    dir: i32,
    s: Setup,
    client: *mut Client,
    traffic: i32,
    tc: u32,
    hdl: u32,
}
#[repr(C)]
struct Batch {
    words: [[u32; 2]; 16],
    n: u32,
}
#[repr(C)]
struct Door {
    pa: u64,
    val: u32,
}
#[repr(C)]
struct Irq {
    num: i32,
    active: bool,
    ack: P,
    fault: P,
    ctx: P,
}
#[repr(C)]
struct Backend {
    ctx: P,
    dev: P,
    domain: P,
    sg: [P; 2],
    events: [u32; 2],
    irq: i32,
    cb: [*const (); 12],
}
unsafe extern "C" {
    fn fm_provider_attach(b: &Backend, e: &[bool; 8]) -> i32;
    fn fm_claim(st: &mut u32, c: *mut Client, i: *mut Intf, bw: u32) -> i32;
    fn fm_release(st: &mut u32, c: *mut Client, i: *mut Intf) -> i32;
    fn ipa_eth_client_disconn_pipes(c: *mut Client) -> i32;
}
static mut FAIL: u32 = 0;
static mut HELD: u32 = 0;
static mut SEEN: u32 = 0;
// Bit order is acquisition order. Partial program, unmask and queue errors
// intentionally leave dirty state. The independent oracle requires LIFO
// except for software interface metadata (removed last by lease.h).
unsafe fn step(bit: u32, on: bool) -> i32 {
    let tag = 1u32 << (bit + if on { 0 } else { 16 });
    assert_eq!(SEEN & tag, 0);
    SEEN |= tag;
    let fail = FAIL & tag != 0;
    let flag = 1 << bit;
    if on {
        assert_eq!(HELD & flag, 0);
        if !fail || matches!(bit, 4 | 7 | 8) {
            HELD |= flag;
        }
    } else {
        assert_ne!(HELD & flag, 0);
        if bit == 9 {
            assert_eq!({ HELD }, 512)
        } else {
            assert_eq!(HELD & 511 & !(2 * flag - 1), 0)
        }
        if !fail {
            HELD &= !flag;
        }
    }
    if fail {
        -5
    } else {
        0
    }
}
unsafe extern "C" fn power(_: P, on: bool) -> i32 {
    step(0, on)
}
#[no_mangle]
unsafe extern "C" fn fm_peer_map(p: *mut P, d: P, s: P, domain: P) -> i32 {
    assert!((*p).is_null());
    let rc = step(s as u32, true);
    if rc == 0 {
        *p = d;
        *p.add(1) = s;
        *p.add(2) = domain
    }
    rc
}

#[no_mangle]
unsafe extern "C" fn fm_peer_drop(p: *mut P, drained: bool) -> i32 {
    assert!(drained && !(*p).is_null());
    let rc = step(*p.add(1) as u32, false);
    if rc == 0 {
        ptr::write_bytes(p, 0, 3)
    }
    rc
}
unsafe extern "C" fn coverage(_: P, _: *const Client) -> i32 {
    let v = step(3, true);
    HELD &= !(1 << 3);
    v
}
unsafe extern "C" fn program(_: P, w: *const Batch, o: *mut Door) -> i32 {
    for j in 0..2 {
        let a = &*w.add(j);
        assert_eq!(a.n, 14 + j as u32);
        assert_eq!(a.words[0], [0x1c000 + 128 * (3 + j as u32), 0x2000000c]);
        assert_eq!(a.words[4][0], 0x14000 + 128 * [17, 26][j]);
        assert_eq!(
            a.words[a.n as usize - 1][1],
            0x40000120 + j as u32 * 0x100000
        );
        (*o.add(j)).pa = 0x1000 + 4 * j as u64;
        (*o.add(j)).val = 10 + j as u32;
    }
    if FAIL & 1024 != 0 {
        (*o).pa = 0;
    }
    step(4, true)
}
unsafe extern "C" fn reset(_: P) -> i32 {
    step(4, false)
}
#[no_mangle]
unsafe extern "C" fn fm_irq_start(p: *mut Irq, n: i32) -> i32 {
    assert!(!(*p).active && n == 8);
    let v = step(5, true);
    (*p).active = v == 0;
    v
}
#[no_mangle]
unsafe extern "C" fn fm_irq_stop(p: *mut Irq, m: bool) -> i32 {
    assert!(m && (*p).active);
    let v = step(5, false);
    (*p).active = v != 0;
    v
}
unsafe extern "C" fn perf(_: P, n: u32) -> i32 {
    assert_eq!(n, 2500);
    let v = step(6, true);
    HELD &= !(1 << 6);
    v
}
unsafe extern "C" fn mask(_: P, m: bool) -> i32 {
    step(7, !m)
}
unsafe extern "C" fn queue(_: P, m: bool) -> i32 {
    step(8, m)
}
unsafe extern "C" fn interface(_: P, _: *mut Intf, m: bool) -> i32 {
    step(9, m)
}
extern "C" fn ack(_: P) -> bool {
    false
}
extern "C" fn fault(_: P) {}
extern "C" fn cfg(_: P, _: P) -> i32 {
    -95
}
extern "C" fn ready(_: P, _: P, _: bool) -> i32 {
    -95
}
fn main() {
    unsafe {
        let mut b = Backend {
            ctx: ptr::null_mut(),
            dev: 3 as P,
            domain: 4 as P,
            sg: [1 as P, 2 as P],
            events: [3, 4],
            irq: 8,
            cb: [
                ack as _,
                fault as _,
                power as _,
                coverage as _,
                program as _,
                reset as _,
                mask as _,
                queue as _,
                perf as _,
                interface as _,
                cfg as _,
                ready as _,
            ],
        };
        let yes = [true; 8];
        if cfg!(locked) {
            assert_eq!(fm_provider_attach(&b, &yes), -95);
            println!("LOCK_OK");
            return;
        }
        b.sg[1] = 1 as P;
        assert_eq!(fm_provider_attach(&b, &yes), -22);
        b.sg[1] = 2 as P;
        for j in 0..8 {
            let mut ev = yes;
            ev[j] = false;
            assert_eq!(fm_provider_attach(&b, &ev), -95);
        }
        assert_eq!(fm_provider_attach(&b, &yes), 0);
        assert_eq!(fm_provider_attach(&b, &yes), -16);
        let mut c: Client = zeroed();
        let mut i: Intf = zeroed();
        let mut pipes: [Pipe; 2] = zeroed();
        let mut maps = [[[0u64; 2]; 8]; 2];
        c.kind = 3;
        c.list.next = &mut pipes[0].link;
        c.list.prev = &mut pipes[1].link;
        for j in 0..2 {
            let p = &mut pipes[j];
            p.dir = 1 - j as i32;
            p.client = &mut c;
            p.link.next = if j == 0 { c.list.prev } else { &mut c.list };
            p.link.prev = if j == 0 { &mut c.list } else { c.list.next };
            let s = &mut p.s;
            s.valid = true;
            s.ring = 0x140000000 + j as u64 * 0x100000;
            s.len = 256;
            s.n = 8;
            s.size = 2048;
            s.rtk.bar = 0x120000000;
            s.rtk.size = 0x4000;
            s.rtk.tail = 0x2800 * j as u64;
            for k in 0..8 {
                maps[j][k][0] = 0x248000000 + j as u64 * 0x100000 + k as u64 * 2048;
            }
            s.data = maps[j].as_mut_ptr();
        }
        let mut st = 0;
        let mut cases = 0;
        let mut pinned = 0;
        pipes[1].s.rtk.q = 2;
        pipes[1].s.rtk.tail = 0x2808;
        assert_eq!(fm_claim(&mut st, &mut c, &mut i, 2500), -22);
        pipes[1].s.rtk.q = 0;
        pipes[1].s.rtk.tail = 0x2800;
        maps[1][7][0] += 1;
        assert_eq!(fm_claim(&mut st, &mut c, &mut i, 2500), -22);
        maps[1][7][0] -= 1;
        std::hint::black_box(&maps);
        assert_eq!({ SEEN }, 0);
        for up in 0..=11 {
            for down in 0..256u32 {
                FAIL = if up == 11 { 0 } else { 1 << up };
                for (k, bit) in [0, 1, 2, 4, 5, 7, 8, 9].iter().enumerate() {
                    FAIL |= ((down >> k) & 1) << (16 + bit);
                }
                SEEN = 0;
                let rc = fm_claim(&mut st, &mut c, &mut i, 2500);
                let expected = [0, 1, 3, 7, 23, 23, 55, 183, 439, 439, 23, 951][up];
                let mut left = expected;
                for bit in [8, 7, 5, 4, 2, 1, 0, 9] {
                    if left & (1 << bit) != 0 {
                        if FAIL & (1 << (16 + bit)) != 0 {
                            break;
                        }
                        left &= !(1 << bit);
                    }
                }
                if up == 11 {
                    assert_eq!((rc, st, HELD), (0, 3, expected));
                    assert_eq!(pipes[1].s.db, 0x1004);
                    let mut other: Client = zeroed();
                    other.kind = 3;
                    assert_eq!(ipa_eth_client_disconn_pipes(&mut other), -22);
                    assert_eq!(
                        fm_release(&mut st, &mut c, &mut i),
                        if left == 0 { 0 } else { -5 }
                    );
                } else {
                    assert_eq!(
                        rc,
                        if left != 0 {
                            -117
                        } else if up == 10 {
                            -22
                        } else {
                            -5
                        }
                    );
                    if up < 9 || up == 10 {
                        assert_eq!(pipes[0].s.db, 0)
                    }
                }
                assert_eq!({ HELD }, left, "{up} {down}");
                assert_eq!(st, ((left & 511 != 0) as u32) | ((left >> 9) << 1));
                if st != 0 {
                    pinned += 1;
                    assert_eq!(fm_claim(&mut st, &mut c, &mut i, 2500), -16);
                }
                FAIL = 0;
                SEEN = 0;
                assert_eq!(fm_release(&mut st, &mut c, &mut i), 0);
                assert_eq!(fm_release(&mut st, &mut c, &mut i), 0);
                assert_eq!((st, HELD, pipes[0].s.db, pipes[1].s.db), (0, 0, 0, 0));
                cases += 1;
            }
        }
        println!("PROVIDER_OK cases={cases} quarantined_then_released={pinned}");
    }
}