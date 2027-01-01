#![forbid(unsafe_code)]
//! Virtual monotonic seconds. Offers are simulation tokens only.
#[derive(Default, Clone, Copy)]
pub struct Profile {
    pub auto: bool,
    pub reconnect: bool,
}
#[derive(Default, Clone, Copy)]
pub struct Gate {
    pub sim_ready: bool,
    pub registered: bool,
    pub packet_attached: bool,
    pub service: bool,
    pub safe: bool,
}
impl Gate {
    fn ready(self) -> bool {
        self.sim_ready && self.registered && self.packet_attached && self.service && self.safe
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    V4,
    V6,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    pub family: Family,
    id: u64,
    deadline: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Bearer,
    Temporary,
    Permanent,
}
#[derive(Default, Clone, Copy)]
struct Leg {
    fail: u8,
    due: u64,
    pending: Option<Offer>,
    since: Option<u64>,
    attempted: bool,
    manual: bool,
}
impl Leg {
    fn loss(&mut self, now: u64) {
        self.pending = None;
        self.since = None;
        self.fail = (self.fail + 1).min(5);
        self.due = now.saturating_add(5 << (self.fail - 1));
    }
}
#[derive(Default)]
pub struct Plan {
    profile: Profile,
    legs: [Leg; 2],
    seq: u64,
    last: u64,
    stopped: bool,
}
impl Plan {
    pub fn new(profile: Profile) -> Self {
        Self {
            profile,
            ..Self::default()
        }
    }
    pub fn stop(&mut self) {
        self.stopped = true;
        self.legs = Default::default()
    }
    pub fn manual(&mut self, f: Family) {
        if self.stopped {
            for l in &mut self.legs {
                l.fail = 5
            }
        }
        self.stopped = false;
        let l = &mut self.legs[f as usize];
        if l.pending.is_none() && l.since.is_none() {
            *l = Leg {
                manual: true,
                ..Leg::default()
            }
        }
    }
    pub fn bearer(&self, f: Family) -> bool {
        self.legs[f as usize].since.is_some()
    }
    pub fn blocked(&self, f: Family) -> bool {
        self.legs[f as usize].fail >= 5
    }
    fn advance(&mut self, now: u64, g: [Gate; 2]) -> bool {
        if now < self.last {
            self.stop();
            return false;
        }
        self.last = now;
        if self.stopped {
            return false;
        }
        for (l, gate) in self.legs.iter_mut().zip(g) {
            if l.since.is_some_and(|at| now - at >= 60) {
                l.fail = 0
            }
            if (!gate.ready() && (l.pending.is_some() || l.since.is_some()))
                || l.pending.is_some_and(|t| now >= t.deadline)
            {
                l.loss(now)
            }
        }
        true
    }
    pub fn tick(&mut self, now: u64, g: [Gate; 2]) -> [Option<Offer>; 2] {
        let mut out = [None; 2];
        if !self.advance(now, g) {
            return out;
        }
        for f in [Family::V4, Family::V6] {
            let i = f as usize;
            let l = &mut self.legs[i];
            if !g[i].ready()
                || l.fail >= 5
                || l.pending.is_some()
                || l.since.is_some()
                || now < l.due
            {
                continue;
            }
            if !l.manual
                && !(if l.attempted {
                    self.profile.reconnect
                } else {
                    self.profile.auto
                })
            {
                continue;
            }
            if let (Some(id), Some(deadline)) = (self.seq.checked_add(1), now.checked_add(30)) {
                self.seq = id;
                l.manual = false;
                l.attempted = true;
                l.pending = Some(Offer {
                    family: f,
                    id,
                    deadline,
                });
                out[i] = l.pending
            }
        }
        out
    }
    pub fn finish(&mut self, now: u64, g: [Gate; 2], t: Offer, r: Outcome) -> bool {
        if !self.advance(now, g) {
            return false;
        }
        let l = &mut self.legs[t.family as usize];
        if l.pending != Some(t) {
            return false;
        }
        l.pending = None;
        match r {
            Outcome::Bearer => l.since = Some(now),
            Outcome::Temporary => l.loss(now),
            Outcome::Permanent => l.fail = 5,
        }
        true
    }
}
