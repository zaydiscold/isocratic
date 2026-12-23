//! Zip archives, as far as instrument software uses them: stored and deflated members, the 64-bit
//! size fields, and archives with rubbish after their end.
use super::{le, ReadError};

/// The most one member may unpack to. Real traces are far smaller, a zip bomb is not.
const LIMIT: usize = 256 << 20;

pub struct Part<'a> {
    pub name: String,
    packed: &'a [u8],
    method: usize,
    check: u32,
    locked: bool,
}

pub struct Zip<'a> {
    pub parts: Vec<Part<'a>>,
}

impl Part<'_> {
    /// Without its folders.
    pub fn base(&self) -> &str {
        self.name.rsplit(['/', '\\']).next().unwrap_or("")
    }
    pub fn ends(&self, end: &str) -> bool {
        self.name.len() >= end.len() && self.name.as_bytes()[self.name.len() - end.len()..].eq_ignore_ascii_case(end.as_bytes())
    }
    /// The member itself. `room` is how many bytes one file may still unpack to, over all members.
    pub fn unpack(&self, room: &mut usize) -> Result<Vec<u8>, ReadError> {
        if self.locked {
            return Err(ReadError::NotThisFormat(format!("{} is locked with a password", self.base())));
        }
        let most = LIMIT.min(*room);
        let out = match self.method {
            0 if self.packed.len() <= most => self.packed.to_vec(),
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(self.packed, most).map_err(|e| ReadError::Damaged(format!("{} {}", self.base(), if e.status == miniz_oxide::inflate::TINFLStatus::HasMoreOutput { "is larger than any trace" } else { "does not unpack" })))?,
            0 => return Err(ReadError::Damaged(format!("{} is larger than any trace", self.base()))),
            n => return Err(ReadError::NotThisFormat(format!("{} is packed in a way this version cannot unpack (method {n})", self.base()))),
        };
        if crc(&out) != self.check {
            return Err(ReadError::Damaged(format!("{} does not match its checksum", self.base())));
        }
        *room -= out.len();
        Ok(out)
    }
}

/// The checksum zip keeps of every member.
fn crc(b: &[u8]) -> u32 {
    let table: [u32; 256] = std::array::from_fn(|i| (0..8).fold(i as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }));
    !b.iter().fold(!0, |c, v| c >> 8 ^ table[(c as u8 ^ v) as usize])
}

impl<'a> Zip<'a> {
    pub fn read(b: &'a [u8]) -> Result<Self, ReadError> {
        list(b).map(|parts| Zip { parts }).ok_or_else(|| ReadError::Damaged("the archive is incomplete".into()))
    }

    /// UNICORN leaves up to 150 KB of zeros after the archives inside its archives.
    pub fn read_padded(b: &'a [u8]) -> Result<Self, ReadError> {
        let end = b.windows(4).rposition(|w| w == b"PK\x05\x06").map_or(b.len(), |i| (i + 22).min(b.len()));
        Self::read(&b[..end])
    }

    pub fn has(&self, end: &str) -> bool {
        self.parts.iter().any(|p| p.ends(end))
    }
}

/// The members, from the list at the end of the archive.
fn list(b: &[u8]) -> Option<Vec<Part<'_>>> {
    let end = (b.len().saturating_sub(65_557)..b.len().saturating_sub(21)).rev().find(|&i| b[i..].starts_with(b"PK\x05\x06"))?;
    let (mut count, mut at) = (le(b, end + 10, 2)?, le(b, end + 16, 4)?);
    if count == 0xFFFF || at == 0xFFFF_FFFF {
        // The real numbers stand in a second list head, and a pointer to it stands before this one.
        let pointer = end.checked_sub(20).filter(|i| b[*i..].starts_with(b"PK\x06\x07"))?;
        let head = le(b, pointer + 8, 8)?;
        b.get(head..).filter(|s| s.starts_with(b"PK\x06\x06"))?;
        (count, at) = (le(b, head.checked_add(32)?, 8)?, le(b, head.checked_add(48)?, 8)?);
    }
    let mut out = vec![];
    for _ in 0..count {
        if !b.get(at..)?.starts_with(b"PK\x01\x02") {
            return None;
        }
        let two = |o: usize| le(b, at + o, 2);
        let (flags, method, name, extra, note) = (two(8)?, two(10)?, two(28)?, two(30)?, two(32)?);
        let (mut packed, mut size, mut head) = (le(b, at + 20, 4)?, le(b, at + 24, 4)?, le(b, at + 42, 4)?);
        // Fields that say FFFFFFFF have their real value here, in this order.
        let mut more = b.get(at + 46 + name..at + 46 + name + extra)?;
        while more.len() >= 4 {
            let (id, len) = (le(more, 0, 2)?, le(more, 2, 2)?);
            let Some(body) = more.get(4..4 + len) else { break };
            if id == 1 {
                let mut k = 0;
                for field in [&mut size, &mut packed, &mut head] {
                    if *field == 0xFFFF_FFFF {
                        *field = le(body, k, 8)?;
                        k += 8;
                    }
                }
            }
            more = &more[4 + len..];
        }
        let from = head.checked_add(30)?.checked_add(le(b, head.checked_add(26)?, 2)?)?.checked_add(le(b, head.checked_add(28)?, 2)?)?;
        out.push(Part { name: String::from_utf8_lossy(b.get(at + 46..at + 46 + name)?).into_owned(), check: le(b, at + 16, 4)? as u32, packed: b.get(from..from.checked_add(packed)?)?, method, locked: flags & 1 == 1 });
        at += 46 + name + extra + note;
    }
    Some(out)
}
