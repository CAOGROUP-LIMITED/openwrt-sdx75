#![forbid(unsafe_code)]
//! Synthetic thresholds in millidegrees; no watchdog or thermal actuator.
#[derive(Debug, PartialEq, Eq, Copy, Clone)]
pub enum Level {
    Unknown,
    Normal,
    Hot,
    Critical,
}
#[derive(Debug, PartialEq, Eq, Copy, Clone)]
pub enum Watch {
    Unknown,
    Healthy,
    Fault,
}
#[derive(Debug, PartialEq, Eq, Copy, Clone)]
pub struct Verdict {
    pub heat: Level,
    pub watch: Watch,
}
impl Verdict {
    pub fn permits_load(self) -> bool {
        self.heat == Level::Normal && self.watch == Watch::Healthy
    }
}
#[derive(Clone, Copy)]
pub struct Sample {
    pub at: u64,
    pub mc: i32,
}
#[derive(Clone, Copy)]
pub struct Heartbeat {
    pub at: u64,
    pub kernel_ok: bool,
    pub userspace_ok: bool,
    pub handoff: bool,
}
#[derive(Default)]
pub struct Guard {
    last: u64,
    cool_at: Option<u64>,
    cool: u8,
    hot: bool,
    critical: bool,
    failed: bool,
}
impl Guard {
    /// Critical or watchdog fault requires external review (new guard).
    pub fn check(
        &mut self,
        now: u64,
        zones: [Option<Sample>; 2],
        beat: Option<Heartbeat>,
    ) -> Verdict {
        let mut valid = now >= self.last;
        self.failed |= !valid;
        self.last = now;
        let mut max = i32::MIN;
        let mut oldest = now;
        for s in zones {
            match s {
                Some(x)
                    if now.checked_sub(x.at).is_some_and(|d| d <= 5)
                        && (-40000..=150000).contains(&x.mc) =>
                {
                    max = max.max(x.mc);
                    oldest = oldest.min(x.at)
                }
                _ => valid = false,
            }
        }
        self.critical |= max >= 100000;
        self.hot |= max >= 85000;
        if !valid || max > 75000 {
            self.cool = 0;
            self.cool_at = None
        } else if self.cool_at.is_none_or(|a| oldest > a) {
            if self.cool_at.is_some_and(|a| oldest - a > 5) {
                self.cool = 0
            }
            self.cool_at = Some(oldest);
            self.cool = (self.cool + 1).min(3);
            if self.cool == 3 {
                self.hot = false
            }
        }
        let heat = if self.critical {
            Level::Critical
        } else if !valid {
            Level::Unknown
        } else if self.hot {
            Level::Hot
        } else {
            Level::Normal
        };
        let fresh = beat.is_some_and(|b| {
            self.failed |= !b.kernel_ok || !b.userspace_ok;
            b.handoff && now.checked_sub(b.at).is_some_and(|d| d <= 3)
        });
        let watch = if self.failed {
            Watch::Fault
        } else if fresh {
            Watch::Healthy
        } else {
            Watch::Unknown
        };
        Verdict { heat, watch }
    }
}
