// SPDX-License-Identifier: AGPL-3.0-or-later
//! The pictures of the engine's trees (rg.three add { shape: "tree" }, rg3d
//! tree.rs), drawn here when a tree first needs one, so that a game brings no
//! files for them. Asked for by name as a mesh's picture (`TREE_PICTURE` and):
//!
//! - `leaf/<kind>`: a sprig of leaves on a twig that comes in at the bottom
//!   middle. RGB: the leaves' shade (white-ish: the mesh's colour is the
//!   green), A: where there is leaf; the shade goes on under the see-through
//!   parts, so that smaller mipmaps have no dark rims.
//! - `bark/<kind>`: bark that repeats both ways. R: its colour's share of the
//!   mesh's, GB: its normal's x and y (0.5 flat).

use crate::cloudnoise::perlin;

/// Names of these pictures start so (no file of a game does: its paths start with "/").
pub const TREE_PICTURE: &str = "rg:tree/";

/// The picture of the name: side and RGBA rows, the first row v = 0 (a leaf's tip).
pub fn picture(name: &str) -> Option<(i32, Vec<u8>)> {
    let name = name.strip_prefix(TREE_PICTURE)?;
    match name.split_once('/')? {
        ("leaf", kind) => Some((256, leaf(kind, 256))),
        ("bark", kind) => Some((256, bark(kind, 256))),
        _ => None,
    }
}

/// A leaf (or a needle) of a sprig: its foot, its way (radians from up,
/// clockwise), its length and width, its shade.
struct Blade {
    x: f32,
    y: f32,
    a: f32,
    l: f32,
    w: f32,
    shade: f32,
}

struct Rand(u32);
impl Rand {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / 16777216.0
    }
    fn about(&mut self, v: f32, by: f32) -> f32 {
        v + (self.next() * 2.0 - 1.0) * by
    }
}

/// Half a leaf's width at t (0 foot .. 1 tip), as a share of its whole width.
fn half_width(kind: &str, t: f32) -> f32 {
    let pi = std::f32::consts::PI;
    let egg = |k: f32| (pi * t.powf(k)).sin().max(0.0) * 0.5;
    match kind {
        // round lobes, widest above the middle
        "oak" => egg(1.25) * (0.80 + 0.30 * (t * 4.0 * 2.0 * pi + 0.6).sin()),
        // a wide foot, a long tip, saw teeth
        "birch" => {
            let saw = 1.0 - 0.13 * (t * 11.0).fract();
            (if t < 0.28 { 0.5 * (t / 0.28 * pi * 0.5).sin() } else { 0.5 * (1.0 - (t - 0.28) / 0.72).powf(0.85) }) * saw
        }
        // nearly round
        "aspen" => (0.25 - (t - 0.5) * (t - 0.5)).max(0.0).sqrt() * (1.0 - 0.06 * (t * 9.0).fract()),
        "pine" | "spruce" => 0.5 * (1.0 - t * t * t * t),
        _ => egg(0.85),
    }
}

/// Whether (x across, t along, both shares of the leaf's size) is on the leaf,
/// and how near its middle vein or a side vein (0..1).
fn on_leaf(kind: &str, x: f32, t: f32) -> Option<f32> {
    let pi = std::f32::consts::PI;
    if !(0.0..=1.0).contains(&t) {
        return None;
    }
    if kind == "maple" {
        // five pointed fingers round the foot's middle
        let (dx, dy) = (x, t - 0.34);
        let r = (dx * dx + dy * dy).sqrt();
        let a = dx.atan2(dy).abs();
        let mut reach: f32 = 0.0;
        let mut vein: f32 = 0.0;
        for (at, len, half) in [(0.0f32, 0.66f32, 0.62f32), (0.92, 0.56, 0.60), (1.85, 0.38, 0.60)] {
            let d = (a - at).abs() / half;
            let side = (d * 3.0 + 0.4).fract() * 0.16;
            reach = reach.max(len * (1.0 - d * (0.78 - side)).max(0.0));
            vein = vein.max(1.0 - (r * (a - at).sin().abs() / 0.022).min(1.0));
        }
        let stalk = x.abs() < 0.012 && t < 0.34;
        return if r < reach.max(0.25) || stalk { Some(vein) } else { None };
    }
    let w = half_width(kind, t);
    if x.abs() > w {
        return None;
    }
    if kind == "pine" || kind == "spruce" {
        return Some(1.0 - (x.abs() / w.max(1e-3)));
    }
    let mid = 1.0 - (x.abs() / 0.03).min(1.0);
    let side = 1.0 - (((t - x.abs() * 0.7) * 7.0).fract() - 0.5).abs() * 9.0;
    let _ = pi;
    Some(mid.max(side.clamp(0.0, 1.0) * 0.55))
}

