// SPDX-License-Identifier: AGPL-3.0-or-later
//! A layer of clouds with thickness: `rg.three("clouds", { … })`. The game says
//! where the layer is in its world (a point on the ground, up and east there,
//! the ground's radius) and what the sky is like; every frame this is turned
//! into the numbers a host that paints with GL casts its rays by
//! (`Scene::cloudv`, crates/rg_gl/src/clouds.rs, shaders/clouds/march.fs).
//!
//! The layer's own frame is x east, y up, z = east x up (south), in the
//! world's units (metres for a game at 1:1). The clouds' pattern is fixed to
//! the ground: `origin` may be given again every frame in a world that moves
//! with the eye.

use rg_core::json::Json;

type V3 = [f64; 3];
fn dot(a: V3, b: V3) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn norm(a: V3) -> V3 {
    let l = dot(a, a).sqrt();
    if l < 1e-12 { [0.0, 1.0, 0.0] } else { [a[0] / l, a[1] / l, a[2] / l] }
}

/// Floats of `describe` (rg_gl clouds.rs `DESC`).
pub const DESC: usize = 69;
/// The sky's map repeats every MAP x scale; the wide weather over it every 5 of them.
const MAP: f64 = 25600.0;

#[derive(Clone, Debug)]
pub struct CloudLayer {
    pub visible: bool,
    origin: V3,
    up: V3,
    east: V3,
    radius: f64,
    base: f64,
    top: f64,
    range: f64,
    cover: f64,
    density: f64,
    scale: f64,
    opacity: f64,
    sun: Option<V3>,
    sun_color: V3,
    sky: V3,
    ground: V3,
    haze: V3,
    haze_distance: f64,
    shadow: f64,
    split: f64,
    res: f64,
    steps: f64,
    dither: f64,
    high: (f64, f64),
    drift: [f64; 2],
    spots: [[f64; 4]; 4],
}

fn vec3(v: &Json, d: V3) -> V3 {
    match v {
        Json::Arr(a) if a.len() >= 3 => [a[0].as_num(d[0]), a[1].as_num(d[1]), a[2].as_num(d[2])],
        _ => d,
    }
}

/// A light's colour: "#rrggbb" and the like, or [r, g, b] where 1 is white (over 1: brighter).
fn light(v: &Json, d: V3) -> V3 {
    match v {
        Json::Null => d,
        Json::Arr(_) => vec3(v, d),
        _ => crate::scene3d::color(v, d),
    }
}

impl Default for CloudLayer {
    fn default() -> Self {
        CloudLayer {
            visible: true,
            origin: [0.0; 3],
            up: [0.0, 1.0, 0.0],
            east: [1.0, 0.0, 0.0],
            radius: 0.0,
            base: 800.0,
            top: 2100.0,
            range: 70000.0,
            cover: 0.3,
            density: 0.02,
            scale: 1.0,
            opacity: 1.0,
            sun: None,
            sun_color: [1.25, 1.2, 1.1],
            sky: [0.62, 0.68, 0.78],
            ground: [0.5, 0.52, 0.55],
            haze: [0.7, 0.79, 0.9],
            haze_distance: 35000.0,
            shadow: 0.5,
            split: 0.0,
            res: 0.0,
            steps: 0.0,
            dither: 1.0,
            high: (0.0, 0.0),
            drift: [0.0; 2],
            spots: [[0.0; 4]; 4],
        }
    }
}

