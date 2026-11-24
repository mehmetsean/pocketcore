#![allow(dead_code)]
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

static NEXT: AtomicU32 = AtomicU32::new(0);

pub const SPIN: [u8; 2] = [0x18, 0xFE];

pub fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

pub fn temp_dir(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("pocketcore-{}-{label}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

// header sum
pub fn rom(kind: u8, ram_code: u8, code: &[u8]) -> Vec<u8> {
    let mut r = vec![0u8; 0x8000];
    r[0x100..0x103].copy_from_slice(&[0xC3, 0x50, 0x01]);
    r[0x150..0x150 + code.len()].copy_from_slice(code);
    r[0x147] = kind;
    r[0x149] = ram_code;
    r[0x14D] = 0xE7u8.wrapping_sub(kind).wrapping_sub(ram_code);
    r
}

pub fn plain(code: &[u8]) -> Vec<u8> {
    rom(0x00, 0, code)
}

pub fn serial_code(text: &str) -> Vec<u8> {
    let mut c = Vec::new();
    for b in text.bytes() {
        c.extend_from_slice(&[0x3E, b, 0xE0, 0x01, 0x3E, 0x81, 0xE0, 0x02]);
    }
    c.extend_from_slice(&SPIN);
    c
}

pub fn signature_code(b: u8, c: u8, d: u8, e: u8, h: u8, l: u8) -> Vec<u8> {
    let mut code = vec![0x06, b, 0x0E, c, 0x16, d, 0x1E, e, 0x26, h, 0x2E, l, 0x40];
    code.extend_from_slice(&SPIN);
    code
}

pub fn blank_hash() -> u64 {
    let offset: u64 = 0xcbf2_9ce4_8422_2325;
    let prime: u64 = 0x0000_0100_0000_01b3;
    offset.wrapping_mul(prime.wrapping_pow(160 * 144))
}