/// The sprig: its leaves (the last on top) and the twig's half width at the foot.
fn sprig(kind: &str) -> (Vec<Blade>, f32) {
    let mut r = Rand(match kind { "oak" => 11, "birch" => 5, "aspen" => 29, "maple" => 3, "pine" => 17, "spruce" => 23, _ => 7 });
    let mut v = Vec::new();
    let mut put = |x: f32, y: f32, a: f32, l: f32, w: f32, r: &mut Rand| {
        let shade = r.about(0.86, 0.14);
        v.push(Blade { x, y, a, l, w, shade });
    };
    match kind {
        "pine" => {
            // long needles in a brush round the twig's upper part
            for i in 0..150 {
                let t = i as f32 / 150.0;
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                let a = side * r.about(0.75 - 0.5 * t, 0.42);
                let l = r.about(0.40, 0.07);
                put(0.5 + side * 0.006, 0.02 + 0.58 * t, a, l, 0.017, &mut r);
            }
            (v, 0.013)
        }
        "spruce" => {
            // short dense needles on a twig with side twigs
            let mut twig = |x: f32, y: f32, a: f32, len: f32, r: &mut Rand| {
                let n = (len * 110.0) as i32;
                for i in 0..n {
                    let t = i as f32 / n as f32;
                    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                    let l = r.about(0.105, 0.02) * (1.0 - 0.45 * t * t);
                    let b = a + side * r.about(0.85 - 0.45 * t, 0.2);
                    put(x + a.sin() * len * t, y + a.cos() * len * t, b, l, 0.019, r);
                }
            };
            for (y, len) in [(0.10f32, 0.44f32), (0.30, 0.38), (0.50, 0.27)] {
                twig(0.5, y, 0.82, len, &mut r);
                twig(0.5, y + 0.05, -0.82, len, &mut r);
            }
            twig(0.5, 0.0, 0.0, 0.90, &mut r);
            (v, 0.014)
        }
        "ash" => {
            // two feathered leaves and one at the tip
            for (x, y, a, len) in [(0.5f32, 0.05f32, 0.75f32, 0.62f32), (0.5, 0.12, -0.78, 0.60), (0.5, 0.20, 0.0, 0.76)] {
                for i in 0..5 {
                    let t = 0.25 + 0.62 * i as f32 / 4.0;
                    for side in [1.0f32, -1.0] {
                        let l = 0.215 * (1.0 - 0.25 * (t - 0.5).abs());
                        put(x + a.sin() * len * t, y + a.cos() * len * t, a + side * r.about(0.95, 0.1), l, l * 0.36, &mut r);
                    }
                }
                put(x + a.sin() * len * 0.82, y + a.cos() * len * 0.82, a, 0.2, 0.075, &mut r);
            }
            (v, 0.009)
        }
        _ => {
            // a twig with side twigs, leaves in turns along each
            let (l, wide, gap) = match kind {
                "oak" => (0.25f32, 0.60f32, 0.125f32),
                "birch" => (0.165, 0.78, 0.092),
                "aspen" => (0.16, 0.95, 0.10),
                "maple" => (0.27, 1.0, 0.17),
                _ => (0.20, 0.5, 0.10),
            };
            for (x, y, a, len) in [(0.5f32, 0.16f32, 0.80f32, 0.40f32), (0.5, 0.26, -0.80, 0.40), (0.5, 0.42, 0.68, 0.33), (0.5, 0.50, -0.66, 0.29), (0.5, 0.10, 0.0, 0.70)] {
                let n = (len / gap) as i32;
                for i in 0..=n {
                    let t = 0.22 + 0.78 * i as f32 / n as f32;
                    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                    let turn = if i == n { r.about(0.0, 0.2) } else { side * r.about(0.95 - 0.3 * t, 0.22) };
                    let size = r.about(l, l * 0.16);
                    let stalk = if kind == "aspen" { 0.045 } else { 0.02 };
                    let (px, py) = (x + a.sin() * len * t, y + a.cos() * len * t);
                    put(px + (a + turn).sin() * stalk, py + (a + turn).cos() * stalk, a + turn, size, size * wide, &mut r);
                }
            }
            (v, 0.011)
        }
    }
}

