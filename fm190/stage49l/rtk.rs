#![no_std]
#[path = "../stage49h/channel.rs"]
mod channel;
use channel::*;
// ABI shim: receive an immutable request, publish only a complete pair of contexts.
#[no_mangle]
pub unsafe extern "C" fn fm_plan(r: *const Request, out: *mut Plan) -> i32 {
    if r.is_null() || out.is_null() {
        return -22;
    }
    match encode(*r) {
        Some(p) => {
            *out = p;
            0
        }
        None => -22,
    }
}
// Construct a bounded list of context words, not a permission to write MMIO.
#[repr(C)]
pub struct Word {
    off: u32,
    val: u32,
}
#[no_mangle]
pub unsafe extern "C" fn fm_words(r: *const Request, out: *mut Word, cap: usize) -> i32 {
    if r.is_null() || out.is_null() || cap < 16 {
        return -22;
    }
    let x = *r;
    let Some(p) = encode(x) else { return -22 };
    let c = 0x14000 + p.channel * 128;
    let e = 0x1c000 + x.event * 128;
    for i in 0..4 {
        let off = i as u32 * 4;
        *out.add(i) = Word {
            off: e + off,
            val: p.ev[i],
        };
        *out.add(4 + i) = Word {
            off: c + off,
            val: p.ctx[i],
        };
        *out.add(8 + i) = Word {
            off: c + 0x4c + off,
            val: p.scratch[i],
        };
    }
    *out.add(12) = Word {
        off: e + 32,
        val: p.moderation,
    };
    let mut n = 13;
    if x.tx == 1 {
        *out.add(n) = Word {
            off: c + 32,
            val: 0xfdb,
        };
        n += 1;
    }
    *out.add(n) = Word {
        off: 0x24800 + x.event * 8,
        val: p.ev[2] + p.ev[1] + 32,
    };
    (n + 1) as i32
}
