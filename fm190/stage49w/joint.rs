use stage49s::*;
use stage49t::*;
use stage49u::*;
use stage49w::*;
use Class::*;
use Family::*;
use Outcome::*;
fn qr(cmd: u32, port: u32) -> Vec<u8> {
    [cmd, 1, 0x202, 7, port]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect()
}
fn frame(tx: u16) -> Vec<u8> {
    vec![
        2,
        tx as u8,
        (tx >> 8) as u8,
        34,
        0,
        11,
        0,
        2,
        4,
        0,
        0,
        0,
        0,
        0,
        1,
        1,
        0,
        2,
    ]
}
fn add() -> Control {
    control(&qr(4, 88), 1, 2).unwrap()
}
#[test]
fn lifecycle() {
    let mut s = Stream::new(1);
    s.observe(add()).unwrap();
    let a = s.issue().unwrap();
    assert_eq!(s.issue(), Err(Error::Busy));
    s.observe(add()).unwrap();
    s.observe(control(&qr(5, 89), 1, 2).unwrap()).unwrap();
    assert_eq!(s.complete(a, &frame(1)), Ok(Status::Wds(2)));
    s.observe(control(&qr(5, 88), 1, 2).unwrap()).unwrap();
    assert_eq!(s.cached(), None);
    s.observe(add()).unwrap();
    let b = s.issue().unwrap();
    assert_eq!(s.complete(a, &frame(1)), Err(Error::Stale));
    assert!(s.complete(b, &frame(1)).is_ok());
    s.observe(Control::Bye(7)).unwrap();
    assert!(s.issue().is_err());
    assert!(control(&qr(4, 88), 1, 3).is_err());
    assert!(control(&qr(4, 88)[..19], 1, 2).is_err());
}
#[test]
fn wrap() {
    let mut s = Stream::new(1);
    s.observe(add()).unwrap();
    let old = s.issue().unwrap();
    s.expire();
    for n in 2..=u16::MAX {
        let t = s.issue().unwrap();
        assert_eq!(t.tx, n);
        s.complete(t, &frame(n)).unwrap();
    }
    let t = s.issue().unwrap();
    assert_eq!(t.tx, old.tx);
    assert_ne!(t.generation, old.generation);
    assert!(s.complete(old, &frame(1)).is_err());
    assert!(s.complete(t, &frame(1)).is_ok());
}
#[test]
fn shapes() {
    let b = frame(1);
    for n in 0..b.len() {
        assert!(decode(1, Some(1), &b[..n]).is_err())
    }
    for i in [5, 6, 8, 9, 15, 16] {
        for v in 0..=255 {
            let mut x = b.clone();
            x[i] = v;
            if v != b[i] {
                assert!(decode(1, Some(1), &x).is_err())
            }
        }
    }
    for tail in [&b[7..14], &b[14..]] {
        let mut x = b.clone();
        x.extend(tail);
        x[5] += tail.len() as u8;
        assert_eq!(decode(1, Some(1), &x), Err(Error::Duplicate))
    }
    assert_eq!(
        decode(1, Some(1), &[2, 1, 0, 34, 0, 7, 0, 2, 4, 0, 1, 0, 42, 0]),
        Err(Error::Remote(42))
    );
}
#[test]
fn indications() {
    assert_eq!(
        decode(1, None, &[4, 0, 0, 34, 0, 5, 0, 1, 2, 0, 2, 0]),
        Ok(Status::Wds(2))
    );
    assert_eq!(
        decode(3, None, &[4, 0, 0, 36, 0, 9, 0, 1, 6, 0, 1, 1, 1, 1, 1, 8]),
        Ok(Status::Nas {
            registration: 1,
            ps: 1
        })
    );
    let mut x = vec![4, 0, 0, 50, 0, 18, 0, 16, 15, 0];
    x.extend([0; 15]);
    x[18] = 1;
    x[19] = 1;
    assert_eq!(decode(11, None, &x), Ok(Status::Card(1)));
    x[24] = 1;
    assert!(decode(11, None, &x).is_err());
}
const GOOD: Gate = Gate {
    sim_ready: true,
    registered: true,
    packet_attached: true,
    service: true,
    safe: true,
};
const G: [Gate; 2] = [GOOD; 2];
const ON: Profile = Profile {
    auto: true,
    reconnect: true,
};
#[test]
fn defaults() {
    for reconnect in [false, true] {
        let mut p = Plan::new(Profile {
            auto: false,
            reconnect,
        });
        assert_eq!(p.tick(0, G), [None; 2]);
    }
    let mut p = Plan::default();
    p.manual(V6);
    let a = p.tick(0, G);
    assert!(a[0].is_none());
    assert!(p.finish(1, G, a[1].unwrap(), Temporary));
    assert_eq!(p.tick(100, G), [None; 2]);
}
#[test]
fn partial() {
    let mut p = Plan::new(ON);
    let a = p.tick(0, G);
    assert!(p.finish(0, G, a[0].unwrap(), Bearer));
    let mut t = a[1].unwrap();
    let mut now = 0;
    for i in 0..5 {
        assert!(p.finish(now, G, t, Temporary));
        if i < 4 {
            now += 5 << i;
            assert_eq!(p.tick(now - 1, G), [None; 2]);
            let next = p.tick(now, G);
            assert!(next[0].is_none());
            t = next[1].unwrap()
        }
    }
    assert!(p.blocked(V6) && p.bearer(V4));
    assert_eq!(p.tick(900, G), [None; 2]);
    p.manual(V6);
    assert!(p.tick(901, G)[1].is_some());
}
#[test]
fn boundaries() {
    let mut p = Plan::new(ON);
    let a = p.tick(0, G);
    assert!(!p.finish(30, G, a[0].unwrap(), Bearer));
    assert_eq!(p.tick(34, G), [None; 2]);
    let b = p.tick(35, G);
    assert!(!p.finish(35, G, a[0].unwrap(), Bearer));
    assert!(p.finish(35, G, b[0].unwrap(), Permanent));
    p.stop();
    assert_eq!(p.tick(70, G), [None; 2]);
    p.manual(V4);
    let c = p.tick(71, G);
    assert!(c[0].is_some() && c[1].is_none());
    assert_eq!(p.tick(70, G), [None; 2]);
    assert_eq!(Plan::new(ON).tick(u64::MAX, G), [None; 2]);
}
fn zone(at: u64, mc: i32) -> Option<Sample> {
    Some(Sample { at, mc })
}
fn beat(at: u64) -> Option<Heartbeat> {
    Some(Heartbeat {
        at,
        kernel_ok: true,
        userspace_ok: true,
        handoff: true,
    })
}
#[test]
fn cooling() {
    let mut g = Guard::default();
    for (n, at, mc, ok) in [
        (0, 0, 85000, false),
        (1, 1, 75000, false),
        (2, 1, 74000, false),
        (3, 3, 73000, false),
        (4, 4, 73000, true),
        (5, 5, 100000, false),
        (6, 6, 70000, false),
        (7, 7, 70000, false),
        (8, 8, 70000, false),
    ] {
        assert_eq!(g.check(n, [zone(at, mc); 2], beat(n)).permits_load(), ok)
    }
}
#[test]
fn sensors() {
    let mut g = Guard::default();
    assert!(!g.check(6, [zone(0, 50000); 2], beat(6)).permits_load());
    assert!(!g.check(7, [zone(7, 50000); 2], beat(3)).permits_load());
    assert_eq!(
        g.check(8, [None, zone(8, 110000)], None).heat,
        Level::Critical
    );
    let mut b = beat(9);
    b.as_mut().unwrap().kernel_ok = false;
    assert_eq!(g.check(9, [None; 2], b).watch, Watch::Fault);
    assert_eq!(g.check(10, [None; 2], beat(10)).watch, Watch::Fault);
}
fn book() -> Ledger {
    Ledger::new(
        Limits {
            capacity: 100,
            reserve: 20,
            ram: 8,
            cache: 4,
            bytes_per_hour: 30,
            ops_per_hour: 3,
            gap: 2,
        },
        50,
    )
    .unwrap()
}
fn token(x: Decision) -> Reservation {
    let Decision::Reserved(r) = x else { panic!() };
    r
}
#[test]
fn accounting() {
    let mut l = book();
    assert_eq!(l.plan(0, Config, 31, 50, true), Err(Reject::Space));
    let a = token(l.plan(0, Database, 20, 10, true).unwrap());
    assert_eq!(l.plan(1, Security, 1, 0, true), Err(Reject::Busy));
    l.settle(a, false).unwrap();
    assert_eq!(l.usage(), (50, 20, 1));
    assert_eq!(l.plan(1, Config, 1, 0, true), Err(Reject::TooSoon));
    assert_eq!(l.plan(2, Config, 11, 0, true), Err(Reject::Quota));
    let b = token(l.plan(3599, Package, 10, 4, true).unwrap());
    assert!(l.settle(a, true).is_err());
    l.settle(b, true).unwrap();
    assert_eq!(l.usage(), (56, 30, 2));
    assert_eq!(l.plan(3600, Security, 1, 0, true), Err(Reject::TooSoon));
    assert_eq!(l.usage(), (56, 0, 0));
    assert_eq!(l.plan(3599, Security, 1, 0, true), Err(Reject::Clock));
}
#[test]
fn isolation() {
    let mut l = book();
    for (c, n) in [(Log, 8), (Cache, 4)] {
        assert_eq!(l.plan(0, c, n, 0, false), Ok(Decision::Volatile));
        assert_eq!(l.plan(0, c, 1, 0, true), Err(Reject::Space));
        l.release(c, n).unwrap()
    }
    assert_eq!(l.usage(), (50, 0, 0));
    for i in 0..3 {
        let t = token(l.plan(2 * i, Config, 1, 0, true).unwrap());
        l.settle(t, false).unwrap()
    }
    assert_eq!(l.plan(6, Security, 1, 0, true), Err(Reject::Quota));
}
#[test]
fn combined() {
    for m in 0..512 {
        let bit = |i: u32| m & (1i32 << i) != 0;
        let mut s = Stream::new(1);
        s.observe(add()).unwrap();
        let t = s.issue().unwrap();
        if bit(0) {
            s.observe(Control::Bye(7)).unwrap()
        }
        let mut b = frame(1);
        if bit(1) {
            b.pop();
        }
        let known = s.complete(t, &b).is_ok();
        let mut guard = Guard::default();
        let z = zone(1, if bit(2) { 90000 } else { 50000 });
        let v = guard.check(
            1,
            [z, if bit(3) { None } else { z }],
            if bit(4) { None } else { beat(1) },
        );
        let gate = Gate {
            safe: v.permits_load(),
            service: known,
            registered: !bit(5),
            ..GOOD
        };
        let mut p = Plan::new(if bit(6) { ON } else { Profile::default() });
        let a = p.tick(0, G);
        let offered = p.tick(1, [gate; 2]);
        assert_eq!(offered, [None; 2]);
        for t in a.into_iter().flatten() {
            p.finish(1, [gate; 2], t, Bearer);
        }
        for f in [V4, V6] {
            assert_eq!(p.bearer(f), m & 127 == 64)
        }
        let mut l = book();
        if bit(7) {
            l.plan(0, Cache, 4, 0, false).unwrap();
        }
        assert_eq!(l.plan(1, Cache, 1, 0, true).is_err(), bit(7));
        assert_eq!(
            l.plan(1, Config, 2, 0, v.permits_load() && bit(8)).is_ok(),
            m & 284 == 256
        );
    }
}
