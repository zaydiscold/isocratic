//! Zip archives, as far as instrument software uses them: stored and deflated members, the 64-bit
//! size fields, and archives with rubbish after their end.
use super::{le, ReadError};
use std::collections::HashSet;

/// The most one member may unpack to. Real traces are far smaller, a zip bomb is not.
const LIMIT: usize = 256 << 20;

/// The most runs one archive may hold. Its list is gone through again for every run that is opened.
const RUNS: usize = 5_000;

#[derive(Clone)]
pub struct Part<'a> {
    pub name: String,
    /// How long it is unpacked, as the archive says.
    pub size: usize,
    packed: &'a [u8],
    method: usize,
    check: u32,
    locked: bool,
}

pub struct Zip<'a> {
    pub parts: Vec<Part<'a>>,
}

/// Whether a name ends like this, in small letters or capitals.
fn ends(name: &str, end: &str) -> bool {
    name.len() >= end.len() && name.as_bytes()[name.len() - end.len()..].eq_ignore_ascii_case(end.as_bytes())
}

impl Part<'_> {
    /// Without its folders.
    pub fn base(&self) -> &str {
        self.name.rsplit(['/', '\\']).next().unwrap_or("")
    }
    /// How long it is in the archive.
    pub fn packed(&self) -> usize {
        self.packed.len()
    }
    pub fn ends(&self, end: &str) -> bool {
        ends(&self.name, end)
    }
    /// The member itself. `room` is how many bytes one file may still unpack to, over all members.
    pub fn unpack(&self, room: &mut usize) -> Result<Vec<u8>, ReadError> {
        if self.locked {
            return Err(ReadError::NotThisFormat(format!("{} is locked with a password", self.base())));
        }
        let most = LIMIT.min(*room);
        let out = match self.method {
            0 if self.packed.len() <= most => self.packed.to_vec(),
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(self.packed, most).map_err(|e| if e.status == miniz_oxide::inflate::TINFLStatus::HasMoreOutput { ReadError::NotThisFormat(format!("{} is larger than any trace", self.base())) } else { ReadError::Damaged(format!("{} does not unpack", self.base())) })?,
            0 => return Err(ReadError::NotThisFormat(format!("{} is larger than any trace", self.base()))),
            n => return Err(ReadError::NotThisFormat(format!("{} is packed in a way this version cannot unpack (method {n})", self.base()))),
        };
        if crc(&out) != self.check {
            return Err(ReadError::Damaged(format!("{} does not match its checksum", self.base())));
        }
        *room -= out.len();
        Ok(out)
    }
}

/// One packed member of the kind gzip writes, no longer than `most`.
pub(super) fn gunzip(b: &[u8], most: usize) -> Result<Vec<u8>, ReadError> {
    let bad = |what: &str| ReadError::Damaged(format!("packed data {what}"));
    // Without a name or notes after its head, which only the program of that name writes.
    if !b.starts_with(&[0x1F, 0x8B, 8, 0]) || b.len() < 18 {
        return Err(bad("does not start as it should"));
    }
    let out = miniz_oxide::inflate::decompress_to_vec_with_limit(&b[10..], most).map_err(|_| bad("does not unpack"))?;
    if le(b, b.len() - 8, 4) != Some(crc(&out) as usize) {
        return Err(bad("does not match its checksum"));
    }
    Ok(out)
}

/// The checksum zip keeps of every member.
fn crc(b: &[u8]) -> u32 {
    let table: [u32; 256] = std::array::from_fn(|i| (0..8).fold(i as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }));
    !b.iter().fold(!0, |c, v| c >> 8 ^ table[(c as u8 ^ v) as usize])
}

impl<'a> Zip<'a> {
    pub fn read(b: &'a [u8]) -> Result<Self, ReadError> {
        let z = list(b).map(|parts| Zip { parts }).ok_or_else(|| ReadError::Damaged("the archive is incomplete".into()))?;
        let n = if z.parts.len() > RUNS { z.runs() } else { 0 };
        if n > RUNS {
            return Err(ReadError::NotThisFormat(format!("this archive holds {n} runs, and {RUNS} is the most that can be read from one. Unpack it and open the folder")));
        }
        Ok(z)
    }

    /// How many runs lie in here as files or folders of their own: Agilent .dx and .D, Waters .raw.
    fn runs(&self) -> usize {
        let folders: HashSet<&str> = self.parts.iter().filter_map(|p| {
            let end = p.name.char_indices().find(|(i, c)| matches!(c, '/' | '\\') && [".d", ".raw"].iter().any(|e| ends(&p.name[..*i], e)))?.0;
            Some(&p.name[..end])
        }).collect();
        folders.len() + self.parts.iter().filter(|p| p.ends(".dx")).count()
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

/// Packs files into one. Every member gets the same date, so the same files always give the same bytes.
/// Without `squeeze` they are stored as they are: what is in the archive then depends on nothing but them.
pub fn pack<B: AsRef<[u8]>>(parts: &[(String, B)], squeeze: bool) -> Result<Vec<u8>, String> {
    let (mut out, mut list) = (vec![], vec![]);
    let small = |n: usize| u32::try_from(n).map_err(|_| "this would be too large for one file".to_string());
    for (name, body) in parts {
        let body = body.as_ref();
        let squeezed = squeeze.then(|| miniz_oxide::deflate::compress_to_vec(body, 6));
        let packed = squeezed.as_deref().unwrap_or(body);
        let at = small(out.len())?;
        // Version, flags, method, midnight on 1 January 1980, checksum, sizes, length of the name.
        let mut common = vec![20, 0, 0, 0, if squeeze { 8 } else { 0 }, 0, 0, 0, 0x21, 0];
        for v in [crc(body), small(packed.len())?, small(body.len())?] {
            common.extend(v.to_le_bytes());
        }
        common.extend((name.len() as u16).to_le_bytes());
        common.extend([0, 0]);
        out.extend(b"PK\x03\x04");
        out.extend(&common);
        out.extend(name.as_bytes());
        out.extend(packed);
        list.extend(b"PK\x01\x02\x14\0");
        list.extend(&common);
        list.extend([0; 10]);
        list.extend(at.to_le_bytes());
        list.extend(name.as_bytes());
    }
    let (from, len, n) = (small(out.len())?, small(list.len())?, parts.len() as u16);
    out.extend(list);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend(n.to_le_bytes());
    out.extend(n.to_le_bytes());
    out.extend(len.to_le_bytes());
    out.extend(from.to_le_bytes());
    out.extend([0, 0]);
    Ok(out)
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
        let name_ = String::from_utf8_lossy(b.get(at + 46..at + 46 + name)?).into_owned();
        // A Mac adds a shadow of every file when it packs a folder.
        if !name_.starts_with("__MACOSX/") && !name_.rsplit('/').next().is_some_and(|n| n.starts_with("._")) {
            out.push(Part { name: name_, size, check: le(b, at + 16, 4)? as u32, packed: b.get(from..from.checked_add(packed)?)?, method, locked: flags & 1 == 1 });
        }
        at += 46 + name + extra + note;
    }
    Some(out)
}

#[test]
fn the_checksum_is_the_usual_one() {
    // The check value of CRC-32, from its specification.
    assert_eq!(crc(b"123456789"), 0xCBF4_3926);
}
