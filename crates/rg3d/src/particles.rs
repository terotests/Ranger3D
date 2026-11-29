// SPDX-License-Identifier: AGPL-3.0-or-later
//! GPU particles (rg.three add { shape: "particles" }): nothing is simulated
//! a frame. Each particle has eight random numbers, made once and kept on the
//! GPU, and its place, size and colour are a function of them and the time
//! (shaders/particles/particles.vs), so thousands cost the CPU and the game's
//! script nothing a frame. Two kinds:
//!
//! - `mode: "field"` (the default): the particles fill a box (`box`) round the
//!   object's place and stay put in the world, drifting by `v`, while the box
//!   follows the object: put it at the camera for marine snow, dust in the
//!   air, rain or snow. A particle that leaves the box comes in on the other
//!   side, faint at the box's sides so that none pops in or out.
//! - `mode: "stream"`: they leave the object's place in a cone (`dir`,
//!   `spread`) at `speed`, pulled by `g`, live `life` seconds and are born
//!   again: bubbles, sparks, smoke, a fountain. They move with the object.
//!
//! The time runs by itself with the frames (`Scene::advance`) unless the game
//! sets it (`set { id, time }`). Where meshes are not drawn on the GPU (the
//! Canvas painter, `gpumesh 0`) the same particles, at most `CPU_MAX`, are
//! drawn as puffs in `color` (`puffs`).

use crate::scene3d::color;
use rg_core::json::Json;
use rg_shader::gpu::{GMesh, PSTRIDE, PU};
use std::rc::Rc;

type V3 = [f64; 3];

pub const MAX: usize = 50_000;
/// Particles drawn where there is no GPU path (each a few see-through rings).
pub const CPU_MAX: usize = 400;

pub struct Particles {
    count: usize,
    seed: u32,
    stream: bool,
    /// field: the box's size; stream: the way (unit) and the cone's half angle
    bx: V3,
    dir: V3,
    spread: f64,
    /// field: the drift's speed; stream: added to every particle's velocity
    v: V3,
    g: V3,
    speed: (f64, f64),
    life: (f64, f64),
    size: (f64, f64),
    /// field: the share of the box's half towards its sides where they fade
    edge: f64,
    /// none nearer the eye than this (fading in to twice it)
    near: f64,
    sway: f64,
    sway_hz: f64,
    /// colour and alpha at the start of a life (field: of the smallest
    /// random), at its end
    c0: [f64; 4],
    c1: [f64; 4],
    pub bright: f64,
    /// added light (true) or see-through
    pub add: bool,
    /// the time and the field's drift so far (by `v`, as it was each frame)
    pub time: f64,
    drift: V3,
    /// the time comes from the game (`set { time }`), not the frames
    timed: bool,
    rnd: Rc<GMesh>,
}

/// 32-bit hash → 0..1 (the same on every host; burst.rs's)
fn rnd(i: u32, k: u32, seed: u32) -> f64 {
    let mut h = i.wrapping_mul(0x8da6_b343) ^ k.wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846c_a68b);
    h ^= h >> 16;
    (h >> 8) as f64 / 16_777_216.0
}

fn num2(v: &Json, d: (f64, f64)) -> (f64, f64) {
    match v {
        Json::Arr(a) if a.len() >= 2 => (a[0].as_num(d.0), a[1].as_num(d.1)),
        Json::Num(n) => (*n, *n),
        _ => d,
    }
}

fn v3(v: &Json, d: V3) -> V3 {
    match v {
        Json::Arr(a) if a.len() >= 3 => [a[0].as_num(d[0]), a[1].as_num(d[1]), a[2].as_num(d[2])],
        Json::Num(n) => [*n, *n, *n],
        _ => d,
    }
}

fn randoms(count: usize, seed: u32) -> Rc<GMesh> {
    let mut data = Vec::with_capacity(count * PSTRIDE);
    for i in 0..count as u32 {
        for k in 0..PSTRIDE as u32 {
            data.push(rnd(i, k, seed) as f32);
        }
    }
    Rc::new(GMesh { id: crate::scene3d::next_gen(), data })
}

