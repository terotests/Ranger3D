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
//!   mesh's, GB: its normal's x and y (0.5 flat), A: how warm its colour is
//!   (0.5 the mesh's own; below it greyer and bluer, above it yellower).

/// Names of these pictures start so (no file of a game does: its paths start with "/").
pub const TREE_PICTURE: &str = "rg:tree/";

/// The picture of the name: side and RGBA rows, the first row v = 0 (a leaf's tip).
pub fn picture(name: &str) -> Option<(i32, Vec<u8>)> {
    let name = name.strip_prefix(TREE_PICTURE)?;
    match name.split_once('/')? {
        ("leaf", kind) => Some((256, leaf(kind, 256))),
        ("bark", kind) => Some((512, bark(kind, 512))),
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

/// Perlin noise over the unit square that repeats: fx, fy cells across and up,
/// about -0.7..0.7. (Flat and with a short hash: a bark takes some thirty a pixel.)
fn noise(u: f32, v: f32, fx: i32, fy: i32, seed: u32) -> f32 {
    let (x, y) = (u * fx as f32, v * fy as f32);
    let (xf, yf) = (x.floor(), y.floor());
    let (dx, dy) = (x - xf, y - yf);
    let (x0, y0) = ((xf as i32).rem_euclid(fx), (yf as i32).rem_euclid(fy));
    let x1 = if x0 + 1 == fx { 0 } else { x0 + 1 };
    let y1 = if y0 + 1 == fy { 0 } else { y0 + 1 };
    let slope = |cx: i32, cy: i32, dx: f32, dy: f32| {
        let mut h = (cx as u32).wrapping_mul(0x9e3779b1) ^ (cy as u32).wrapping_mul(0x85ebca77) ^ seed.wrapping_mul(0xc2b2ae3d);
        h = (h ^ (h >> 15)).wrapping_mul(0x2c1b3c6d);
        h ^= h >> 13;
        // eight ways
        let (s, t) = (if h & 1 == 0 { dx } else { -dx }, if h & 2 == 0 { dy } else { -dy });
        match (h >> 2) & 3 {
            0 => s,
            1 => t,
            _ => (s + t) * 0.7071,
        }
    };
    let fade = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (a, b) = (fade(dx), fade(dy));
    let top = slope(x0, y0, dx, dy) * (1.0 - a) + slope(x1, y0, dx - 1.0, dy) * a;
    let low = slope(x0, y1, dx, dy - 1.0) * (1.0 - a) + slope(x1, y1, dx - 1.0, dy - 1.0) * a;
    top * (1.0 - b) + low * b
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

/// Several sizes of noise at once, the finer the weaker.
fn rough(u: f32, v: f32, fx: i32, fy: i32, seed: u32) -> f32 {
    noise(u, v, fx, fy, seed) + 0.5 * noise(u, v, fx * 2, fy * 2, seed + 1) + 0.25 * noise(u, v, fx * 4, fy * 4, seed + 2)
}

/// A step from 0 to 1 between a and b without corners.
fn soft(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How far x is from c on a circle of 1 round, with its sign.
fn round_way(x: f32, c: f32) -> f32 {
    let d = x - c;
    d - d.round()
}

/// A mark that lies across the bark: its middle, half its width and height.
struct Mark {
    u: f32,
    v: f32,
    w: f32,
    h: f32,
}

/// A birch's marks: the black cracks where the white has burst, and the short
/// dark strokes.
fn birch_marks() -> (Vec<Mark>, Vec<Mark>) {
    let mut r = Rand(77);
    let mut cracks: Vec<Mark> = [(0.30f32, 0.12f32, 0.26f32, 0.044f32), (0.86, 0.30, 0.13, 0.026), (0.55, 0.47, 0.10, 0.010), (0.12, 0.60, 0.17, 0.026), (0.68, 0.74, 0.27, 0.048), (0.20, 0.90, 0.07, 0.012)]
        .iter()
        .map(|m| Mark { u: m.0, v: m.1, w: m.2, h: m.3 })
        .collect();
    for _ in 0..7 {
        cracks.push(Mark { u: r.next(), v: r.next(), w: r.about(0.028, 0.012), h: r.about(0.009, 0.004) });
    }
    let strokes = (0..46).map(|_| Mark { u: r.next(), v: r.next(), w: r.about(0.030, 0.022), h: r.about(0.0032, 0.0014) }).collect();
    (cracks, strokes)
}

/// Bark at (u round, v along): how high it stands (0..1), its colour's share
/// and how warm that is (-1..1).
fn bark_at(kind: &str, marks: &(Vec<Mark>, Vec<Mark>), u: f32, v: f32) -> (f32, f32, f32) {
    let fine = noise(u, v, 24, 12, 3) * 0.5 + noise(u, v, 48, 32, 4) * 0.35;
    let grain = noise(u, v, 128, 128, 5);
    match kind {
        "birch" => {
            // the white: chalky, stained, in thin sheets that end in ragged lying edges
            let stain = rough(u, v, 3, 4, 11);
            let sheet = (v * 9.0 + 0.9 * noise(u, v, 3, 9, 12) + 0.25 * noise(u, v, 16, 18, 13)).rem_euclid(1.0);
            let edge = soft(0.0, 0.10, sheet) * (0.35 + 0.65 * soft(-0.1, 0.35, noise(u, v, 5, 9, 14)));
            // fine lying lines, thick in places
            let line = noise(u, v, 9, 120, 7) + 0.45 * noise(u, v, 26, 160, 8);
            let line = soft(0.30, 0.62, line + 0.35 * noise(u, v, 4, 5, 9));
            let mut stroke = 0.0f32;
            for m in marks.1.iter() {
                let dv = round_way(v, m.v) / m.h;
                if dv.abs() >= 3.0 {
                    continue;
                }
                let du = round_way(u, m.u) / m.w;
                if du.abs() < 1.4 {
                    stroke = stroke.max(soft(0.0, 0.5, 1.0 - du * du - dv.abs() * (0.8 + 0.4 * noise(u, v, 60, 60, 15))));
                }
            }
            // the cracks: ragged, their upper and lower edges in upright tongues
            let tongue = rough(u, v, 22, 7, 16);
            let (mut crack, mut near) = (0.0f32, 0.0f32);
            let bend = 0.018 * noise(u, v, 4, 3, 17);
            for m in marks.0.iter() {
                let (du, dv) = (round_way(u, m.u) / m.w, (round_way(v, m.v) + bend) / m.h);
                if du.abs() > 1.6 || dv.abs() > 5.0 {
                    continue;
                }
                let d = 1.0 - du * du * (1.0 + 0.5 * tongue) - dv.abs() / (1.0 + 1.5 * tongue).max(0.25);
                crack = crack.max(soft(0.0, 0.22, d + 0.25 * noise(u, v, 70, 60, 18)));
                near = near.max(soft(-1.6, 0.2, d));
            }
            // inside a crack: burnt-black cork in upright ridges, brown and grey on their tops
            let cork = (0.5 + 0.8 * rough(u, v, 34, 12, 19)).clamp(0.0, 1.0);
            let white = 0.86 + 0.09 * stain + 0.05 * fine + 0.05 * grain - 0.10 * (1.0 - edge) - 0.07 * near;
            let shade = white * (1.0 - 0.42 * line) * (1.0 - 0.72 * stroke);
            let dark = 0.07 + 0.24 * cork * cork + 0.04 * grain;
            let h = 0.55 + 0.10 * stain + 0.07 * edge + 0.05 * fine + 0.03 * grain - 0.06 * line - 0.14 * stroke;
            let h = h * (1.0 - crack) + crack * (0.38 + 0.42 * cork);
            let warm = (0.45 * near + 0.40 * rough(u, v, 4, 3, 20) + 0.20 * (1.0 - edge)) * (1.0 - crack) + crack * 0.35 * cork;
            (h, shade * (1.0 - crack) + dark * crack, warm)
        }
        "aspen" => {
            // smooth and pale with dark eyes
            let eye = ((noise(u, v, 5, 8, 21) + 0.3 * noise(u, v, 12, 28, 22) - 0.45) * 8.0).clamp(0.0, 1.0);
            (0.6 - 0.4 * eye + 0.10 * fine + 0.03 * grain, (0.86 + 0.10 * noise(u, v, 6, 5, 23) + 0.10 * fine + 0.04 * grain) * (1.0 - 0.68 * eye), 0.3 * noise(u, v, 4, 4, 24))
        }
        "pine" => {
            // upright plates, bent and torn, with furrows of uneven width between them
            let (wu, wv) = (u + 0.055 * rough(u, v, 5, 4, 31) + 0.020 * noise(u, v, 40, 30, 36), v + 0.050 * rough(u, v, 6, 5, 32) + 0.024 * noise(u, v, 40, 30, 37));
            let (a, b, id) = cells(wu, wv, 7, 3);
            let open = (0.5 + 1.3 * noise(u, v, 6, 5, 33)).clamp(0.0, 1.0);
            let ragged = 0.17 * rough(u, v, 26, 20, 40);
            // (some furrows are deep, some nearly grown over)
            let plate = 1.0 - (0.30 + 0.70 * open) * (1.0 - soft(-0.02, 0.16 + 0.26 * open, b - a + ragged));
            // each plate in thin flakes, one on another: every flake its own height and shade
            let (fu, fv) = (u + 0.030 * rough(u, v, 9, 7, 34), v + 0.022 * rough(u, v, 9, 7, 35));
            let (fa, fb, fid) = cells(fu, fv, 13, 11);
            let (ga, gb, gid) = cells(fu + 0.31, fv + 0.17, 27, 19);
            let flake = 0.60 * fid + 0.25 * gid + 0.15 * soft(0.0, 0.25, fb - fa) + 0.08 * soft(0.0, 0.3, gb - ga);
            let cork = rough(u, v, 30, 44, 38);
            let h = plate * (0.52 + 0.30 * flake) + 0.07 * cork + 0.035 * grain;
            let shade = 0.22 + plate * (0.24 + 0.38 * flake + 0.08 * id) + 0.16 * cork + 0.08 * grain;
            let warm = 0.45 * (gid - 0.5) + 0.6 * (fid - 0.6) + 0.35 * rough(u, v, 4, 3, 39) - 0.35 * (1.0 - plate);
            (h, shade, warm)
        }
        _ => {
            // ridges that run up, part and meet
            let bend = 0.055 * noise(u, v, 4, 3, 41) + 0.02 * noise(u, v, 9, 8, 42);
            let x = (u + bend) * 9.0;
            let ridge = 1.0 - ((x - x.floor()) * 2.0 - 1.0).abs();
            let cut = ((noise(u, v, 10, 9, 43) + 0.2) * 2.2).clamp(0.0, 1.0);
            let h = (ridge * 1.7).min(1.0) * (0.55 + 0.45 * cut) + 0.22 * fine + 0.04 * grain;
            (h, 0.36 + 0.52 * h + 0.10 * noise(u, v, 5, 4, 44) + 0.05 * grain, 0.4 * rough(u, v, 4, 3, 45))
        }
    }
}

fn bark(kind: &str, n: usize) -> Vec<u8> {
    let marks = birch_marks();
    let at: Vec<(f32, f32, f32)> = (0..n * n).map(|i| bark_at(kind, &marks, (i % n) as f32 / n as f32, (i / n) as f32 / n as f32)).collect();
    let k = match kind { "birch" => 5.0, "aspen" => 5.0, "pine" => 6.0, _ => 10.0 };
    let mut out = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        for x in 0..n {
            let h = |x: usize, y: usize| at[(y % n) * n + x % n].0;
            let (dx, dy) = ((h(x + n - 1, y) - h(x + 1, y)) * k, (h(x, y + n - 1) - h(x, y + 1)) * k);
            let l = (dx * dx + dy * dy + 1.0).sqrt();
            let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
            let c = at[y * n + x];
            out.extend_from_slice(&[b(c.1), b(dx / l * 0.5 + 0.5), b(dy / l * 0.5 + 0.5), b(c.2 * 0.5 + 0.5)]);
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
