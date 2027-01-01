// Deterministic SMMU planner. Never infer a live domain from an unused DT node.
use std::collections::BTreeMap;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Unknown,
    Identity,
    Shared,
    Translate,
}
#[derive(Default)]
pub struct Table {
    pub pages: BTreeMap<(u8, u64), (u64, u32)>,
    pub journal: Vec<(u8, u64)>,
}
impl Table {
    pub fn rollback(&mut self, n: usize) {
        while self.journal.len() > n {
            let k = self.journal.pop().unwrap();
            let v = self.pages.get_mut(&k).unwrap();
            v.1 -= 1;
            if v.1 == 0 {
                self.pages.remove(&k);
            }
        }
    }
    pub fn map(
        &mut self,
        mode: Mode,
        domain: u8,
        va: u64,
        pa: u64,
        len: u64,
        shared: Option<u64>,
        fail: usize,
    ) -> Result<(), ()> {
        if domain > 1
            || va == 0
            || pa == 0
            || len == 0
            || len > 1 << 20
            || va % 4096 != pa % 4096
            || va.checked_add(len).ok_or(())? > 1 << 40
            || pa.checked_add(len).ok_or(())? > 1 << 40
        {
            return Err(());
        }
        match mode {
            Mode::Unknown => return Err(()),
            Mode::Identity if pa != va => return Err(()),
            Mode::Shared if shared != Some(pa) || len + va % 4096 > 4096 => return Err(()),
            _ => {}
        }
        let start = self.journal.len();
        for i in 0..(len + va % 4096).div_ceil(4096) {
            let k = (domain, va / 4096 + i);
            let p = pa / 4096 + i;
            if self.journal.len() == fail
                || self
                    .pages
                    .get(&k)
                    .is_some_and(|x| x.0 != p || x.1 == u32::MAX)
            {
                self.rollback(start);
                return Err(());
            }
            self.pages.entry(k).or_insert((p, 0)).1 += 1;
            self.journal.push(k);
        }
        Ok(())
    }
}
