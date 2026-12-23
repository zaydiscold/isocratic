//! Unpacks LZMA2, which Chromeleon uses for some of its traces. Written from the description of the
//! format that comes with the public domain LZMA SDK.

const START: u16 = 1024;

struct Range<'a> {
    b: &'a [u8],
    at: usize,
    range: u32,
    code: u32,
}

impl<'a> Range<'a> {
    fn new(b: &'a [u8]) -> Option<Self> {
        let code = u32::from_be_bytes(b.get(1..5)?.try_into().ok()?);
        (b[0] == 0).then_some(Range { b, at: 5, range: u32::MAX, code })
    }
    fn fill(&mut self) -> Option<()> {
        if self.range < 1 << 24 {
            self.range <<= 8;
            self.code = self.code << 8 | *self.b.get(self.at)? as u32;
            self.at += 1;
        }
        Some(())
    }
    fn bit(&mut self, p: &mut u16) -> Option<usize> {
        self.fill()?;
        let bound = (self.range >> 11) * *p as u32;
        Some(if self.code < bound {
            self.range = bound;
            *p += (2048 - *p) >> 5;
            0
        } else {
            self.range -= bound;
            self.code -= bound;
            *p -= *p >> 5;
            1
        })
    }
    fn plain(&mut self, bits: usize) -> Option<usize> {
        let mut v = 0;
        for _ in 0..bits {
            self.fill()?;
            self.range >>= 1;
            let one = self.code >= self.range;
            if one {
                self.code -= self.range;
            }
            v = v << 1 | one as usize;
        }
        Some(v)
    }
    /// A number spread over a tree of bits, highest first.
    fn tree(&mut self, p: &mut [u16], bits: usize) -> Option<usize> {
        let mut m = 1;
        for _ in 0..bits {
            m = m << 1 | self.bit(&mut p[m])?;
        }
        Some(m - (1 << bits))
    }
    /// The same, lowest first.
    fn back(&mut self, p: &mut [u16], bits: usize) -> Option<usize> {
        let (mut m, mut v) = (1, 0);
        for i in 0..bits {
            let b = self.bit(&mut p[m])?;
            m = m << 1 | b;
            v |= b << i;
        }
        Some(v)
    }
}

struct Length {
    choice: [u16; 2],
    low: [[u16; 8]; 16],
    mid: [[u16; 8]; 16],
    high: [u16; 256],
}

impl Length {
    fn new() -> Self {
        Length { choice: [START; 2], low: [[START; 8]; 16], mid: [[START; 8]; 16], high: [START; 256] }
    }
    fn read(&mut self, r: &mut Range, place: usize) -> Option<usize> {
        Some(2 + if r.bit(&mut self.choice[0])? == 0 {
            r.tree(&mut self.low[place], 3)?
        } else if r.bit(&mut self.choice[1])? == 0 {
            8 + r.tree(&mut self.mid[place], 3)?
        } else {
            16 + r.tree(&mut self.high, 8)?
        })
    }
}

/// Everything the decoder has learned so far.
struct State {
    lc: usize,
    lp: usize,
    pb: usize,
    state: usize,
    last: [usize; 4],
    literal: Vec<[u16; 0x300]>,
    is_match: [[u16; 16]; 12],
    is_rep: [u16; 12],
    is_rep0: [u16; 12],
    is_rep1: [u16; 12],
    is_rep2: [u16; 12],
    is_long: [[u16; 16]; 12],
    slot: [[u16; 64]; 4],
    special: [[u16; 64]; 14],
    align: [u16; 16],
    length: Length,
    rep_length: Length,
}

impl State {
    fn new(props: u8) -> Option<Self> {
        let (lc, lp, pb) = (props % 9, props / 9 % 5, props / 45);
        if pb > 4 || lc + lp > 4 {
            return None;
        }
        Some(State {
            lc: lc.into(), lp: lp.into(), pb: pb.into(), state: 0, last: [0; 4], literal: vec![[START; 0x300]; 1 << (lc + lp)],
            is_match: [[START; 16]; 12], is_rep: [START; 12], is_rep0: [START; 12], is_rep1: [START; 12], is_rep2: [START; 12], is_long: [[START; 16]; 12],
            slot: [[START; 64]; 4], special: [[START; 64]; 14], align: [START; 16], length: Length::new(), rep_length: Length::new(),
        })
    }

    fn props(&self) -> u8 {
        (self.lc + 9 * self.lp + 45 * self.pb) as u8
    }