impl CloudLayer {
    /// `rg.three("clouds", a)`: the keys given change, the others stay.
    pub fn command(&mut self, a: &Json) {
        let num = |k: &str, d: f64| a.get(k).as_num(d);
        self.origin = vec3(&a.get("origin"), self.origin);
        self.up = vec3(&a.get("up"), self.up);
        self.east = vec3(&a.get("east"), self.east);
        self.radius = num("radius", self.radius).max(0.0);
        self.base = num("base", self.base);
        self.top = num("top", self.top).max(self.base + 1.0);
        self.range = num("range", self.range).max(100.0);
        self.cover = num("cover", self.cover).clamp(0.0, 1.0);
        self.density = num("density", self.density).max(0.0);
        self.scale = num("scale", self.scale).clamp(0.05, 50.0);
        self.opacity = num("opacity", self.opacity).clamp(0.0, 1.0);
        match a.get("sun") {
            Json::Arr(v) if v.len() >= 3 => self.sun = Some(norm(vec3(&a.get("sun"), [0.0, 1.0, 0.0]))),
            Json::Bool(false) => self.sun = None,
            _ => {}
        }
        self.sun_color = light(&a.get("sunColor"), self.sun_color);
        self.sky = light(&a.get("sky"), self.sky);
        self.ground = light(&a.get("ground"), self.ground);
        self.haze = light(&a.get("haze"), self.haze);
        self.haze_distance = num("hazeDistance", self.haze_distance).max(1.0);
        self.shadow = num("shadow", self.shadow).clamp(0.0, 1.0);
        self.split = num("split", self.split).max(0.0);
        self.res = num("res", self.res).clamp(0.0, 1.0);
        self.steps = num("steps", self.steps).clamp(0.0, 200.0);
        self.dither = num("dither", self.dither).clamp(0.0, 1.0);
        let hi = a.get("high");
        if let Json::Bool(false) = hi {
            self.high = (0.0, 0.0);
        } else if !hi.is_null() {
            self.high = (hi.get("height").as_num(self.high.0).max(0.0), hi.get("amount").as_num(if self.high.1 > 0.0 { self.high.1 } else { 0.5 }).clamp(0.0, 1.0));
        }
        if let Json::Arr(v) = a.get("drift") {
            if v.len() >= 2 {
                self.drift = [v[0].as_num(0.0), v[1].as_num(0.0)];
            }
        }
        if let Json::Arr(v) = a.get("spots") {
            self.spots = [[0.0; 4]; 4];
            for (i, sp) in v.iter().take(4).enumerate() {
                if let Json::Arr(q) = sp {
                    if q.len() >= 3 {
                        self.spots[i] = [q[0].as_num(0.0), q[1].as_num(0.0), q[2].as_num(0.0).max(0.0), q.get(3).map(|x| x.as_num(0.3)).unwrap_or(0.3)];
                    }
                }
            }
        }
        if !a.get("visible").is_null() {
            self.visible = !matches!(a.get("visible"), Json::Bool(false));
        }
    }

    /// The layer's axes in the world: east, up, south.
    fn axes(&self) -> (V3, V3, V3) {
        let up = norm(self.up);
        let e = sub(self.east, [up[0] * dot(self.east, up), up[1] * dot(self.east, up), up[2] * dot(self.east, up)]);
        let e = if dot(e, e) < 1e-12 { norm(cross(up, [0.0, 0.0, 1.0])) } else { norm(e) };
        (e, up, cross(e, up))
    }

