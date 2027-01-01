// No ownership handoff until software path and DMA fencing are confirmed.
#[derive(Debug, PartialEq)]
enum State {
    Ordinary,
    Quarantined,
    Pending,
}
fn fallback(owned: u8, mut stop: impl FnMut(u8) -> bool, ordinary_up: bool) -> State {
    for bit in (0..8).rev() {
        if owned & (1 << bit) != 0 && !stop(bit) {
            return State::Quarantined;
        }
    }
    if ordinary_up {
        State::Ordinary
    } else {
        State::Pending
    }
}
fn main() {
    let mut n = 0;
    let mut q = 0;
    for owned in 0..=255u8 {
        for fail in 0..=255u8 {
            for up in [false, true] {
                let mut seen = 8;
                let got = fallback(
                    owned,
                    |bit| {
                        assert!(bit < seen);
                        seen = bit;
                        fail & (1 << bit) == 0
                    },
                    up,
                );
                let want = if owned & fail != 0 {
                    q += 1;
                    State::Quarantined
                } else if up {
                    State::Ordinary
                } else {
                    State::Pending
                };
                assert_eq!(got, want);
                n += 1;
            }
        }
    }
    println!("FALLBACK_MODEL_OK cases={n} quarantine={q}");
}
