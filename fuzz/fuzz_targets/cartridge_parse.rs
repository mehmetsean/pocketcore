#![no_main]

use libfuzzer_sys::fuzz_target;
use pocketcore_core::Cartridge;

const KINDS: [u8; 9] = [0x0F, 0x10, 0x11, 0x13, 0x19, 0x1A, 0x1B, 0x01, 0x03];

fn fix_sum(image: &mut [u8]) {
    let mut x: u8 = 0;
    for b in &image[0x134..=0x14C] {
        x = x.wrapping_sub(*b).wrapping_sub(1);
    }
    image[0x14D] = x;
}

fn drive(cart: &mut Cartridge, data: &[u8]) {
    cart.write(0x0000, 0x0A);
    for (i, b) in data.iter().take(64).enumerate() {
        cart.write((i as u16).wrapping_mul(0x0301), *b);
        if i % 8 == 0 {
            let mut t = [0u8; 8];
            for (k, v) in data.iter().skip(i).take(8).enumerate() {
                t[k] = *v;
            }
            cart.set_time(u64::from_le_bytes(t));
        }
        let _ = cart.read(*b as u16 | 0xA000);
        let _ = cart.read((i as u16) << 8);
    }
}

fuzz_target!(|data: &[u8]| {
    let _ = Cartridge::parse(data);
    let mut image = data.to_vec();
    if image.len() < 0x150 {
        return;
    }
    let kind = KINDS[image[0x147] as usize % KINDS.len()];
    image[0x147] = kind;
    fix_sum(&mut image);
    let Ok(mut cart) = Cartridge::parse(&image) else {
        return;
    };
    drive(&mut cart, data);
    let save = cart.save_ram();
    let mut blob = vec![0u8; save.len()];
    for (i, b) in blob.iter_mut().enumerate() {
        if !data.is_empty() {
            *b = data[i % data.len()];
        }
    }
    let _ = cart.load_ram(data);
    assert!(cart.load_ram(&blob).is_ok());
    cart.set_time(1_700_000_000);
    let first = cart.save_ram();
    assert_eq!(first.len(), blob.len());
    let mut other = Cartridge::parse(&image).unwrap();
    assert!(other.load_ram(&first).is_ok());
    assert_eq!(other.save_ram(), first);
    if !cart.has_rtc() {
        assert_eq!(first, blob);
    }
});
