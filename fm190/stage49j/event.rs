// IPA 6 RTK only. These are records for an in-memory bus, never MMIO.
use crate::channel::Plan;
pub fn events(p: &Plan, legacy_uc: bool) -> Option<Vec<(u64, u32)>> {
    if legacy_uc
        || p.ev[0] != 0x2000000c
        || p.ctx[1] & 0xffffff != p.ev[1]
        || p.ctx[2..] != p.ev[2..]
        || p.ev[1] == 0
        || p.ev[1] % 32 != 0
    {
        return None;
    }
    let mut log = vec![];
    match (p.ep, p.channel, p.ctx[0]) {
        (8, 17, 0x2000008c) => {}
        (33, 26, 0x2000000c) => log.push((0x14020 + 128 * p.channel as u64, 0xfdb)),
        _ => return None,
    }
    log.push((
        0x24800 + 8 * (p.ctx[1] >> 24) as u64,
        p.ev[2].checked_add(p.ev[1])?.checked_add(32)?,
    ));
    Some(log)
}
