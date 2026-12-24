//! OLE compound files: a small file system inside one file, as LabSolutions uses for its data.
use super::{le, ReadError};

const FREE: usize = 0xFFFF_FFFF;

/// Why a file whose pieces name each other in turn is not read.
const CIRCLE: &str = "the list of its pieces runs in a circle or past its end";

struct Entry {
    name: String,
    /// 1 for a storage, 2 for a stream, 5 for the root.
    kind: u8,
    left: usize,
    right: usize,
    child: usize,
    start: usize,
    size: usize,
}

pub struct Ole<'a> {
    b: &'a [u8],
    shift: usize,
    small_shift: usize,
    /// Streams shorter than this live in the small sectors.
    cutoff: usize,
    next: Vec<u32>,
    small_next: Vec<u32>,
    small: Vec<u8>,
    entries: Vec<Entry>,
}

fn words(b: &[u8]) -> impl Iterator<Item = u32> + '_ {
    b.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
}

fn damaged(what: &str) -> ReadError {
    ReadError::Damaged(what.into())
}

impl<'a> Ole<'a> {
    pub fn is(b: &[u8]) -> bool {
        b.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1])
    }

    pub fn read(b: &'a [u8]) -> Result<Self, ReadError> {
        let head = |at, len| le(b, at, len).ok_or_else(|| damaged("the file ends in its header"));
        let (shift, small_shift) = (head(30, 2)?, head(32, 2)?);
        if !Self::is(b) || !matches!(shift, 9 | 12) || small_shift != 6 {
            return Err(damaged("the header of this file is not valid"));
        }
        let mut o = Ole { b, shift, small_shift, cutoff: head(56, 4)?, next: vec![], small_next: vec![], small: vec![], entries: vec![] };
        // The list of sectors is itself kept in sectors. Their numbers start in the header and go on
        // in a chain of their own.
        let mut tables: Vec<u32> = words(b.get(76..512).ok_or_else(|| damaged("the file ends in its header"))?).collect();
        let (mut more, per) = (head(68, 4)?, (1 << shift) / 4);
        for _ in 0..b.len() >> shift {
            let Some(s) = o.sector(more) else { break };
            tables.extend(words(s).take(per - 1));
            more = le(s, 4 * (per - 1), 4).unwrap_or(FREE);
        }
        let count = head(44, 4)?;
        for t in tables.iter().take(count.min(b.len() >> shift)) {
            let s = o.sector(*t as usize).ok_or_else(|| damaged("the end of the file is missing"))?;
            let part: Vec<u32> = words(s).collect();
            o.next.extend(part);
        }
        let list = o.chain(head(48, 4)?, usize::MAX)?;
        o.entries = list.chunks_exact(128).map(|e| {
            let len = le(e, 64, 2).unwrap_or(0).clamp(2, 64);
            let name: Vec<u16> = e[..len - 2].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            let at = |i, n| le(e, i, n).unwrap_or(FREE);
            Entry { name: String::from_utf16_lossy(&name), kind: e[66], left: at(68, 4), right: at(72, 4), child: at(76, 4), start: at(116, 4), size: at(120, if shift == 9 { 4 } else { 8 }) }
        }).collect();
        let (start, size) = o.entries.first().filter(|e| e.kind == 5).map(|e| (e.start, e.size)).ok_or_else(|| damaged("it has no list of contents"))?;
        if size > 0 {
            o.small = o.chain(start, size)?;
            let list = o.chain(head(60, 4)?, usize::MAX)?;
            o.small_next = words(&list).collect();
        }
        Ok(o)
    }

    fn sector(&self, n: usize) -> Option<&'a [u8]> {
        let from = n.checked_add(1)?.checked_mul(1 << self.shift)?;
        self.b.get(from..from + (1 << self.shift))
    }

    /// The sectors that follow each other from this one on, up to `size` bytes.
    fn chain(&self, start: usize, size: usize) -> Result<Vec<u8>, ReadError> {
        let (mut out, mut at) = (vec![], start);
        while out.len() < size && at < FREE - 5 {
            // A chain longer than the file goes round in circles.
            if out.len() >= self.b.len() {
                return Err(damaged(CIRCLE));
            }
            out.extend_from_slice(self.sector(at).ok_or_else(|| damaged("the end of the file is missing"))?);
            at = self.next.get(at).map_or(FREE, |n| *n as usize);
        }
        if size != usize::MAX {
            if out.len() < size {
                return Err(damaged("part of the file is missing"));
            }
            out.truncate(size);
        }
        Ok(out)
    }

    fn find(&self, path: &[&str]) -> Option<usize> {
        let mut at = 0;
        for name in path {
            let mut open = vec![self.entries.get(at)?.child];
            let mut left = self.entries.len();
            at = loop {
                let n = open.pop()?;
                let Some(e) = self.entries.get(n) else { continue };
                left = left.checked_sub(1)?;
                if e.name == *name {
                    break n;
                }
                open.extend([e.left, e.right]);
            };
        }
        Some(at)
    }

    pub fn has(&self, path: &[&str]) -> bool {
        self.find(path).is_some()
    }

    /// How long a stream is. Zero when it is not there.
    pub fn size(&self, path: &[&str]) -> usize {
        self.find(path).map(|i| &self.entries[i]).filter(|e| e.kind == 2).map_or(0, |e| e.size)
    }

    pub fn stream(&self, path: &[&str]) -> Result<Vec<u8>, ReadError> {
        let missing = || ReadError::Damaged(format!("\"{}\" is missing", path.join("/")));
        let e = self.find(path).map(|i| &self.entries[i]).filter(|e| e.kind == 2).ok_or_else(missing)?;
        // The size is only what the file says. Nothing in it can be longer than the file itself.
        if e.size > self.b.len() {
            return Err(damaged("part of the file is missing"));
        }
        if e.size >= self.cutoff {
            return self.chain(e.start, e.size);
        }
        let (mut out, mut at) = (vec![], e.start);
        while out.len() < e.size {
            // The same for the small sectors, which are all in one place.
            if out.len() >= self.small.len() {
                return Err(damaged(CIRCLE));
            }
            let from = at.checked_mul(1 << self.small_shift).ok_or_else(missing)?;
            out.extend_from_slice(self.small.get(from..from + (1 << self.small_shift)).ok_or_else(missing)?);
            at = self.small_next.get(at).map_or(FREE, |n| *n as usize);
        }
        out.truncate(e.size);
        Ok(out)
    }
}