impl Particles {
    /// From the add command (scene3d.rs's header); `col` the object's colour.
    pub fn new(a: &Json, col: V3) -> Particles {
        let mut p = Particles {
            count: 0,
            seed: 1,
            stream: false,
            bx: [10.0; 3],
            dir: [0.0, 1.0, 0.0],
            spread: 0.3,
            v: [0.0; 3],
            g: [0.0; 3],
            speed: (0.5, 1.0),
            life: (1.0, 2.0),
            size: (0.02, 0.02),
            edge: 0.25,
            near: 0.15,
            sway: 0.0,
            sway_hz: 0.05,
            c0: [col[0], col[1], col[2], 1.0],
            c1: [col[0], col[1], col[2], 1.0],
            bright: 1.0,
            add: false,
            time: 0.0,
            drift: [0.0; 3],
            timed: false,
            rnd: Rc::new(GMesh { id: 0, data: Vec::new() }),
        };
        p.count = 500;
        p.set(a, col, true);
        p
    }

    /// The options an add or set gives (others stay).
    pub fn set(&mut self, a: &Json, col: V3, adding: bool) {
        let (count, seed) = (self.count, self.seed);
        if !a.get("count").is_null() {
            self.count = (a.get("count").as_num(500.0).max(0.0) as usize).min(MAX);
        }
        if !a.get("seed").is_null() {
            self.seed = a.get("seed").as_num(1.0) as u32;
        }
        if let Json::Str(m) = a.get("mode") {
            self.stream = m == "stream";
        }
        if !a.get("box").is_null() {
            let b = v3(&a.get("box"), self.bx);
            self.bx = [b[0].max(1e-3), b[1].max(1e-3), b[2].max(1e-3)];
        }
        if !a.get("dir").is_null() {
            let d = v3(&a.get("dir"), self.dir);
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if l > 1e-9 {
                self.dir = [d[0] / l, d[1] / l, d[2] / l];
            }
        }
        if !a.get("spread").is_null() {
            self.spread = a.get("spread").as_num(0.3).clamp(0.0, std::f64::consts::PI);
        }
        self.v = v3(&a.get("v"), self.v);
        self.g = v3(&a.get("g"), self.g);
        self.speed = num2(&a.get("speed"), self.speed);
        if !a.get("life").is_null() {
            let l = num2(&a.get("life"), self.life);
            self.life = (l.0.max(1e-3), l.1.max(l.0.max(1e-3)));
        }
        self.size = num2(&a.get("size"), self.size);
        if !a.get("edge").is_null() {
            self.edge = a.get("edge").as_num(0.25).clamp(0.0, 1.0);
        }
        if !a.get("near").is_null() {
            self.near = a.get("near").as_num(0.15).max(0.0);
        }
        if !a.get("sway").is_null() {
            self.sway = a.get("sway").as_num(0.0).max(0.0);
        }
        if !a.get("swayHz").is_null() {
            self.sway_hz = a.get("swayHz").as_num(0.05);
        }
        if adding || !a.get("color").is_null() {
            self.c0 = [col[0], col[1], col[2], self.c0[3]];
            if a.get("colorEnd").is_null() {
                self.c1 = [col[0], col[1], col[2], self.c1[3]];
            }
        }
        if !a.get("colorEnd").is_null() {
            let c = color(&a.get("colorEnd"), [1.0; 3]);
            self.c1 = [c[0], c[1], c[2], self.c1[3]];
        }
        if !a.get("alpha").is_null() {
            let al = num2(&a.get("alpha"), (self.c0[3], self.c1[3]));
            self.c0[3] = al.0.clamp(0.0, 1.0);
            self.c1[3] = al.1.clamp(0.0, 1.0);
        }
        if !a.get("bright").is_null() {
            self.bright = a.get("bright").as_num(1.0).max(0.0);
        }
        if let Json::Str(b) = a.get("blend") {
            self.add = b == "add";
        }
        if !a.get("time").is_null() {
            let t = a.get("time").as_num(0.0);
            self.timed = true;
            self.to_time(t);
        }
        if adding || self.count != count || self.seed != seed {
            self.rnd = randoms(self.count, self.seed);
        }
    }

