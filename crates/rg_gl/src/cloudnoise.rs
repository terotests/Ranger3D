// SPDX-License-Identifier: AGPL-3.0-or-later
//! The clouds' two noise pictures (clouds.rs), worked out once when the
//! first cloud layer is drawn. Both repeat without a seam.
//!
//! - `volume(n)`: n × n × n RGBA. R: the clouds' shape (Perlin noise pushed
//!   out by Worley cells: billows), G: fine cells for the edges, B: plain
//!   Perlin (wisps), A: big cells.
//! - `map(n)`: n × n RGBA, the sky seen from above. R: where cumulus clouds
//!   stand (round islands of many sizes), G: wide weather (cloudier and
//!   clearer regions), B: streaks for high ice clouds, A: small cells.

fn hash(x: i32, y: i32, z: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8da6b343) ^ (y as u32).wrapping_mul(0xd8163841) ^ (z as u32).wrapping_mul(0xcb1ab31f) ^ seed.wrapping_mul(0x9e3779b9);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a2d39);
    h ^ (h >> 15)
}

fn unit(h: u32) -> f32 {
    (h >> 8) as f32 / 16777216.0
}

fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Perlin noise that repeats every `p` cells (x, y, z), about -1..1.
pub(crate) fn perlin(x: f32, y: f32, z: f32, p: [i32; 3], seed: u32) -> f32 {
    let (xi, yi, zi) = (x.floor(), y.floor(), z.floor());
    let (fx, fy, fz) = (x - xi, y - yi, z - zi);
    let (xi, yi, zi) = (xi as i32, yi as i32, zi as i32);
    let g = |dx: i32, dy: i32, dz: i32| -> f32 {
        let h = hash((xi + dx).rem_euclid(p[0]), (yi + dy).rem_euclid(p[1]), (zi + dz).rem_euclid(p[2]), seed);
        // twelve edge directions of a cube
        let (ax, ay, az) = (fx - dx as f32, fy - dy as f32, fz - dz as f32);
        match h % 12 {
            0 => ax + ay, 1 => -ax + ay, 2 => ax - ay, 3 => -ax - ay,
            4 => ax + az, 5 => -ax + az, 6 => ax - az, 7 => -ax - az,
            8 => ay + az, 9 => -ay + az, 10 => ay - az, _ => -ay - az,
        }
    };
    let (u, v, w) = (fade(fx), fade(fy), fade(fz));
    lerp(
        lerp(lerp(g(0, 0, 0), g(1, 0, 0), u), lerp(g(0, 1, 0), g(1, 1, 0), u), v),
        lerp(lerp(g(0, 0, 1), g(1, 0, 1), u), lerp(g(0, 1, 1), g(1, 1, 1), u), v),
        w,
    )
}

/// One feature point a cell, `c` cells a side (`flat`: a sheet, one cell thick).
struct Cells {
    c: i32,
    cz: i32,
    pts: Vec<[f32; 3]>,
}

impl Cells {
    fn new(c: i32, flat: bool, seed: u32) -> Cells {
        let cz = if flat { 1 } else { c };
        let mut pts = Vec::with_capacity((c * c * cz) as usize);
        for z in 0..cz {
            for y in 0..c {
                for x in 0..c {
                    let h = hash(x, y, z, seed);
                    pts.push([unit(h), unit(hash(x, y, z, seed ^ 0x51ed)), if flat { 0.0 } else { unit(hash(x, y, z, seed ^ 0xa5a5)) }]);
                }
            }
        }
        Cells { c, cz, pts }
    }

    /// 1 at a feature point, 0 a cell away (x, y, z in 0..1 of the whole).
    fn at(&self, x: f32, y: f32, z: f32) -> f32 {
        let c = self.c as f32;
        let (px, py, pz) = (x * c, y * c, if self.cz == 1 { 0.0 } else { z * c });
        let (ix, iy, iz) = (px.floor() as i32, py.floor() as i32, pz.floor() as i32);
        let mut best = f32::MAX;
        let zr = if self.cz == 1 { 0..=0 } else { -1..=1 };
        for dz in zr {
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (cx, cy, cz) = (ix + dx, iy + dy, iz + dz);
                    let q = self.pts[((cz.rem_euclid(self.cz) * self.c + cy.rem_euclid(self.c)) * self.c + cx.rem_euclid(self.c)) as usize];
                    let (ax, ay, az) = (cx as f32 + q[0] - px, cy as f32 + q[1] - py, if self.cz == 1 { 0.0 } else { cz as f32 + q[2] - pz });
                    best = best.min(ax * ax + ay * ay + az * az);
                }
            }
        }
        1.0 - best.sqrt().min(1.0)
    }
}

