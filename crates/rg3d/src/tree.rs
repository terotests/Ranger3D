// SPDX-License-Identifier: AGPL-3.0-or-later
//! Trees in the scene: `rg.three("add", { shape: "tree", preset: "oak" })`.
//!
//! The tree is grown by rg_core's tree.rs (a port of EZ-Tree, MIT); here its
//! triangles become GPU meshes, bark and leaves in one, in five levels of
//! detail, and one object can stand in many places (a forest): each place is
//! an instance with its own level, so trees alike and as far off are one draw.
//! The pictures are drawn by rg_gl (treetex.rs), so a game brings no files.
//!
//! ```text
//! rg.three("add", { id, shape: "tree", x, y, z, ry, scale…,
//!   preset: "oak",           // rg_core tree_presets.rs: ash aspen birch bush maple oak pine
//!                            // scots_pine spruce, EZ-Tree's own by size too: oak_small oak_medium oak_large …
//!   seed: 7,                 // another tree of the kind
//!   height: 12,              // units (default: the kind's own in metres)
//!   leaves: true | false | 0..1,   // none in winter; a share of them
//!   leafColor, barkColor,    // default: the kind's own
//!   leaf, bark,              // another kind's picture: oak ash birch aspen maple pine spruce; oak birch aspen pine
//!   leafTexture, barkTexture,      // a game's own pictures (a sprig with alpha, its foot at the bottom middle; a tile)
//!   options: { branch: {…}, leaves: {…} },   // EZ-Tree's options over the preset's (its editor's JSON as it is)
//!   places: [[x, y, z, turn, scale, tint?], …],   // where it stands, from the object's own place (turn: radians)
//!   wind: 1,                 // how much the scene's wind moves it
//!   detail: "high" | "medium" | "low" })     // the finest level used
//! rg.three("scene", { wind: 0.5 | { x, z, strength } })   // 0 still, 1 a fresh wind (0.4)
//! ```
//!
//! `set` takes places, wind, tint, visible and the object's place, turn and scale.
//! A host that draws no GPU meshes gets the coarsest level face by face, its
//! leaves as plain diamonds.

use rg_core::json::Json;
use rg_core::tree::{grow, Tree, TreeDetail, TreeMesh, TreeOptions};
use rg_core::tree_presets::tree_preset;
use rg_shader::gpu::{GMesh, GSTRIDE};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};

type V3 = [f64; 3];

/// The names of the engine's own pictures (rg_gl treetex.rs `TREE_PICTURE`).
const PICTURE: &str = "rg:tree/";

/// Below this many units across on the screen (the tree's ball) the next level is drawn.
const LEVEL_PX: [f64; 4] = [520.0, 230.0, 90.0, 34.0];

fn detail(level: usize) -> TreeDetail {
    let mut d = TreeDetail::full();
    let (step, seg, leaf, scale, single, min) = match level {
        0 => return d,
        1 => (2, 0.75, 2, 1.28, false, 0.0),
        2 => (3, 0.5, 3, 1.8, true, 0.12),
        3 => (6, 0.34, 9, 2.6, true, 0.35),
        _ => (12, 0.25, 32, 4.4, true, 0.9),
    };
    d.section_step = step;
    d.segment_scale = seg;
    d.leaf_step = leaf;
    d.leaf_scale = scale;
    d.leaf_single = single;
    d.min_radius = min;
    d
}

/// What the trees alike share: the levels' corners on the GPU, and the
/// coarsest one's faces for the CPU (picking, hosts without GPU meshes).
pub struct Grown {
    pub levels: Vec<Rc<GMesh>>,
    pub verts: Vec<V3>,
    pub faces: Vec<Vec<usize>>,
    pub cols: Vec<V3>,
    /// the ball round the tree in its own units
    pub mid: V3,
    pub reach: f64,
    /// its height in its own units
    pub height: f64,
}

/// Where one of the object's trees stands.
pub struct Place {
    /// (one number for the same tree in both eyes)
    pub uid: u64,
    pub pos: V3,
    pub turn: f64,
    pub scale: f64,
    pub tint: V3,
    /// the level it was last drawn in
    pub level: usize,
}

/// A "tree" object.
pub struct Trees {
    pub grown: Rc<Grown>,
    pub places: Vec<Place>,
    pub leaf: String,
    pub bark: String,
    /// 1: the bark's picture is the engine's (shade and normal), 0: a game's (colours)
    pub own_bark: bool,
    pub wind: f64,
    pub finest: usize,
}

