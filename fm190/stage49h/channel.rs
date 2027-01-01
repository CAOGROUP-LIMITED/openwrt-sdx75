// Only plan RTK8125B, standard IPA 6 endpoint table. No device I/O.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Request {
    pub bar: u64,
    pub bar_len: u64,
    pub ring: u64,
    pub first: u64,
    pub slots: u32,
    pub size: u32,
    pub queue: u32,
    pub tx: u32,
    pub event: u32,
    pub mode: u32,
}
#[derive(Clone, Copy, Default, Debug, PartialEq)]
#[repr(C)]
pub struct Plan {
    pub ep: u32,
    pub channel: u32,
    pub ctx: [u32; 4],
    pub ev: [u32; 4],
    pub scratch: [u32; 4],
    pub moderation: u32,
    pub threshold: u32,
    pub target: u64,
}
pub fn encode(r: Request) -> Option<Plan> {
    if r.tx > 1
        || r.mode != 0
        || r.event > 255
        || !(2..=4096).contains(&r.slots)
        || !matches!(r.size, 2048 | 4096)
    {
        return None;
    }
    let tx = r.tx == 1;
    let q = match (tx, r.queue) {
        (true, 0) => 16,
        (true, 1) => 18,
        (false, 0..=15) => r.queue,
        _ => return None,
    };
    let len = r.slots * 32;
    let off = if tx { 0x2800 + 4 * r.queue as u64 } else { 0 };
    if r.bar == 0
        || r.bar % 4096 != 0
        || r.bar_len < off + 4
        || r.bar.checked_add(r.bar_len)? > 1 << 40
        || r.first == 0
        || r.first % r.size as u64 != 0
        || r.first >= 1 << 40
        || r.ring == 0
        || r.ring % 32 != 0
        || r.ring.checked_add(len as u64 + 32)? > 1 << 40
        || (r.ring as u32).checked_add(len + 32).is_none()
    {
        return None;
    }
    let bar = r.bar | (1 << 40);
    let (ep, channel) = if tx { (33, 26) } else { (8, 17) };
    let ctl = 32 << 24 | 12; // 32-byte element, RTK not GPI or RTK3; MSI is zero.
    let lo = r.ring as u32;
    let hi = (r.ring >> 32) as u32;
    Some(Plan {
        ep,
        channel,
        ctx: [ctl | ((1 - r.tx) << 7), len | r.event << 24, lo, hi],
        ev: [ctl, len, lo, hi],
        scratch: [
            bar as u32,
            (bar >> 32) as u32 | q << 9 | r.size.ilog2() << 14 | ((r.first >> 32) as u32) << 24,
            r.first as u32,
            0,
        ],
        moderation: if tx { 128 << 16 | 32 } else { 0 },
        threshold: 3,
        target: bar + off,
    })
}
