#![forbid(unsafe_code)]
//! QRTR control datagram and service QMI payloads; no transport.
#[derive(Debug, PartialEq, Eq, Copy, Clone)]
pub struct Peer {
    pub node: u32,
    pub port: u32,
}
#[derive(Debug, PartialEq, Eq, Copy, Clone)]
pub enum Control {
    Add(Peer),
    Remove(Peer),
    Bye(u32),
    End,
}
#[derive(Debug, PartialEq, Eq, Copy, Clone)]
pub enum Error {
    Header,
    Service,
    Malformed,
    Duplicate,
    Missing,
    Remote(u16),
    Stale,
    Busy,
    Exhausted,
}
use Error::*;
pub fn control(b: &[u8], service: u32, instance: u32) -> Result<Control, Error> {
    if b.len() != 20 {
        return Err(Header);
    }
    let mut words = b
        .chunks_exact(4)
        .map(|x| u32::from_le_bytes(x.try_into().unwrap()));
    let [cmd, s, i, node, port] = [(); 5].map(|_| words.next().unwrap());
    if cmd == 3 {
        return Ok(Control::Bye(s));
    }
    if cmd == 4 && [s, i, node, port] == [0; 4] {
        return Ok(Control::End);
    }
    if !matches!(cmd, 4 | 5) || port == 0 || port >= 0xfffffffe || node == u32::MAX {
        return Err(Header);
    }
    if s != service || !matches!((i & 255, i >> 8), (1, 0)) && !(i & 255 == 2 && i >> 8 == instance)
    {
        return Err(Service);
    }
    let p = Peer { node, port };
    Ok(if cmd == 4 {
        Control::Add(p)
    } else {
        Control::Remove(p)
    })
}
#[derive(Debug, PartialEq, Eq, Copy, Clone)]
pub enum Status {
    Wds(u8),
    Nas { registration: u8, ps: u8 },
    Card(u8),
}
fn le(b: &[u8]) -> usize {
    u16::from_le_bytes([b[0], b[1]]) as usize
}
/// None means indication. Status values are raw, not IP reachability.
pub fn decode(service: u32, tx: Option<u16>, b: &[u8]) -> Result<Status, Error> {
    let msg = match (service, tx.is_some()) {
        (1, _) => 0x22,
        (3, _) => 0x24,
        (11, true) => 0x2f,
        (11, false) => 0x32,
        _ => return Err(Service),
    };
    if b.len() < 7
        || le(&b[5..]) + 7 != b.len()
        || le(&b[3..]) != msg
        || match tx {
            Some(t) => t == 0 || b[0] != 2 || le(&b[1..]) != t as usize,
            None => b[0] != 4 || le(&b[1..]) != 0,
        }
    {
        return Err(Header);
    }
    let mut rest = &b[7..];
    let mut result = None;
    let mut status = None;
    while !rest.is_empty() {
        if rest.len() < 3 {
            return Err(Malformed);
        }
        let n = le(&rest[1..]);
        let tag = rest[0];
        let v = rest.get(3..3 + n).ok_or(Malformed)?;
        rest = &rest[3 + n..];
        if tag == 2 {
            if result.is_some() {
                return Err(Duplicate);
            }
            if tx.is_none() || n != 4 {
                return Err(Malformed);
            }
            result = Some((le(v), le(&v[2..]) as u16));
        } else if tag == if service == 11 { 16 } else { 1 } {
            if status.is_some() {
                return Err(Duplicate);
            }
            status = Some(match service {
                1 if (if tx.is_some() {
                    n == 1
                } else {
                    n == 2 && v[1] <= 1
                }) && (1..=4).contains(&v[0]) =>
                {
                    Status::Wds(v[0])
                }
                3 if n >= 5 && n == 5 + v[4] as usize => Status::Nas {
                    registration: v[0],
                    ps: v[2],
                },
                11 if n >= 15 && v[8] == 1 && v[14] <= 8 => {
                    let mut at = 15;
                    for _ in 0..v[14] {
                        let aid = *v.get(at + 6).ok_or(Malformed)? as usize;
                        if aid > 32 {
                            return Err(Malformed);
                        }
                        at += 14 + aid;
                    }
                    if at != n {
                        return Err(Malformed);
                    }
                    Status::Card(v[9])
                }
                _ => return Err(Malformed),
            })
        }
    }
    if tx.is_some() {
        match result.ok_or(Missing)? {
            (0, 0) => (),
            (1, e) if e != 0 => return Err(Remote(e)),
            _ => return Err(Malformed),
        }
    }
    status.ok_or(Missing)
}
#[derive(Debug, PartialEq, Eq, Copy, Clone)]
pub struct Ticket {
    pub peer: Peer,
    pub generation: u64,
    pub tx: u16,
}
#[derive(Default)]
pub struct Stream {
    service: u32,
    peer: Option<Peer>,
    generation: u64,
    last: u16,
    pending: Option<Ticket>,
    cached: Option<Status>,
}
impl Stream {
    pub fn new(service: u32) -> Self {
        Self {
            service,
            ..Self::default()
        }
    }
    pub fn observe(&mut self, c: Control) -> Result<(), Error> {
        let next = match c {
            Control::Add(p) => Some(p),
            Control::Remove(p) if self.peer == Some(p) => None,
            Control::Bye(n) if self.peer.is_some_and(|p| p.node == n) => None,
            _ => return Ok(()),
        };
        if self.peer != next {
            *self = Self {
                service: self.service,
                generation: self.generation,
                ..Self::default()
            };
            self.generation = self.generation.checked_add(1).ok_or(Exhausted)?;
            self.peer = next
        }
        Ok(())
    }
    pub fn cached(&self) -> Option<Status> {
        self.cached
    }
    pub fn issue(&mut self) -> Result<Ticket, Error> {
        if self.pending.is_some() {
            return Err(Busy);
        }
        let peer = self.peer.ok_or(Stale)?;
        if self.last == u16::MAX {
            self.cached = None;
            self.generation = self.generation.checked_add(1).ok_or(Exhausted)?;
            self.last = 0
        }
        self.last += 1;
        let t = Ticket {
            peer,
            generation: self.generation,
            tx: self.last,
        };
        self.pending = Some(t);
        Ok(t)
    }
    pub fn complete(&mut self, t: Ticket, b: &[u8]) -> Result<Status, Error> {
        if self.pending != Some(t) {
            return Err(Stale);
        }
        self.pending = None;
        self.cached = None;
        let s = decode(self.service, Some(t.tx), b)?;
        self.cached = Some(s);
        Ok(s)
    }
    pub fn expire(&mut self) {
        self.pending = None;
        self.cached = None
    }
}
