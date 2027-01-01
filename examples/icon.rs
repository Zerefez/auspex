//! Draws app.ico and the icon for Chocolatey and the menu on Linux again after a change to the
//! mark: cargo run --example icon

use zervitor::design_system::mark;

const SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];
const CHOCOLATEY: u32 = 256;
const HEADER: usize = 6;
const ENTRY: usize = 16;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let pictures = SIZES.map(|size| mark(size).into_pixels().encode_png());
    let mut file = Vec::new();
    for value in [0, 1, SIZES.len() as u16] {
        file.extend(value.to_le_bytes());
    }
    let mut start = HEADER + ENTRY * SIZES.len();
    let mut data = Vec::new();
    for (size, png) in SIZES.into_iter().zip(pictures) {
        let png = png?;
        let side = size as u8; // 256 is written as 0
        file.extend([side, side, 0, 0]);
        file.extend([1u16, 32].iter().flat_map(|v| v.to_le_bytes()));
        file.extend([png.len() as u32, start as u32].iter().flat_map(|v| v.to_le_bytes()));
        start += png.len();
        data.extend(png);
    }
    file.extend(data);
    std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/app.ico"), file)?;
    let picture = mark(CHOCOLATEY).into_pixels().encode_png()?;
    std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/packaging/chocolatey/icon.png"), picture)?;
    Ok(())
}