    fn to_time(&mut self, t: f64) {
        let dt = t - self.time;
        for k in 0..3 {
            self.drift[k] += self.v[k] * dt;
        }
        self.time = t;
    }

    /// The frames' time (seconds) unless the game sets it.
    pub fn advance(&mut self, dt: f64) {
        if !self.timed {
            self.to_time(self.time + dt);
        }
    }

    pub fn count(&self) -> usize {
        self.count
    }

    /// The random numbers on the GPU (`PSTRIDE` a particle).
    pub fn randoms(&self) -> Rc<GMesh> {
        self.rnd.clone()
    }

    /// particles.vs's `rg_pu` for the object at `pos` (the world).
    pub fn uniforms(&self, pos: V3) -> [f32; PU] {
        let mut u = [0f32; PU];
        let tau = std::f64::consts::TAU;
        let phase = (self.time * self.sway_hz * tau).rem_euclid(tau);
        let (a, b): (V3, f64) = if self.stream { (self.dir, self.spread) } else { (self.bx, 0.0) };
        // field: where the box's corner is in the drifting particles' pattern (in f64:
        // far from the origin the place is big)
        let off: V3 = if self.stream {
            self.v
        } else {
            [0, 1, 2].map(|k| (self.drift[k] - pos[k] + self.bx[k] * 0.5).rem_euclid(self.bx[k]))
        };
        let vals: [f64; PU] = [
            if self.stream { 1.0 } else { 0.0 }, self.time, self.count as f64, if self.add { 1.0 } else { 0.0 },
            a[0], a[1], a[2], b,
            off[0], off[1], off[2], self.sway,
            self.speed.0, self.speed.1, self.life.0, self.life.1,
            self.g[0], self.g[1], self.g[2], phase,
            self.size.0, self.size.1, self.edge, self.near,
            self.c0[0], self.c0[1], self.c0[2], self.c0[3],
            self.c1[0], self.c1[1], self.c1[2], self.c1[3],
            self.bright, 0.0, 0.0, 0.0,
            0.0, 0.0, 0.0, 0.0,
        ];
        for (d, v) in u.iter_mut().zip(vals.iter()) {
            *d = *v as f32;
        }
        u
    }

