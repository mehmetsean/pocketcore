//! Demo ROM builder.
use std::fmt;

/// Demo source text.
pub const SOURCE: &str = include_str!("../../../demo/demo.txt");
/// ROM size.
pub const ROM_LEN: usize = 0x8000;

/// Build error.
#[derive(Debug, PartialEq, Eq)]
pub enum DemoError {
    /// Bad token, line.
    BadToken(usize),
    /// Past the end, line.
    OutOfRange(usize),
}

impl fmt::Display for DemoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DemoError::BadToken(n) => write!(f, "line {n}: bad token"),
            DemoError::OutOfRange(n) => write!(f, "line {n}: write past the ROM end"),
        }
    }
}

impl std::error::Error for DemoError {}

/// Build a ROM from source text.
pub fn build(source: &str) -> Result<Vec<u8>, DemoError> {
    let mut rom = vec![0u8; ROM_LEN];
    let mut pos = 0usize;
    for (i, line) in source.lines().enumerate() {
        let n = i + 1;
        let code = line.split(';').next().unwrap_or("");
        for token in code.split_whitespace() {
            if let Some(addr) = token.strip_prefix('@') {
                if addr.is_empty() || !addr.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err(DemoError::BadToken(n));
                }
                pos = usize::from_str_radix(addr, 16).map_err(|_| DemoError::BadToken(n))?;
                continue;
            }
            if token.len() != 2 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(DemoError::BadToken(n));
            }
            let byte = u8::from_str_radix(token, 16).map_err(|_| DemoError::BadToken(n))?;
            if pos >= ROM_LEN {
                return Err(DemoError::OutOfRange(n));
            }
            rom[pos] = byte;
            pos += 1;
        }
    }
    let sum = rom[0x134..=0x14C]
        .iter()
        .fold(0u8, |a, b| a.wrapping_sub(*b).wrapping_sub(1));
    rom[0x14D] = sum;
    Ok(rom)
}