thread_local! {
    /// the trees grown and still in use, by what they were grown from
    static GROWN: RefCell<HashMap<String, Weak<Grown>>> = RefCell::new(HashMap::new());
}

/// A kind's leaf colour, times which its picture's shade is seen.
fn leaf_color(kind: &str) -> V3 {
    let c = match kind {
        "oak" => 0x5f8a34,
        "birch" => 0x86ad45,
        "aspen" => 0x8db04c,
        "maple" => 0x5c9436,
        "pine" => 0x5d8450,
        "spruce" => 0x41693a,
        _ => 0x6f9a3e,
    };
    rgb(c)
}

fn bark_color(kind: &str) -> V3 {
    rgb(match kind {
        "birch" => 0xc9c4ba,
        "aspen" => 0xc9cbb4,
        "pine" => 0xb07a55,
        _ => 0x9a8672,
    })
}

/// A preset's height in metres when the game gives none.
fn metres(name: &str) -> f64 {
    let base = match name.split('_').next().unwrap_or("") {
        "bush" => 1.8,
        "ash" => 14.0,
        "aspen" => 13.0,
        "birch" => 13.0,
        "maple" => 11.0,
        "scots" | "spruce" => 17.0,
        "pine" => 14.0,
        _ => 11.0,
    };
    base * if name.ends_with("_small") { 0.55 } else if name.ends_with("_large") { 1.5 } else { 1.0 }
}

fn rgb(c: i64) -> V3 {
    [((c >> 16) & 255) as f64 / 255.0, ((c >> 8) & 255) as f64 / 255.0, (c & 255) as f64 / 255.0]
}

fn times(a: V3, b: V3) -> V3 {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}

fn at(v: &[f64], i: usize) -> V3 {
    [v[i * 3], v[i * 3 + 1], v[i * 3 + 2]]
}

fn unit(v: V3) -> V3 {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-12);
    [v[0] / l, v[1] / l, v[2] / l]
}

/// The crown's shape: the leaves' middle and reach each way, for their light.
struct Crown {
    mid: V3,
    size: V3,
    top: f64,
    out: f64,
}

/// Smooth waves over the space, about -1..1.
fn waves(p: V3) -> f64 {
    ((p[0] * 1.7 + p[1] * 0.6 + 1.3).sin() + (p[1] * 1.1 - p[2] * 1.9 + 4.1).sin() + (p[2] * 1.3 + p[0] * 0.8 - p[1] * 1.7).sin()) / 2.2
}

/// A bark corner where it stands on a trunk that is not a turned pole: swellings
/// and hollows, and the foot wider where the roots begin. And whether it is the trunk's.
fn uneven(p: V3, n: V3, r: f64, top: f64) -> (V3, bool) {
    let k = 1.0 / r.max(top * 0.004);
    let mut by = r * 0.055 * waves([p[0] * k, p[1] * k * 0.45, p[2] * k]);
    let trunk = (p[0] * p[0] + p[2] * p[2]).sqrt() < r * 1.6 + top * 0.02;
    if trunk && p[1] < top * 0.12 {
        // (five roots, more or less)
        let a = p[2].atan2(p[0]);
        let low = (-(p[1].max(0.0) / (top * 0.022)).powi(2)).exp();
        by += r * low * (0.30 + 0.16 * (a * 5.0 + 0.8 * (a * 2.0).sin()).sin());
    }
    ([p[0] + n[0] * by, p[1] + n[1] * by, p[2] + n[2] * by], trunk)
}