fn leaf(kind: &str, n: usize) -> Vec<u8> {
    let (mut blades, twig) = sprig(kind);
    // made small enough round the twig's foot that no leaf is cut by the
    // picture's edge
    let mut fit: f32 = 1.0;
    for b in &blades {
        let (s, c) = b.a.sin_cos();
        let round = b.w * 0.5;
        fit = fit.min(0.49 / ((b.x - 0.5 + s * b.l * 0.95).abs() + round * c.abs()).max(0.49));
        fit = fit.min(0.985 / (b.y + c * b.l + round * s.abs()).max(0.985));
    }
    for b in &mut blades {
        b.x = 0.5 + (b.x - 0.5) * fit;
        b.y *= fit;
        b.l *= fit;
        b.w *= fit;
    }
    const S: usize = 3;
    let big = n * S;
    // the shade of what is there, 0: nothing
    let mut pic = vec![0f32; big * big];
    let mut dot = |x: usize, y: usize, c: f32| pic[y * big + x] = c;
    let line = |t: f32| 0.5 + 0.012 * (t * 7.0).sin();
    let top = if kind == "ash" { 0.5 } else { 0.70 * fit };
    for y in 0..(big as f32 * top) as usize {
        let t = y as f32 / big as f32;
        let w = twig * (1.0 - t * 0.8);
        let (a, b) = ((line(t) - w) * big as f32, (line(t) + w) * big as f32);
        for x in a.max(0.0) as usize..=(b as usize).min(big - 1) {
            dot(x, y, 0.42);
        }
    }
    // the side twigs, to the leaves' feet
    if !matches!(kind, "ash" | "pine" | "spruce") {
        for (y0, a, len) in [(0.16f32, 0.80f32, 0.40f32), (0.26, -0.80, 0.40), (0.42, 0.68, 0.33), (0.50, -0.66, 0.29)] {
            let n = (len * fit * big as f32) as usize;
            for i in 0..n {
                let t = i as f32 / big as f32;
                let (x, y) = ((0.5 + a.sin() * t) * big as f32, (y0 * fit + a.cos() * t) * big as f32);
                for dx in 0..S * 2 {
                    dot((x as usize + dx).min(big - 1), (y as usize).min(big - 1), 0.42);
                }
            }
        }
    }
    for b in blades.iter() {
        let (s, c) = b.a.sin_cos();
        let reach = b.l + b.w;
        let lo = |v: f32| ((v - reach).max(0.0) * big as f32) as usize;
        let hi = |v: f32| (((v + reach).min(1.0) * big as f32) as usize).min(big);
        for yi in lo(b.y)..hi(b.y) {
            for xi in lo(b.x)..hi(b.x) {
                let (dx, dy) = ((xi as f32 + 0.5) / big as f32 - b.x, (yi as f32 + 0.5) / big as f32 - b.y);
                let (across, along) = (dx * c - dy * s, dx * s + dy * c);
                if let Some(vein) = on_leaf(kind, across / b.w, along / b.l) {
                    // one half a little darker (it folds), the veins light, the foot dark
                    let fold = if across > 0.0 { 1.0 } else { 0.90 };
                    let foot = 0.80 + 0.20 * (along / b.l * 2.5).min(1.0);
                    dot(xi, yi, (b.shade * fold * foot + 0.14 * vein).min(1.0));
                }
            }
        }
    }
    // down to n × n: the mean shade of what is there, and how much is
    let mut col = vec![0f32; n * n];
    let mut a = vec![0f32; n * n];
    for y in 0..n {
        for x in 0..n {
            let (mut sum, mut cnt) = (0.0, 0.0);
            for j in 0..S {
                for i in 0..S {
                    let p = pic[(y * S + j) * big + x * S + i];
                    if p > 0.0 {
                        sum += p;
                        cnt += 1.0;
                    }
                }
            }
            col[y * n + x] = if cnt > 0.0 { sum / cnt } else { 0.8 };
            // (nothing at the very sides: the picture repeats, a neighbour must not show)
            let side = x == 0 || x == n - 1 || y == 0 || y == n - 1;
            a[y * n + x] = if side { 0.0 } else { cnt / (S * S) as f32 };
        }
    }
    let mut out = Vec::with_capacity(n * n * 4);
    // (v = 0 is the tip: the rows from the top down)
    for y in (0..n).rev() {
        for x in 0..n {
            let c = col[y * n + x];
            // lit parts yellower, shaded ones bluer
            let warm = ((c - 0.8) * 0.5).max(-0.08);
            for v in [c * (1.0 + warm), c, c * (1.0 - warm)] {
                out.push((v.clamp(0.0, 1.0) * 255.0) as u8);
            }
            out.push((a[y * n + x] * 255.0) as u8);
        }
    }
    out
}

