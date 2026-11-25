//! Machine snapshots as plain little-endian bytes.
use crate::{Cpu, SysBus};
use std::fmt;

/// First four bytes of every snapshot.
pub const MAGIC: [u8; 4] = *b"PCSN";
/// Format version, two bytes after the magic.
pub const VERSION: u16 = 1;
/// Bytes before the CPU section.
pub const HEADER_LEN: usize = 15;

/// Why a snapshot was rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapshotError {
    /// Wrong first four bytes.
    BadMagic,
    /// Version this build does not read.
    BadVersion(u16),
    /// Input ended early.
    Truncated,
    /// Made with a different cartridge.
    WrongRom,
    /// A field is out of range.
    Invalid(&'static str),
}

impl fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SnapshotError::BadMagic => write!(f, "not a snapshot, bad magic"),
            SnapshotError::BadVersion(v) => write!(f, "snapshot version {v} is not {VERSION}"),
            SnapshotError::Truncated => write!(f, "snapshot is truncated"),
            SnapshotError::WrongRom => write!(f, "snapshot was made with another cartridge"),
            SnapshotError::Invalid(what) => write!(f, "snapshot field out of range: {what}"),
        }
    }
}

impl std::error::Error for SnapshotError {}

pub(crate) type Loaded = Result<(), SnapshotError>;

pub(crate) struct Writer(pub(crate) Vec<u8>);

impl Writer {
    pub(crate) fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    pub(crate) fn bool(&mut self, v: bool) {
        self.0.push(v as u8);
    }
    pub(crate) fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub(crate) fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub(crate) fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub(crate) fn bytes(&mut self, v: &[u8]) {
        self.0.extend_from_slice(v);
    }
}

pub(crate) struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn take(&mut self, n: usize) -> Result<&'a [u8], SnapshotError> {
        let end = self.at.checked_add(n).ok_or(SnapshotError::Truncated)?;
        let out = self
            .data
            .get(self.at..end)
            .ok_or(SnapshotError::Truncated)?;
        self.at = end;
        Ok(out)
    }
    pub(crate) fn u8(&mut self) -> Result<u8, SnapshotError> {
        Ok(self.take(1)?[0])
    }
    pub(crate) fn u8_max(&mut self, max: u8, what: &'static str) -> Result<u8, SnapshotError> {
        match self.u8()? {
            v if v <= max => Ok(v),
            _ => Err(SnapshotError::Invalid(what)),
        }
    }
    pub(crate) fn bool(&mut self) -> Result<bool, SnapshotError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(SnapshotError::Invalid("flag byte")),
        }
    }
    pub(crate) fn u16(&mut self) -> Result<u16, SnapshotError> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    pub(crate) fn u16_max(&mut self, max: u16, what: &'static str) -> Result<u16, SnapshotError> {
        match self.u16()? {
            v if v <= max => Ok(v),
            _ => Err(SnapshotError::Invalid(what)),
        }
    }
    pub(crate) fn u32(&mut self) -> Result<u32, SnapshotError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    pub(crate) fn u64(&mut self) -> Result<u64, SnapshotError> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    pub(crate) fn count(&mut self, what: &'static str) -> Result<u64, SnapshotError> {
        match self.u64()? {
            v if v < 1 << 62 => Ok(v),
            _ => Err(SnapshotError::Invalid(what)),
        }
    }
    pub(crate) fn fill(&mut self, out: &mut [u8]) -> Loaded {
        out.copy_from_slice(self.take(out.len())?);
        Ok(())
    }
}

/// Snapshot of the whole machine. The ROM bytes are not stored.
pub fn snapshot(cpu: &Cpu, bus: &SysBus) -> Vec<u8> {
    let mut w = Writer(Vec::with_capacity(0x30000));
    w.bytes(&MAGIC);
    w.u16(VERSION);
    w.bool(bus.cart.is_some());
    w.u64(bus.cart.as_ref().map_or(0, |c| c.rom_id()));
    cpu.save(&mut w);
    bus.save(&mut w);
    w.0
}

/// Restore a snapshot. On an error the machine is unspecified.
pub fn restore(cpu: &mut Cpu, bus: &mut SysBus, bytes: &[u8]) -> Loaded {
    let mut r = Reader { data: bytes, at: 0 };
    if r.take(4)? != MAGIC {
        return Err(SnapshotError::BadMagic);
    }
    let version = r.u16()?;
    if version != VERSION {
        return Err(SnapshotError::BadVersion(version));
    }
    let has = r.bool()?;
    let id = r.u64()?;
    let mine = bus.cart.as_ref().map(|c| c.rom_id());
    if (has, id) != (mine.is_some(), mine.unwrap_or(0)) {
        return Err(SnapshotError::WrongRom);
    }
    cpu.load(&mut r)?;
    bus.load(&mut r)?;
    if r.at != bytes.len() {
        return Err(SnapshotError::Invalid("trailing bytes"));
    }
    Ok(())
}
