// SPDX-License-Identifier: AGPL-3.0-or-later
//! Writes the clouds' noise pictures as raw RGBA files (for looking at them and
//! for trying the cloud shader outside the engine):
//! cargo run --release -p rg_gl --example cloudnoise -- <folder>
fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".to_string());
    let t = std::time::Instant::now();
    let v = rg_gl::cloudnoise::volume(64);
    let m = rg_gl::cloudnoise::map(256);
    eprintln!("baked in {:?}", t.elapsed());
    std::fs::write(format!("{}/cloud-volume-64.rgba", dir), v).unwrap();
    std::fs::write(format!("{}/cloud-map-256.rgba", dir), m).unwrap();
}