/// Perlin noise over the unit square that repeats: fx, fy cells across and up.
fn noise(u: f32, v: f32, fx: i32, fy: i32, seed: u32) -> f32 {
    perlin(u * fx as f32, v * fy as f32, 0.5, [fx, fy, 1], seed)
}

/// The distances to the nearest and second nearest of points on a jittered
/// grid of fx × fy cells that repeats (the plates of a pine), and the nearest's number.
fn cells(u: f32, v: f32, fx: i32, fy: i32) -> (f32, f32, f32) {
    let (x, y) = (u * fx as f32, v * fy as f32);
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (mut a, mut b, mut id) = (9.0f32, 9.0f32, 0.0f32);
    for j in -1..=1 {
        for i in -1..=1 {
            let (cx, cy) = (xi + i, yi + j);
            let mut r = Rand((cx.rem_euclid(fx) * 7919 + cy.rem_euclid(fy) * 104729 + 13) as u32);
            r.next();
            let (jx, jy, n) = (r.next(), r.next(), r.next());
            let (dx, dy) = (cx as f32 + 0.15 + 0.7 * jx - x, cy as f32 + 0.15 + 0.7 * jy - y);
            let d = (dx * dx + dy * dy).sqrt();
            if d < a {
                (b, a, id) = (a, d, n);
            } else if d < b {
                b = d;
            }
        }
    }
    (a, b, id)
}