/// One level's corners for the GPU: (lib/tree.glsl) the place, the normal,
/// how the wind moves it, the colour, the place on the picture, the sun that gets in.
fn corners(bark: &TreeMesh, leaf: &TreeMesh, k: f64, crown: &Crown, bark_col: &dyn Fn(f64, bool) -> V3, leaf_col: V3) -> Vec<f32> {
    let mut data: Vec<f32> = Vec::with_capacity((bark.tris.len() + leaf.tris.len()) * GSTRIDE);
    let inside = |p: V3| -> f64 {
        // 0 the crown's middle .. 1 its skin
        let d = [(p[0] - crown.mid[0]) / crown.size[0], (p[1] - crown.mid[1]) / crown.size[1], (p[2] - crown.mid[2]) / crown.size[2]];
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
    };
    let mut put = |p: V3, n: V3, loose: f64, c: V3, u: f64, v: f64, sun: f64| {
        let out = ((p[0] * p[0] + p[2] * p[2]).sqrt() / crown.out).min(1.0);
        let w = [(p[1] / crown.top).clamp(0.0, 1.0), out, loose];
        for x in [p[0] * k, p[1] * k, p[2] * k, n[0], n[1], n[2], w[0], w[1], w[2], c[0], c[1], c[2], u, v, sun, 0.0] {
            data.push(x as f32);
        }
    };
    for &i in bark.tris.iter() {
        let i = i as usize;
        let n = at(&bark.normals, i);
        let (p, trunk) = uneven(at(&bark.verts, i), n, bark.radii[i], crown.top);
        // the wood in the crown stands in its shade, the foot by the ground a little too
        let shade = if inside(p) < 1.0 && leaf.verts.len() > 0 { 0.62 } else { 1.0 };
        let foot = 0.72 + 0.28 * (p[1] / crown.top * 14.0).clamp(0.0, 1.0);
        put(p, n, 0.0, times(bark_col((p[1] / crown.top).clamp(0.0, 1.0), trunk), [shade * foot; 3]), -bark.uvs[i * 2], bark.along[i], shade);
    }
    for t in leaf.tris.iter() {
        let i = *t as usize;
        let q = i / 4;
        // a leaf's own shade of the colour
        let r = |k: u32| ((q as u32).wrapping_mul(2654435761).wrapping_add(k.wrapping_mul(0x9e3779b9)) >> 16) as u8 as f64 / 255.0 - 0.5;
        let foot = at(&leaf.verts, q * 4 + 1);
        let deep = inside(foot).min(1.15) / 1.15;
        let ao = 0.40 + 0.60 * deep * deep;
        let low = 0.80 + 0.20 * ((foot[1] - crown.mid[1]) / crown.size[1] * 0.5 + 0.5).clamp(0.0, 1.0);
        let (a, b) = (1.0 + 0.22 * r(1), 0.14 * r(2));
        let c = times(leaf_col, [ao * low * a * (1.0 + b), ao * low * a, ao * low * a * (1.0 - b)]);
        // the crown is lit as a whole more than leaf by leaf
        let p = at(&leaf.verts, i);
        let o = unit([(p[0] - crown.mid[0]) / crown.size[0], (p[1] - crown.mid[1]) / crown.size[1] + 0.15, (p[2] - crown.mid[2]) / crown.size[2]]);
        let n = at(&leaf.normals, i);
        let n = unit([n[0] * 0.45 + o[0], n[1] * 0.45 + o[1], n[2] * 0.45 + o[2]]);
        let (u, v) = (leaf.uvs[i * 2], leaf.uvs[i * 2 + 1]);
        put(p, n, v, c, 1.0 + u, 1.0 - v, 0.35 + 0.65 * deep);
    }
    data
}

fn crown_of(tree: &Tree) -> Crown {
    let m = tree.leaf_mesh(&TreeDetail::full());
    let b = tree.bark_mesh(&TreeDetail::full());
    let src = if m.verts.is_empty() { &b.verts } else { &m.verts };
    let n = (src.len() / 3).max(1);
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for i in 0..n {
        for k in 0..3 {
            lo[k] = lo[k].min(src[i * 3 + k]);
            hi[k] = hi[k].max(src[i * 3 + k]);
        }
    }
    let top = b.verts.chunks(3).chain(m.verts.chunks(3)).map(|p| p[1]).fold(1e-6, f64::max);
    let out = src.chunks(3).map(|p| (p[0] * p[0] + p[2] * p[2]).sqrt()).fold(1e-6, f64::max);
    Crown {
        mid: [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0],
        size: [0, 1, 2].map(|k| ((hi[k] - lo[k]) / 2.0).max(1e-3)),
        top,
        out,
    }
}

