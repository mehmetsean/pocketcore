#![no_main]

use libfuzzer_sys::fuzz_target;
use pocketcore_core::Cartridge;

fuzz_target!(|data: &[u8]| {
    let _ = Cartridge::parse(data);
    let mut image = data.to_vec();
    if image.len() >= 0x150 {
        let mut x: u8 = 0;
        for b in &image[0x134..=0x14C] {
            x = x.wrapping_sub(*b).wrapping_sub(1);
        }
        image[0x14D] = x;
    }
    let Ok(mut cart) = Cartridge::parse(&image) else {
        return;
    };
    for (i, b) in data.iter().take(64).enumerate() {
        cart.write((i as u16).wrapping_mul(0x0301), *b);
        let _ = cart.read(*b as u16 | 0xA000);
        let _ = cart.read((i as u16) << 8);
    }
    let save = cart.save_ram();
    let _ = cart.load_ram(&save);
});