    /// The particles as puffs (x, y, z from `pos`, radius, alpha, brightness:
    /// six numbers each) where there is no GPU path: what particles.vs works
    /// out, at most `CPU_MAX` of them (every n-th), in the object's colour.
    pub fn puffs(&self, pos: V3) -> Vec<f64> {
        let u = self.uniforms(pos);
        let step = self.count.div_ceil(CPU_MAX).max(1);
        let r = &self.rnd.data;
        let mut out = Vec::new();
        let smooth = |a: f64, b: f64, x: f64| {
            let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let tau = std::f64::consts::TAU;
        for i in (0..self.count).step_by(step) {
            let q = &r[i * PSTRIDE..(i + 1) * PSTRIDE];
            let q: Vec<f64> = q.iter().map(|x| *x as f64).collect();
            let (mut p, k, size, mut alpha);
            if !self.stream {
                p = [0, 1, 2].map(|j| (q[j] * self.bx[j] + u[8 + j] as f64).rem_euclid(self.bx[j]) - self.bx[j] * 0.5);
                k = q[3];
                size = self.size.0 + (self.size.1 - self.size.0) * q[4];
                let m = (0..3).map(|j| p[j].abs() * 2.0 / self.bx[j]).fold(0.0, f64::max);
                alpha = 1.0 - smooth(1.0 - self.edge.max(1e-3), 1.0, m);
            } else {
                let life = self.life.0 + (self.life.1 - self.life.0) * q[0];
                let age = (self.time + q[1] * life).rem_euclid(life);
                if self.time - age < 0.0 {
                    continue;
                }
                k = age / life;
                let ct = 1.0 - q[2] * (1.0 - self.spread.cos());
                let st = (1.0 - ct * ct).max(0.0).sqrt();
                let ph = q[3] * tau;
                let d = self.dir;
                let a: V3 = if d[1].abs() < 0.99 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
                let x = norm(cross(a, d));
                let y = cross(d, x);
                let sp = self.speed.0 + (self.speed.1 - self.speed.0) * q[4];
                let vel = [0, 1, 2].map(|j| (d[j] * ct + (x[j] * ph.cos() + y[j] * ph.sin()) * st) * sp + self.v[j]);
                p = [0, 1, 2].map(|j| vel[j] * age + 0.5 * self.g[j] * age * age);
                size = self.size.0 + (self.size.1 - self.size.0) * k;
                alpha = smooth(0.0, 0.08, k) * (1.0 - smooth(0.85, 1.0, k));
            }
            let phase = u[19] as f64;
            p[0] += self.sway * (phase + q[5] * tau).sin();
            p[2] += self.sway * (phase + q[6] * tau).sin();
            alpha *= self.c0[3] + (self.c1[3] - self.c0[3]) * k;
            if alpha < 0.004 {
                continue;
            }
            let lum = |c: &[f64; 4]| 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
            let base = lum(&self.c0).max(1e-3);
            let bright = self.bright * (lum(&self.c0) + (lum(&self.c1) - lum(&self.c0)) * k) / base;
            out.extend_from_slice(&[p[0], p[1], p[2], size, alpha, bright]);
        }
        out
    }
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn norm(a: V3) -> V3 {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    if l > 1e-12 { [a[0] / l, a[1] / l, a[2] / l] } else { [0.0, 0.0, 1.0] }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_stays_in_its_box_and_put_in_the_world() {
        let a = rg_core::json::parse(r#"{ "count": 200, "box": [4, 2, 4], "v": [0, -0.5, 0], "edge": 0 }"#);
        let mut p = Particles::new(&a, [1.0; 3]);
        let at = |p: &Particles, pos: V3| p.puffs(pos);
        let first = at(&p, [0.0; 3]);
        assert_eq!(first.len() / 6, 200);
        for f in first.chunks_exact(6) {
            assert!(f[0].abs() <= 2.0 && f[1].abs() <= 1.0 && f[2].abs() <= 2.0, "{:?}", f);
        }
        // the box moved by less than its size: the particles still inside are where they were
        let moved = at(&p, [0.5, 0.0, 0.0]);
        let world = |v: &[f64], dx: f64| -> Vec<[i64; 3]> { v.chunks_exact(6).map(|f| [((f[0] + dx) * 1e4) as i64, (f[1] * 1e4) as i64, (f[2] * 1e4) as i64]).collect() };
        let (w0, w1) = (world(&first, 0.0), world(&moved, 0.5));
        let same = w0.iter().filter(|q| w1.contains(q)).count();
        assert!(same > 150, "{}", same);
        // the drift: a second later they are half a unit lower
        p.advance(1.0);
        let later = at(&p, [0.0; 3]);
        let inside = first.chunks_exact(6).zip(later.chunks_exact(6)).filter(|(a, b)| a[1] > -0.4 && ((a[1] - 0.5) - b[1]).abs() < 1e-6).count();
        assert!(inside > 100, "{}", inside);
    }

    #[test]
    fn a_stream_is_born_from_its_place_and_lives_its_life() {
        let a = rg_core::json::parse(r#"{ "mode": "stream", "count": 100, "dir": [0, 1, 0], "spread": 0, "speed": 1, "life": 2 }"#);
        let mut p = Particles::new(&a, [1.0; 3]);
        // at the start none has been born
        assert!(p.puffs([0.0; 3]).is_empty());
        p.advance(1.0);
        let at1 = p.puffs([0.0; 3]);
        // about half born in the first second, all going straight up at 1 a second
        assert!(at1.len() / 6 > 30 && at1.len() / 6 < 70, "{}", at1.len() / 6);
        for f in at1.chunks_exact(6) {
            assert!(f[0].abs() < 1e-9 && f[2].abs() < 1e-9 && f[1] >= 0.0 && f[1] <= 1.0, "{:?}", f);
        }
        // the game's time: back to the start, none again
        p.set(&rg_core::json::parse(r#"{ "time": 0 }"#), [1.0; 3], false);
        assert!(p.puffs([0.0; 3]).is_empty());
        p.advance(5.0);
        assert_eq!(p.time, 0.0);
    }
}