fn grown(o: &TreeOptions, height: f64, bark_col: V3, aged: &str, leaf_col: V3, finest: usize) -> Grown {
    let tree = grow(o);
    let crown = crown_of(&tree);
    let k = height / crown.top;
    // the bark's colour by its height: an old foot is greyer
    let by_height = |y: f64, trunk: bool| -> V3 {
        let mix = |a: V3, b: V3, t: f64| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t.clamp(0.0, 1.0));
        match aged {
            // a Scots pine's trunk: grey brown thick bark below, thin orange above
            "pine" if trunk => mix(times(bark_col, [0.80, 0.98, 1.25]), bark_col, (y - 0.12) / 0.38),
            "birch" if trunk => mix(times(bark_col, [0.62, 0.60, 0.57]), bark_col, y / 0.045),
            _ => bark_col,
        }
    };
    let mut levels = Vec::new();
    for l in 0..=LEVEL_PX.len() {
        // (a level finer than is ever drawn is not made)
        let d = detail(l.max(finest));
        let data = if l < finest { Vec::new() } else { corners(&tree.bark_mesh(&d), &tree.leaf_mesh(&d), k, &crown, &by_height, leaf_col) };
        levels.push(Rc::new(GMesh { id: crate::scene3d::next_gen(), data }));
    }
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for c in levels[finest].data.chunks(GSTRIDE) {
        for k in 0..3 {
            lo[k] = lo[k].min(c[k] as f64);
            hi[k] = hi[k].max(c[k] as f64);
        }
    }
    let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
    let reach = levels[finest].data.chunks(GSTRIDE).map(|c| (0..3).map(|k| (c[k] as f64 - mid[k]).powi(2)).sum::<f64>()).fold(0.0, f64::max).sqrt();
    // the CPU's: the bark's triangles, a diamond a leaf
    let d = detail(3);
    let (b, m) = (tree.bark_mesh(&d), tree.leaf_mesh(&d));
    let size = |v: V3| [v[0] * k, v[1] * k, v[2] * k];
    let mut verts: Vec<V3> = (0..b.verts.len() / 3).map(|i| size(at(&b.verts, i))).collect();
    let mut faces: Vec<Vec<usize>> = b.tris.chunks(3).map(|t| vec![t[0] as usize, t[1] as usize, t[2] as usize]).collect();
    let mut cols = vec![times(bark_col, [0.6; 3]); faces.len()];
    for q in 0..m.verts.len() / 12 {
        let c = [0, 1, 2, 3].map(|i| size(at(&m.verts, q * 4 + i)));
        let first = verts.len();
        for i in 0..4 {
            let (a, b) = (c[i], c[(i + 1) % 4]);
            verts.push([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0]);
        }
        faces.push((first..first + 4).collect());
        cols.push(times(leaf_col, [0.48 + 0.08 * (q % 3) as f64; 3]));
    }
    Grown { levels, verts, faces, cols, mid, reach, height }
}

fn text(a: &Json, k: &str, d: &str) -> String {
    let s = a.get(k).as_str();
    if s.is_empty() { d.to_string() } else { s }
}

fn path(dir: &str, t: &str) -> String {
    if t.starts_with('/') { t.to_string() } else { rg_core::vfs::join(dir, t) }
}

impl Trees {
    pub fn new(a: &Json, dir: &str) -> Trees {
        let name = text(a, "preset", "oak");
        let preset = tree_preset(&name);
        let mut o = TreeOptions::new();
        o.read(&rg_core::json::parse(if preset.is_empty() { "{}" } else { &preset }));
        let opt = a.get("options");
        if !opt.is_null() {
            o.read(&opt);
        }
        o.seed = a.get("seed").as_num(o.seed as f64) as i64;
        match a.get("leaves") {
            Json::Bool(false) => o.leaf_count = -1,
            Json::Num(n) => o.leaf_count = (o.leaf_count as f64 * n.clamp(0.0, 4.0)).round() as i64,
            _ => {}
        }
        let bare = o.leaf_count <= 0;
        let leaf = text(a, "leaf", &o.leaf);
        let bark = text(a, "bark", &o.bark);
        // (its colour or the kind's times what the preset says)
        let leaf_col = crate::scene3d::color(&a.get("leafColor"), times(leaf_color(&leaf), rgb(o.leaf_tint)));
        let pic = a.get("barkTexture").as_str();
        let bark_col = crate::scene3d::color(&a.get("barkColor"), if pic.is_empty() { times(bark_color(&bark), rgb(o.bark_tint)) } else { [1.0; 3] });
        let height = a.get("height").as_num(metres(&name)).clamp(1e-3, 1e6);
        let finest = match a.get("detail").as_str().as_str() { "medium" => 1, "low" => 2, _ => 0 };
        let key = format!("{}|{}|{}|{}|{:?}|{:?}|{}|{}|{}", name, opt.write(), o.seed, o.leaf_count, leaf_col, bark_col, height, finest, bark);
        let g = GROWN.with(|m| m.borrow().get(&key).and_then(|w| w.upgrade())).unwrap_or_else(|| {
            if bare {
                // (its last leaf at each branch's end is taken by its size)
                o.leaf_count = 0;
                o.leaf_size = 0.0;
            }
            let g = Rc::new(grown(&o, height, bark_col, if pic.is_empty() { &bark } else { "" }, leaf_col, finest));
            GROWN.with(|m| {
                let mut m = m.borrow_mut();
                m.retain(|_, w| w.strong_count() > 0);
                m.insert(key, Rc::downgrade(&g));
            });
            g
        });
        let lt = a.get("leafTexture").as_str();
        let mut t = Trees {
            grown: g,
            places: Vec::new(),
            leaf: if lt.is_empty() { format!("{}leaf/{}", PICTURE, leaf) } else { path(dir, &lt) },
            own_bark: pic.is_empty(),
            bark: if pic.is_empty() { format!("{}bark/{}", PICTURE, bark) } else { path(dir, &pic) },
            wind: a.get("wind").as_num(1.0).clamp(0.0, 10.0),
            finest,
        };
        t.place(&Json::Null);
        t.set(a);
        t
    }

