#![forbid(unsafe_code)]
//! Abstract byte accounting, not an I/O implementation. Fixed windows from epoch zero.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub capacity: u64,
    pub reserve: u64,
    pub ram: u64,
    pub cache: u64,
    pub bytes_per_hour: u64,
    pub ops_per_hour: u32,
    pub gap: u64,
}
#[derive(Debug, PartialEq, Eq, Copy, Clone)]
pub enum Class {
    Log,
    Cache,
    Config,
    Database,
    Security,
    Package,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Reject {
    Space,
    Quota,
    TooSoon,
    Busy,
    Clock,
    Invalid,
    Disabled,
    Stale,
}
use Reject::*;
#[derive(Debug, PartialEq, Eq, Copy, Clone)]
pub struct Reservation {
    id: u64,
    after: u64,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    Volatile,
    Reserved(Reservation),
}
pub struct Ledger {
    limits: Limits,
    used: u64,
    ram: [u64; 2],
    bytes: u64,
    ops: u32,
    now: u64,
    last: Option<u64>,
    seq: u64,
    pending: Option<Reservation>,
}
impl Ledger {
    pub fn new(limits: Limits, used: u64) -> Result<Self, Reject> {
        if limits
            .capacity
            .checked_sub(limits.reserve)
            .is_none_or(|c| used > c)
        {
            return Err(Space);
        }
        Ok(Self {
            limits,
            used,
            ram: [0; 2],
            bytes: 0,
            ops: 0,
            now: 0,
            last: None,
            seq: 0,
            pending: None,
        })
    }
    pub fn usage(&self) -> (u64, u64, u32) {
        (self.used, self.bytes, self.ops)
    }
    pub fn release(&mut self, c: Class, n: u64) -> Result<(), Reject> {
        let i = match c {
            Class::Log => 0,
            Class::Cache => 1,
            _ => return Err(Invalid),
        };
        self.ram[i] = self.ram[i].checked_sub(n).ok_or(Invalid)?;
        Ok(())
    }
    /// `old` is verified replaceable live data. New and old must fit simultaneously.
    pub fn plan(
        &mut self,
        now: u64,
        c: Class,
        n: u64,
        old: u64,
        allow: bool,
    ) -> Result<Decision, Reject> {
        if now < self.now {
            return Err(Clock);
        }
        if now / 3600 != self.now / 3600 {
            self.bytes = 0;
            self.ops = 0
        }
        self.now = now;
        if n == 0 {
            return Err(Invalid);
        }
        let l = self.limits;
        if matches!(c, Class::Log | Class::Cache) {
            if old != 0 {
                return Err(Invalid);
            }
            let i = usize::from(c == Class::Cache);
            let cap = [l.ram, l.cache][i];
            if n > cap - self.ram[i] {
                return Err(Space);
            }
            self.ram[i] += n;
            return Ok(Decision::Volatile);
        }
        if !allow {
            return Err(Disabled);
        }
        if self.pending.is_some() {
            return Err(Busy);
        }
        if old > self.used {
            return Err(Invalid);
        }
        if self.last.is_some_and(|at| now - at < l.gap) {
            return Err(TooSoon);
        }
        if n > l.capacity - l.reserve - self.used {
            return Err(Space);
        }
        if self.ops >= l.ops_per_hour || n > l.bytes_per_hour - self.bytes {
            return Err(Quota);
        }
        self.seq = self.seq.checked_add(1).ok_or(Invalid)?;
        let r = Reservation {
            id: self.seq,
            after: self.used + n - old,
        };
        self.pending = Some(r);
        self.last = Some(now);
        self.bytes += n;
        self.ops += 1;
        Ok(Decision::Reserved(r))
    }
    /// Aborts still spend wear budget. Only acknowledge after external verification.
    pub fn settle(&mut self, r: Reservation, verified: bool) -> Result<(), Reject> {
        if self.pending != Some(r) {
            return Err(Stale);
        }
        self.pending = None;
        if verified {
            self.used = r.after
        }
        Ok(())
    }
}