fn remap(v: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    c + (v - a) / (b - a) * (d - c)
}

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// The clouds' volume noise, n × n × n RGBA (see the module's head).
pub fn volume(n: usize) -> Vec<u8> {
    let shape = [Cells::new(4, false, 11), Cells::new(8, false, 12), Cells::new(16, false, 13)];
    let fine = [Cells::new(6, false, 21), Cells::new(12, false, 22), Cells::new(24, false, 23)];
    let big = Cells::new(3, false, 31);
    let mut out = vec![0u8; n * n * n * 4];
    let inv = 1.0 / n as f32;
    for z in 0..n {
        for y in 0..n {
            for x in 0..n {
                let (u, v, w) = ((x as f32 + 0.5) * inv, (y as f32 + 0.5) * inv, (z as f32 + 0.5) * inv);
                let mut pf = 0.0;
                let mut amp = 0.5;
                for (o, p) in [4, 8, 16].iter().enumerate() {
                    pf += amp * perlin(u * *p as f32, v * *p as f32, w * *p as f32, [*p; 3], 40 + o as u32);
                    amp *= 0.5;
                }
                let pf = (pf * 1.25 * 0.5 + 0.5).clamp(0.0, 1.0);
                let wf = shape[0].at(u, v, w) * 0.625 + shape[1].at(u, v, w) * 0.25 + shape[2].at(u, v, w) * 0.125;
                let pw = remap(pf, 0.0, 1.0, wf, 1.0);
                let r = remap(pw, wf * 0.6 - 0.4, 1.0, 0.0, 1.0);
                let g = fine[0].at(u, v, w) * 0.625 + fine[1].at(u, v, w) * 0.25 + fine[2].at(u, v, w) * 0.125;
                let i = ((z * n + y) * n + x) * 4;
                // (each spread over the whole byte)
                out[i] = byte((r - 0.6) / 0.32);
                out[i + 1] = byte((g - 0.18) / 0.62);
                out[i + 2] = byte((pf - 0.25) / 0.5);
                out[i + 3] = byte(big.at(u, v, w));
            }
        }
    }
    out
}

/// The sky's map, n × n RGBA (see the module's head).
pub fn map(n: usize) -> Vec<u8> {
    let isles = [Cells::new(11, true, 51), Cells::new(23, true, 52), Cells::new(5, true, 54)];
    let small = Cells::new(37, true, 53);
    let mut out = vec![0u8; n * n * 4];
    let inv = 1.0 / n as f32;
    let fbm = |u: f32, v: f32, f0: i32, oct: usize, seed: u32, sy: i32| -> f32 {
        let (mut s, mut amp, mut f) = (0.0, 0.5, f0);
        for o in 0..oct {
            s += amp * perlin(u * f as f32, v * (f * sy) as f32, 0.37 + o as f32 * 1.7, [f, f * sy, 64], seed + o as u32);
            amp *= 0.5;
            f *= 2;
        }
        s
    };
    for y in 0..n {
        for x in 0..n {
            let (u, v) = ((x as f32 + 0.5) * inv, (y as f32 + 0.5) * inv);
            // islands: a cell's hump, of a size of its own, its outline made uneven
            let wob = fbm(u, v, 12, 4, 70, 1);
            let a = isles[0].at(u, v, 0.0);
            let b = isles[1].at(u, v, 0.0);
            let big = isles[2].at(u, v, 0.0);
            let sizes = (0.5 + fbm(u, v, 5, 2, 80, 1) * 1.6).clamp(0.0, 1.0);
            // (a few big clouds, many middle ones where `sizes` lets them, small ones between)
            let hump = (big * big * big * 1.25).max(a * a * (0.35 + 0.75 * sizes)).max(b * b * 0.5 * (1.0 - 0.5 * sizes));
            let r = (hump * 0.85 + 0.5 * wob + 0.04).clamp(0.0, 1.0);
            let g = 0.5 + 1.1 * fbm(u, v, 2, 4, 90, 1);
            // streaks: noise drawn out one way, twice
            let st = 0.5 + 1.2 * fbm(u, v, 3, 5, 100, 5) + 0.5 * fbm(u, v, 9, 3, 110, 3);
            let i = (y * n + x) * 4;
            out[i] = byte(r);
            out[i + 1] = byte(g);
            out[i + 2] = byte(st);
            out[i + 3] = byte(small.at(u, v, 0.0));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_noise_repeats_without_a_seam() {
        // the value just past one side is near the value just inside the other
        let n = 16;
        let v = volume(n);
        let at = |x: usize, y: usize, z: usize| v[((z * n + y) * n + x) * 4] as i32;
        let (mut seam, mut inner) = (0, 0);
        for y in 0..n {
            for z in 0..n {
                seam += (at(n - 1, y, z) - at(0, y, z)).abs();
                inner += (at(7, y, z) - at(8, y, z)).abs();
            }
        }
        assert!(seam < inner * 2 + 64, "seam {} inner {}", seam, inner);
        let m = map(64);
        assert_eq!(m.len(), 64 * 64 * 4);
        let mean = m.chunks(4).map(|c| c[0] as u32).sum::<u32>() / (64 * 64);
        assert!(mean > 40 && mean < 215, "{}", mean);
    }
}