/// Bark at (u round, v along): how high it stands (0..1) and its colour's share.
fn bark_at(kind: &str, u: f32, v: f32) -> (f32, f32) {
    let fine = noise(u, v, 24, 12, 3) * 0.5 + noise(u, v, 48, 32, 4) * 0.35;
    match kind {
        "birch" => {
            // white paper with dark lying marks and a few black scars
            let mark = noise(u, v, 5, 40, 7) + 0.4 * noise(u, v, 13, 64, 8);
            let m = ((mark - 0.36) * 7.0).clamp(0.0, 1.0);
            let scar = ((noise(u, v, 3, 5, 9) + 0.35 * noise(u, v, 14, 14, 10) - 0.36) * 9.0).clamp(0.0, 1.0);
            let grey = 0.93 + 0.08 * noise(u, v, 4, 6, 11) + 0.05 * fine;
            (0.6 - 0.35 * m - 0.5 * scar + 0.05 * fine, grey * (1.0 - 0.62 * m) * (1.0 - 0.82 * scar))
        }
        "aspen" => {
            // smooth and pale with dark eyes
            let eye = ((noise(u, v, 5, 8, 21) + 0.3 * noise(u, v, 12, 28, 22) - 0.45) * 8.0).clamp(0.0, 1.0);
            (0.6 - 0.4 * eye + 0.10 * fine, (0.86 + 0.10 * noise(u, v, 6, 5, 23) + 0.10 * fine) * (1.0 - 0.68 * eye))
        }
        "pine" => {
            // plates with dark cracks between them
            let (wu, wv) = (u + 0.02 * noise(u, v, 7, 7, 31), v + 0.03 * noise(u, v, 6, 9, 32));
            let (a, b, id) = cells(wu, wv, 7, 4);
            let plate = ((b - a) * 4.5).clamp(0.0, 1.0);
            (plate * 0.8 + 0.16 * fine, (0.34 + 0.52 * plate) * (0.82 + 0.3 * id) + 0.14 * fine)
        }
        _ => {
            // ridges that run up, part and meet
            let bend = 0.055 * noise(u, v, 4, 3, 41) + 0.02 * noise(u, v, 9, 8, 42);
            let x = (u + bend) * 9.0;
            let ridge = 1.0 - ((x - x.floor()) * 2.0 - 1.0).abs();
            let cut = ((noise(u, v, 10, 9, 43) + 0.2) * 2.2).clamp(0.0, 1.0);
            let h = (ridge * 1.7).min(1.0) * (0.55 + 0.45 * cut) + 0.22 * fine;
            (h, 0.36 + 0.52 * h + 0.10 * noise(u, v, 5, 4, 44))
        }
    }
}

fn bark(kind: &str, n: usize) -> Vec<u8> {
    let at: Vec<(f32, f32)> = (0..n * n).map(|i| bark_at(kind, (i % n) as f32 / n as f32, (i / n) as f32 / n as f32)).collect();
    let k = match kind { "birch" => 2.0, "aspen" => 2.5, _ => 5.0 };
    let mut out = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        for x in 0..n {
            let h = |x: usize, y: usize| at[(y % n) * n + x % n].0;
            let (dx, dy) = ((h(x + n - 1, y) - h(x + 1, y)) * k, (h(x, y + n - 1) - h(x, y + 1)) * k);
            let l = (dx * dx + dy * dy + 1.0).sqrt();
            let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
            out.extend_from_slice(&[b(at[y * n + x].1), b(dx / l * 0.5 + 0.5), b(dy / l * 0.5 + 0.5), 255]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprigs_have_leaves_and_bark_repeats() {
        for k in ["oak", "ash", "birch", "aspen", "maple", "pine", "spruce", "other"] {
            let (n, p) = picture(&format!("rg:tree/leaf/{}", k)).unwrap();
            let there = p.chunks(4).filter(|c| c[3] > 127).count() as f64 / (n * n) as f64;
            assert!((0.12..0.8).contains(&there), "{}: {}", k, there);
        }
        for k in ["oak", "birch", "aspen", "pine"] {
            let (n, p) = picture(&format!("rg:tree/bark/{}", k)).unwrap();
            let n = n as usize;
            // the seam differs no more than two neighbours elsewhere do
            let col = |x: usize| (0..n).map(|y| p[(y * n + x) * 4] as f64).collect::<Vec<f64>>();
            let diff = |a: usize, b: usize| col(a).iter().zip(col(b)).map(|(x, y)| (x - y).abs()).sum::<f64>();
            let most = (0..n - 1).map(|x| diff(x, x + 1)).fold(0.0, f64::max);
            assert!(diff(n - 1, 0) <= most * 1.2, "{}", k);
        }
        assert!(picture("/games/a/leaf.png").is_none());
    }
}
