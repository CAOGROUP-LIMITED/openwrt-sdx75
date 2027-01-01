#[path = "../stage49h/channel.rs"]
mod channel;
#[path = "../stage49i/dma.rs"]
mod dma;
#[path = "../stage49j/event.rs"]
mod event;
use channel::*;
use dma::*;
use event::*;
fn req(tx: u32) -> Request {
    Request {
        bar: 0x120000000,
        bar_len: 0x4000,
        ring: 0x140000000 + tx as u64 * 0x100000,
        first: 0x248000000 + tx as u64 * 0x1000000,
        slots: if tx == 1 { 4096 } else { 1023 },
        size: 2048,
        queue: 0,
        tx,
        event: tx + 3,
        mode: 0,
    }
}
fn main() {
    let mut valid = 0;
    let mut bad = 0;
    let mut signals = 0;
    for tx in 0..2 {
        for q in 0..=255 {
            for ev in [0, 1, 31, 255, 256] {
                let r = Request {
                    queue: q,
                    event: ev,
                    ..req(tx)
                };
                let p = encode(r);
                assert_eq!(p.is_some(), ev < 256 && q < if tx == 1 { 2 } else { 16 });
                if let Some(p) = p {
                    valid += 1;
                    assert_eq!(p.scratch[1] >> 9 & 31, if tx == 1 { 16 + 2 * q } else { q });
                    assert_eq!(p.scratch[1] >> 14 & 15, 11);
                    assert_eq!(p.scratch[1] >> 24, 2);
                    assert_eq!(p.scratch[1] & 511, 257);
                    assert!(events(&p, true).is_none());
                    let bus = events(&p, false).unwrap();
                    assert_eq!(bus.len(), 1 + tx as usize);
                    if tx == 1 {
                        assert_eq!(bus[0], (0x18020 + 26 * 128 - 0x4000, 0xfdb));
                    }
                    assert_eq!(
                        *bus.last().unwrap(),
                        (
                            0x28800 + 8 * ev as u64 - 0x4000,
                            r.ring as u32 + 32 * (r.slots + 1)
                        )
                    );
                    signals += bus.len();
                } else {
                    bad += 1;
                }
            }
        }
    }
    let r = req(1);
    for x in [
        Request { mode: 1, ..r },
        Request {
            ring: 0xffffffe0,
            ..r
        },
        Request {
            bar_len: 0x2800,
            ..r
        },
        Request {
            first: 1 << 40,
            ..r
        },
        Request { size: 1024, ..r },
        Request { slots: 0, ..r },
    ] {
        assert!(encode(x).is_none());
        bad += 1;
    }
    println!("49H RTK plans={valid} rejected={bad}");
    let mut t = Table::default();
    let no = usize::MAX;
    for d in 0..2 {
        for m in [Mode::Unknown, Mode::Translate, Mode::Shared, Mode::Identity] {
            for pa in [4096, 8192] {
                for s in [None, Some(4096), Some(8192)] {
                    let ok = match m {
                        Mode::Unknown => false,
                        Mode::Translate => true,
                        Mode::Shared => s == Some(pa),
                        Mode::Identity => pa == 4096,
                    };
                    assert_eq!(t.map(m, d, 4096, pa, 2048, s, no).is_ok(), ok);
                    t.rollback(0);
                }
            }
        }
    }
    for cut in 0..32 {
        assert!(t
            .map(Mode::Translate, 0, r.ring, 0x100000, 32 * 4096, None, cut)
            .is_err());
        assert!(t.pages.is_empty());
    }
    t.map(Mode::Translate, 1, 4096, 8192, 2048, None, no)
        .unwrap();
    t.map(Mode::Translate, 1, 6144, 10240, 2048, None, no)
        .unwrap();
    assert_eq!(t.pages.len(), 1);
    assert!(t
        .map(Mode::Translate, 1, 4096, 12288, 2048, None, no)
        .is_err());
    t.rollback(1);
    assert_eq!(t.pages.len(), 1);
    t.rollback(0);
    println!("49I domain_cases=48 map_cuts=32 shared_page_and_conflict=OK");
    println!("49J simulated_events={signals} legacy_uc_rejected={valid}");
    let mut frames = 0;
    let mut cuts = 0;
    for tx in 0..2 {
        let r = req(tx);
        let p = encode(r).unwrap();
        let ringpages = (r.slots * 32).div_ceil(4096) as usize;
        for cut in [
            0,
            ringpages - 1,
            ringpages,
            ringpages + 1,
            ringpages + r.slots as usize - 1,
            no,
        ] {
            let go = (|| -> Result<(), ()> {
                t.map(
                    Mode::Translate,
                    0,
                    r.ring,
                    0x100000,
                    r.slots as u64 * 32,
                    None,
                    cut,
                )?;
                for i in 0..r.slots as u64 {
                    t.map(
                        Mode::Translate,
                        1,
                        r.first + 2048 * i,
                        0x800000 + 2048 * i,
                        2048,
                        None,
                        cut,
                    )?;
                }
                Ok(())
            })();
            assert_eq!(go.is_ok(), cut == no);
            if go.is_ok() {
                let mut mem = vec![[0u8; 64]; r.slots as usize];
                for pass in 0..3u32 {
                    for i in 0..r.slots {
                        let va = r.first + i as u64 * 2048;
                        let pa = t.pages[&(1, va / 4096)].0 * 4096 + va % 4096;
                        let j = ((pa - 0x800000) / 2048) as usize;
                        let mut data = [0u8; 64];
                        data[..4].copy_from_slice(&(pass * r.slots + i).to_le_bytes());
                        data[4] = tx as u8;
                        mem[j] = data;
                        assert_eq!(mem[i as usize], data);
                        frames += 1;
                    }
                    assert!(events(&p, false).is_some());
                }
            } else {
                cuts += 1;
            }
            t.rollback(0);
            assert!(t.pages.is_empty() && t.journal.is_empty());
        }
    }
    println!(
        "49K synthetic_records={frames} injected_failures={cuts} mappings_left={} hardware=HOLD",
        t.pages.len()
    );
}