    fn place(&mut self, v: &Json) {
        let items = v.items();
        self.places = if v.is_null() {
            vec![Place { uid: crate::scene3d::next_gen(), pos: [0.0; 3], turn: 0.0, scale: 1.0, tint: [1.0; 3], level: self.finest }]
        } else {
            items.iter().map(|p| {
                let p = p.items();
                let n = |i: usize, d: f64| p.get(i).map_or(d, |x| x.as_num(d));
                let tint = p.get(5).map_or([1.0; 3], |c| crate::scene3d::color(c, [1.0; 3]));
                Place { uid: crate::scene3d::next_gen(), pos: [n(0, 0.0), n(1, 0.0), n(2, 0.0)], turn: n(3, 0.0), scale: n(4, 1.0).max(0.0), tint, level: self.finest }
            }).collect()
        };
    }

    pub fn set(&mut self, a: &Json) {
        self.wind = a.get("wind").as_num(self.wind).clamp(0.0, 10.0);
        if let Json::Arr(_) = a.get("places") {
            self.place(&a.get("places"));
        }
    }

    /// The ball round all the places' trees, in the object's units.
    pub fn ball(&self) -> (V3, f64) {
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for p in self.places.iter() {
            let (c, r) = self.place_ball(p);
            for k in 0..3 {
                lo[k] = lo[k].min(c[k] - r);
                hi[k] = hi[k].max(c[k] + r);
            }
        }
        if self.places.is_empty() {
            return ([0.0; 3], 0.0);
        }
        let c = [0, 1, 2].map(|k| (lo[k] + hi[k]) / 2.0);
        (c, (0..3).map(|k| ((hi[k] - lo[k]) / 2.0).powi(2)).sum::<f64>().sqrt())
    }

    /// One place's tree's ball, in the object's units (a little over: the wind).
    pub fn place_ball(&self, p: &Place) -> (V3, f64) {
        let (s, c) = p.turn.sin_cos();
        let m = self.grown.mid;
        let q = [m[0] * c + m[2] * s, m[1], -m[0] * s + m[2] * c];
        ([p.pos[0] + q[0] * p.scale, p.pos[1] + q[1] * p.scale, p.pos[2] + q[2] * p.scale], self.grown.reach * p.scale * 1.05)
    }

    /// The level each place's tree is drawn in: `px` gives a ball's units across on the screen.
    pub fn pick_levels(&mut self, px: &dyn Fn(V3, f64) -> f64, margin: f64) {
        for i in 0..self.places.len() {
            let (c, r) = self.place_ball(&self.places[i]);
            self.places[i].level = crate::lod::pick(px(c, r), &LEVEL_PX, self.places[i].level, margin).max(self.finest);
        }
    }

    /// Triangles in each level (docs, tests).
    pub fn triangles(&self) -> Vec<usize> {
        self.grown.levels.iter().map(|l| l.data.len() / GSTRIDE / 3).collect()
    }
}