    /// The numbers the host casts its rays by (DESC floats): `at`: where the scene's
    /// see-through triangles start (the clouds are laid before them); the camera `cam`
    /// with its right, up and forward `r`, `u`, `f`, its focal length and centre in the
    /// view's units, the view `w` x `h`; `dn`, `df`: the scene's depth goes by 1/z
    /// between them; `sun`: the way to the scene's sun (when the layer has none of its
    /// own); `vr`: for a headset's eye (a coarser picture, fewer steps, unless given).
    ///
    /// 0 at | 1 res | 2 steps | 3 r | 6 u | 9 f (in the layer's frame) | 12 w, h, cx, cy |
    /// 16 focal | 17 the eye in the sky's map x, its height, z | 20 the eye from the
    /// origin x, z, 1 / 2 radius | 23 base, top, the high layer's height, range | 27 sun |
    /// 30 the sun's colour | 33 sky | 36 ground | 39 haze | 42 cover, density, scale,
    /// opacity | 46 haze a metre | 47 shadow | 48 split | 49 dn | 50 df | 51 dither |
    /// 52 the high layer's amount | 53 four spots: x, z from the eye, radius, amount
    #[allow(clippy::too_many_arguments)]
    pub fn describe(&self, at: usize, cam: V3, r: V3, u: V3, f: V3, focal: f64, cx: f64, cy: f64, w: f64, h: f64, dn: f64, df: f64, sun: V3, vr: bool) -> Vec<f32> {
        if !self.visible || self.opacity <= 0.0 || self.cover <= 0.0 {
            return Vec::new();
        }
        let (ax, ay, az) = self.axes();
        let into = |v: V3| [dot(v, ax), dot(v, ay), dot(v, az)];
        let e = into(sub(cam, self.origin));
        let wrap = MAP * self.scale * 5.0;
        let sun = into(norm(self.sun.unwrap_or(sun)));
        let mut d: Vec<f64> = Vec::with_capacity(DESC);
        d.push(at as f64);
        d.push(if self.res > 0.0 { self.res } else if vr { 0.3 } else { 0.5 });
        d.push(if self.steps > 0.0 { self.steps } else if vr { 48.0 } else { 72.0 });
        d.extend_from_slice(&into(r));
        d.extend_from_slice(&into(u));
        d.extend_from_slice(&into(f));
        d.extend_from_slice(&[w, h, cx, cy, focal]);
        d.extend_from_slice(&[(e[0] + self.drift[0]).rem_euclid(wrap), e[1], (e[2] + self.drift[1]).rem_euclid(wrap)]);
        d.extend_from_slice(&[e[0], e[2], if self.radius > 0.0 { 0.5 / self.radius } else { 0.0 }]);
        d.extend_from_slice(&[self.base, self.top, self.high.0, self.range]);
        d.extend_from_slice(&sun);
        d.extend_from_slice(&self.sun_color);
        d.extend_from_slice(&self.sky);
        d.extend_from_slice(&self.ground);
        d.extend_from_slice(&self.haze);
        d.extend_from_slice(&[self.cover, self.density, self.scale, self.opacity]);
        d.extend_from_slice(&[1.0 / self.haze_distance, self.shadow, self.split, dn, df, self.dither, if self.high.0 > 0.0 { self.high.1 } else { 0.0 }]);
        for sp in self.spots.iter() {
            d.extend_from_slice(&[sp[0] - e[0], sp[1] - e[2], sp[2], sp[3]]);
        }
        debug_assert_eq!(d.len(), DESC);
        d.iter().map(|x| *x as f32).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(text: &str) -> CloudLayer {
        let mut c = CloudLayer::default();
        c.command(&rg_core::json::parse(text));
        c
    }

    #[test]
    fn the_layer_is_described_in_its_own_frame() {
        // a world turned as Solar Pilot's pad (east = -z, south = x), the eye 1 km east and 3 km up
        let c = layer(r#"{"origin":[10,20,30],"up":[0,1,0],"east":[0,0,-1],"radius":6371000,"base":750,"top":2000,"cover":0.3,"spots":[[500,0,400,0.3]],"split":150}"#);
        let d = c.describe(60, [10.0, 3020.0, -970.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0], 500.0, 320.0, 180.0, 640.0, 360.0, 0.2, 2000.0, [0.0, 1.0, 0.0], false);
        assert_eq!(d.len(), DESC);
        assert_eq!(d[0], 60.0);
        // the eye: 1000 east, 3000 up, 0 south
        assert_eq!(&d[17..20], &[1000.0, 3000.0, 0.0]);
        assert_eq!(&d[20..22], &[1000.0, 0.0]);
        // the camera looks east: forward is the layer's x; its right (the world's x) is south
        assert_eq!(&d[9..12], &[1.0, 0.0, 0.0]);
        assert_eq!(&d[3..6], &[0.0, 0.0, 1.0]);
        assert_eq!(&d[23..25], &[750.0, 2000.0]);
        assert_eq!(d[48], 150.0);
        // the spot 500 m east of the origin is 500 m west of the eye
        assert_eq!(&d[53..57], &[-500.0, 0.0, 400.0, 0.3]);
        // a headset's eye: a coarser picture
        let v = c.describe(0, [0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0], 500.0, 320.0, 180.0, 640.0, 360.0, 0.2, 2000.0, [0.0, 1.0, 0.0], true);
        assert!(v[1] < d[1] && v[2] < d[2]);
    }

    #[test]
    fn the_map_wraps_and_a_hidden_layer_is_nothing() {
        let mut c = layer(r#"{"cover":0.4}"#);
        let far = c.describe(0, [300000.0, 100.0, -5.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0], 500.0, 0.0, 0.0, 1.0, 1.0, 0.2, 2000.0, [0.0, 1.0, 0.0], false);
        assert!(far[17] >= 0.0 && far[17] < 128000.0 && far[19] >= 0.0 && far[19] < 128000.0, "{:?}", &far[17..20]);
        // (the height's curve is by the true offset)
        assert_eq!(far[20], 300000.0);
        c.command(&rg_core::json::parse(r#"{"visible":false}"#));
        assert!(c.describe(0, [0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0], 500.0, 0.0, 0.0, 1.0, 1.0, 0.2, 2000.0, [0.0, 1.0, 0.0], false).is_empty());
    }
}