    /// Adds bytes to `out` until it holds `end` of them. `from` is where the dictionary starts.
    fn run(&mut self, r: &mut Range, out: &mut Vec<u8>, from: usize, end: usize) -> Option<()> {
        while out.len() < end {
            let place = (out.len() - from) & ((1 << self.pb) - 1);
            let s = self.state;
            if r.bit(&mut self.is_match[s][place])? == 0 {
                let before = if out.len() > from { out[out.len() - 1] as usize } else { 0 };
                let p = &mut self.literal[((out.len() - from) & ((1 << self.lp) - 1)) << self.lc | before >> (8 - self.lc)];
                let mut m = 1;
                if s >= 7 {
                    let mut beside = *out.get(out.len().checked_sub(self.last[0] + 1)?)? as usize;
                    while m < 0x100 {
                        let hint = beside >> 7 & 1;
                        beside <<= 1;
                        let b = r.bit(&mut p[(1 + hint) << 8 | m])?;
                        m = m << 1 | b;
                        if hint != b {
                            break;
                        }
                    }
                }
                while m < 0x100 {
                    m = m << 1 | r.bit(&mut p[m])?;
                }
                out.push(m as u8);
                self.state = match s { 0..=3 => 0, 4..=9 => s - 3, _ => s - 6 };
                continue;
            }
            let len;
            if r.bit(&mut self.is_rep[s])? == 0 {
                self.last = [0, self.last[0], self.last[1], self.last[2]];
                len = self.length.read(r, place)?;
                self.state = if s < 7 { 7 } else { 10 };
                let slot = r.tree(&mut self.slot[(len - 2).min(3)], 6)?;
                self.last[0] = if slot < 4 {
                    slot
                } else {
                    let bits = slot / 2 - 1;
                    let high = (2 | slot & 1) << bits;
                    high + if slot < 14 { r.back(&mut self.special[slot], bits)? } else { (r.plain(bits - 4)? << 4) + r.back(&mut self.align, 4)? }
                };
            } else {
                if r.bit(&mut self.is_rep0[s])? == 0 {
                    if r.bit(&mut self.is_long[s][place])? == 0 {
                        self.state = if s < 7 { 9 } else { 11 };
                        let b = *out.get(out.len().checked_sub(self.last[0] + 1).filter(|i| *i >= from)?)?;
                        out.push(b);
                        continue;
                    }
                } else {
                    let k = if r.bit(&mut self.is_rep1[s])? == 0 { 1 } else { 2 + r.bit(&mut self.is_rep2[s])? };
                    self.last[..=k].rotate_right(1);
                }
                len = self.rep_length.read(r, place)?;
                self.state = if s < 7 { 8 } else { 11 };
            }
            let back = out.len().checked_sub(self.last[0].checked_add(1)?).filter(|i| *i >= from)?;
            if out.len() + len > end {
                return None;
            }
            for i in back..back + len {
                out.push(out[i]);
            }
        }
        Some(())
    }
}

/// The unpacked bytes, which must come to exactly `size`. Nothing when the data is not sound.
pub fn unpack(b: &[u8], size: usize) -> Option<Vec<u8>> {
    let (mut out, mut at, mut from) = (vec![], 0, 0);
    let mut state: Option<State> = None;
    loop {
        let control = *b.get(at)?;
        let two = |i: usize| Some(u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]) as usize);
        match control {
            0 => return (out.len() == size).then_some(out),
            1 | 2 => {
                let n = two(at + 1)? + 1;
                if control == 1 {
                    from = out.len();
                }
                out.extend_from_slice(b.get(at + 3..at + 3 + n).filter(|_| out.len() + n <= size)?);
                at += 3 + n;
            }
            3..=127 => return None,
            _ => {
                let n = ((control as usize & 0x1F) << 16) + two(at + 1)? + 1;
                let packed = two(at + 3)? + 1;
                at += 5;
                let reset = control >> 5 & 3;
                if reset >= 2 {
                    state = Some(State::new(*b.get(at)?)?);
                    at += 1;
                } else if reset == 1 {
                    state = Some(State::new(state.as_ref()?.props())?);
                }
                if reset == 3 {
                    from = out.len();
                }
                let end = out.len().checked_add(n).filter(|e| *e <= size)?;
                state.as_mut()?.run(&mut Range::new(b.get(at..at + packed)?)?, &mut out, from, end)?;
                at += packed;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The squares of 0 to 2999, each taken modulo 977 and written one after the other, packed by liblzma.
    const PACKED: &[u8] = include_bytes!("../../tests/fixtures/words.lzma2");

    #[test]
    fn unpacks_what_xz_packed() {
        let want: Vec<u8> = (0..3000u32).flat_map(|i| (i * i % 977).to_string().into_bytes()).collect();
        assert_eq!(unpack(PACKED, want.len()).as_deref(), Some(&want[..]));
        assert!(unpack(PACKED, want.len() - 1).is_none() && unpack(PACKED, want.len() + 1).is_none());
    }

    #[test]
    fn broken_data_gives_nothing_and_does_not_panic() {
        for n in 0..PACKED.len() {
            assert!(unpack(&PACKED[..n], 8000).is_none());
            for flip in [1u8, 0x55, 0xFF] {
                let mut b = PACKED.to_vec();
                b[n] ^= flip;
                if let Some(v) = unpack(&b, 8000) {
                    assert_eq!(v.len(), 8000);
                }
            }
        }
    }
}
