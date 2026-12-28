//! What Windows writes down about its night light: whether it is on, and since when. The format is Bond CompactBinary in an
//! envelope with a time; nobody describes it officially. How it is built was learned from the notes of
//! <https://github.com/kvnxiao/win-nightlight-cli> (MIT). Anything that looks different from what is known is left alone.

const HEAD: [u8; 4] = [0x43, 0x42, 1, 0];
/// The outer struct, and its first field, which says nothing.
const OUTER: [u8; 5] = [0x0A, 2, 1, 0, 0x2A];
/// The parts of the state: that it is on, that somebody has switched it by hand, when that was, that it cannot be used.
const ON: [u8; 2] = [0x10, 0];
const BY_HAND: [u8; 3] = [0xD0, 0x0A, 2];
const SINCE: [u8; 2] = [0xC6, 0x14];
const USELESS: [u8; 3] = [0xC2, 0x1E, 0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Night {
    pub on: bool,
    /// Windows says that it cannot be used on this computer.
    pub useless: bool,
    by_hand: bool,
    /// When it was switched last, as a file time.
    since: Option<u64>,
    /// When this was written, in seconds since 1970. What is not newer than the last one is not looked at by Windows.
    pub written: u64,
}

struct Bytes<'a>(&'a [u8]);
impl Bytes<'_> {
    fn skip(&mut self, what: &[u8]) -> bool {
        let there = self.0.strip_prefix(what);
        self.0 = there.unwrap_or(self.0);
        there.is_some()
    }
    /// Seven bits at a time, the lowest first.
    fn number(&mut self) -> Option<u64> {
        let mut v = 0u64;
        for i in 0..10 {
            let (b, rest) = self.0.split_first()?;
            self.0 = rest;
            v |= ((b & 0x7F) as u64).checked_shl(7 * i)?;
            if b & 0x80 == 0 {
                return Some(v);
            }
        }
        None
    }
}
fn number(out: &mut Vec<u8>, mut v: u64) {
    while v > 0x7F {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

impl Night {
    pub fn read(data: &[u8]) -> Option<Night> {
        let mut b = Bytes(data);
        if !(b.skip(&HEAD) && b.skip(&OUTER) && b.skip(&[6])) {
            return None;
        }
        let written = b.number()?;
        if !b.skip(&[0x2A, 0x2B, 0x0E]) {
            return None;
        }
        let n = b.number()? as usize;
        let (state, rest) = b.0.split_at_checked(n)?;
        let mut s = Bytes(state);
        if rest != [0, 0, 0] || !s.skip(&HEAD) {
            return None;
        }
        let (on, by_hand) = (s.skip(&ON), s.skip(&BY_HAND));
        let since = if s.skip(&SINCE) { Some(s.number()?) } else { None };
        let useless = s.skip(&USELESS);
        (s.0 == [0]).then_some(Night { on, useless, by_hand, since, written })
    }
    pub fn bytes(&self) -> Vec<u8> {
        let mut s = HEAD.to_vec();
        if self.on {
            s.extend(ON);
        }
        if self.by_hand {
            s.extend(BY_HAND);
        }
        if let Some(t) = self.since {
            s.extend(SINCE);
            number(&mut s, t);
        }
        if self.useless {
            s.extend(USELESS);
        }
        s.push(0);
        let mut out = [&HEAD[..], &OUTER, &[6]].concat();
        number(&mut out, self.written);
        out.extend([0x2A, 0x2B, 0x0E]);
        number(&mut out, s.len() as u64);
        out.extend(s);
        out.extend([0, 0, 0]);
        out
    }
    /// Switched by hand at `now`, in seconds since 1970, and written after `last`, which we wrote ourselves.
    pub fn switched(self, on: bool, now: u64, last: u64) -> Night {
        Night { on, by_hand: true, since: Some((now + 11_644_473_600) * 10_000_000), written: now.max(self.written + 2).max(last + 2), ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hex(s: &str) -> Vec<u8> {
        let s: String = s.split_whitespace().collect();
        (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
    }
    // As Windows 11 has written them.
    const OFF: &str = "43420100 0A020100 2A 068995FCBE06 2A 2B0E13 43420100 D00A02 C614A9F6E2D3EFEAE6ED01 00 00 00 00";
    const LIT: &str = "43420100 0A020100 2A 068995FCBE06 2A 2B0E15 43420100 1000 D00A02 C614A9F6E2D3EFEAE6ED01 00 00 00 00";
    const BY_TIME: &str = "43420100 0A020100 2A 068995FCBE06 2A 2B0E12 43420100 1000 C614A9F6E2D3EFEAE6ED01 00 00 00 00";
    const BROKEN: &str = "43420100 0A020100 2A 068995FCBE06 2A 2B0E16 43420100 D00A02 C614A9F6E2D3EFEAE6ED01 C21E00 00 00 00 00";
    #[test]
    fn reads_what_windows_writes_and_writes_the_same() {
        for (s, on, by_hand, useless) in [(OFF, false, true, false), (LIT, true, true, false), (BY_TIME, true, false, false), (BROKEN, false, true, true)] {
            let n = Night::read(&hex(s)).unwrap();
            assert_eq!((n.on, n.by_hand, n.useless, n.written), (on, by_hand, useless, 1_742_670_473));
            assert_eq!(n.bytes(), hex(s));
        }
    }
    #[test]
    fn switching_is_always_newer() {
        let off = Night::read(&hex(OFF)).unwrap();
        let on = off.switched(true, 1_800_000_000, 0);
        assert_eq!((on.on, on.written, on.since), (true, 1_800_000_000, Some(134_444_736_000_000_000)));
        assert_eq!(Night::read(&on.bytes()), Some(on));
        // Twice in the same second, or with a clock that is behind.
        assert_eq!(on.switched(false, 1_800_000_000, 1_800_000_000).written, 1_800_000_002);
        assert_eq!(on.switched(false, 5, 1_800_000_009).written, 1_800_000_011);
    }
    #[test]
    fn anything_else_is_left_alone() {
        let good = hex(LIT);
        for n in 0..good.len() {
            assert_eq!(Night::read(&good[..n]), None);
        }
        assert_eq!(Night::read(&[&good[..], &[0]].concat()), None);
        // Something new between the parts that are known.
        assert_eq!(Night::read(&hex("43420100 0A020100 2A 068995FCBE06 2A 2B0E15 43420100 A201 D00A02 C614A9F6E2D3EFEAE6ED01 00 00 00 00")), None);
        for i in 0..good.len() {
            for v in [0, 1, 0x7F, 0x80, 0xFF] {
                let mut b = good.clone();
                b[i] = v;
                let _ = Night::read(&b);
            }
        }
    }
}
