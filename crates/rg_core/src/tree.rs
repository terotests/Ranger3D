// SPDX-License-Identifier: AGPL-3.0-or-later
//! Procedural trees: branches grown level by level from a seed, with leaves
//! on the last level. A port of EZ-Tree by Daniel Greenheck
//! (https://github.com/dgreenheck/ez-tree, MIT licence: see `LICENCE_EZ_TREE`)
//! into Ranger's Rust subset: the same options and seed grow the same tree as
//! the original (crates/rg_core/tests/tree.rs compares them), and a tree
//! saved as JSON from its editor can be given as it is (`TreeOptions::read`).
//!
//! `grow` makes the skeleton (all random numbers are drawn there), `mesh`
//! turns it into triangles as finely as asked, so that one tree has any
//! number of coarser forms of the same shape. No pictures and no GPU here:
//! rg3d's tree.rs hands the triangles to the scene.
//!
//! Not ported: the trellis.

#[allow(unused_imports)]
use ranger::prelude::*;

use crate::json::Json;

/// EZ-Tree's licence, which goes with this port.
pub const LICENCE_EZ_TREE: &str = "MIT License. Copyright (c) 2024 Daniel Greenheck. Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the \"Software\"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions: The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software. THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.";

const PI: f64 = 3.141592653589793;

// ---------------------------------------------------------------------------
// Vectors and turns, worked out as three.js does (Euler angles in XYZ order)

#[derive(Clone)]
pub struct P3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[derive(Clone)]
struct Quat {
    x: f64,
    y: f64,
    z: f64,
    w: f64,
}

fn p3(x: f64, y: f64, z: f64) -> P3 {
    P3 { x: x, y: y, z: z }
}

fn unit(v: &P3) -> P3 {
    let l = (v.x * v.x + v.y * v.y + v.z * v.z).sqrt();
    if l == 0.0 {
        return p3(0.0, 0.0, 0.0);
    }
    p3(v.x / l, v.y / l, v.z / l)
}

fn lerp3(a: &P3, b: &P3, t: f64) -> P3 {
    p3(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t)
}

fn quat_of_euler(e: &P3) -> Quat {
    let c1 = (e.x / 2.0).cos();
    let c2 = (e.y / 2.0).cos();
    let c3 = (e.z / 2.0).cos();
    let s1 = (e.x / 2.0).sin();
    let s2 = (e.y / 2.0).sin();
    let s3 = (e.z / 2.0).sin();
    Quat {
        x: s1 * c2 * c3 + c1 * s2 * s3,
        y: c1 * s2 * c3 - s1 * c2 * s3,
        z: c1 * c2 * s3 + s1 * s2 * c3,
        w: c1 * c2 * c3 - s1 * s2 * s3,
    }
}

fn quat_of_axis(a: &P3, angle: f64) -> Quat {
    let s = (angle / 2.0).sin();
    Quat { x: a.x * s, y: a.y * s, z: a.z * s, w: (angle / 2.0).cos() }
}

fn quat_mul(a: &Quat, b: &Quat) -> Quat {
    Quat {
        x: a.x * b.w + a.w * b.x + a.y * b.z - a.z * b.y,
        y: a.y * b.w + a.w * b.y + a.z * b.x - a.x * b.z,
        z: a.z * b.w + a.w * b.z + a.x * b.y - a.y * b.x,
        w: a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
    }
}

/// v turned by q
fn turn(q: &Quat, v: &P3) -> P3 {
    let tx = 2.0 * (q.y * v.z - q.z * v.y);
    let ty = 2.0 * (q.z * v.x - q.x * v.z);
    let tz = 2.0 * (q.x * v.y - q.y * v.x);
    p3(v.x + q.w * tx + q.y * tz - q.z * ty, v.y + q.w * ty + q.z * tx - q.x * tz, v.z + q.w * tz + q.x * ty - q.y * tx)
}

fn clamp1(v: f64) -> f64 {
    if v > 1.0 {
        return 1.0;
    }
    if v < -1.0 {
        return -1.0;
    }
    v
}

fn euler_of_quat(q: &Quat) -> P3 {
    let x2 = q.x + q.x;
    let y2 = q.y + q.y;
    let z2 = q.z + q.z;
    let m11 = 1.0 - (q.y * y2 + q.z * z2);
    let m12 = q.x * y2 - q.w * z2;
    let m13 = q.x * z2 + q.w * y2;
    let m22 = 1.0 - (q.x * x2 + q.z * z2);
    let m23 = q.y * z2 - q.w * x2;
    let m32 = q.y * z2 + q.w * x2;
    let m33 = 1.0 - (q.x * x2 + q.y * y2);
    let ey = clamp1(m13).asin();
    if m13.abs() < 0.9999999 {
        return p3((-m23).atan2(m33), ey, (-m12).atan2(m11));
    }
    p3(m32.atan2(m22), ey, 0.0)
}

/// From a to b by t the shorter way round (three.js `slerp`).
fn quat_slerp(a: &Quat, b: &Quat, t: f64) -> Quat {
    let mut c = a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w;
    let mut bx = b.x;
    let mut by = b.y;
    let mut bz = b.z;
    let mut bw = b.w;
    if c < 0.0 {
        bx = -bx;
        by = -by;
        bz = -bz;
        bw = -bw;
        c = -c;
    }
    let mut s = 1.0 - t;
    let mut u = t;
    let near = c >= 0.9995;
    if !near {
        let th = c.acos();
        let sn = th.sin();
        s = (s * th).sin() / sn;
        u = (u * th).sin() / sn;
    }
    let x = a.x * s + bx * u;
    let y = a.y * s + by * u;
    let z = a.z * s + bz * u;
    let w = a.w * s + bw * u;
    if !near {
        return Quat { x: x, y: y, z: z, w: w };
    }
    let l = (x * x + y * y + z * z + w * w).sqrt();
    Quat { x: x / l, y: y / l, z: z / l, w: w / l }
}

// ---------------------------------------------------------------------------
// The random numbers of EZ-Tree (multiply with carry, two 32-bit halves)

fn wrap32(v: i64) -> i64 {
    let mut r = v % 4294967296;
    if r < 0 {
        r = r + 4294967296;
    }
    if r >= 2147483648 {
        r = r - 4294967296;
    }
    r
}

/// the low 16 bits of a signed 32-bit number, and the rest shifted down (its sign kept)
fn low16(v: i64) -> i64 {
    let r = v % 65536;
    if r < 0 {
        return r + 65536;
    }
    r
}

struct TreeRng {
    w: i64,
    z: i64,
}

impl TreeRng {
    fn start(seed: i64) -> TreeRng {
        TreeRng { w: wrap32(123456789 + seed), z: wrap32(987654321 - seed) }
    }

    /// The next number in 0 <= n < 1.
    fn next(&mut self) -> f64 {
        let zl = low16(self.z);
        let zh = (self.z - zl) / 65536;
        self.z = wrap32(36969 * zl + zh);
        let wl = low16(self.w);
        let wh = (self.w - wl) / 65536;
        self.w = wrap32(18000 * wl + wh);
        let mut r = low16(self.z) * 65536 + low16(self.w);
        if r >= 4294967296 {
            r = r - 4294967296;
        }
        (r as f64) / 4294967296.0
    }

    fn between(&mut self, max: f64, min: f64) -> f64 {
        let n = self.next();
        (max - min) * n + min
    }

    /// 0 .. n - 1 in a random order.
    fn shuffled(&mut self, n: i64) -> Vec<i64> {
        let mut a: Vec<i64> = Vec::new();
        let mut i: i64 = 0;
        while i < n {
            a.push(i);
            i = i + 1;
        }
        let mut k = n - 1;
        while k > 0 {
            let r = (self.next() * ((k + 1) as f64)).floor() as i64;
            let t = a[k as usize];
            a[k as usize] = a[r as usize];
            a[r as usize] = t;
            k = k - 1;
        }
        a
    }
}

// ---------------------------------------------------------------------------
// Options

/// What a tree is grown from; the names and units are EZ-Tree's. The lists
/// have a number for each branch level, 0 the trunk.
#[derive(Clone)]
pub struct TreeOptions {
    pub seed: i64,
    /// a conifer: the trunk goes to the top, branches shorter the higher they are
    pub evergreen: bool,
    /// levels of branches after the trunk (0..3)
    pub levels: i64,
    /// a branch's angle from its parent (degrees)
    pub angle: Vec<f64>,
    /// branches on each branch of the level
    pub children: Vec<f64>,
    /// how crooked
    pub gnarliness: Vec<f64>,
    pub length: Vec<f64>,
    /// the trunk's radius; the others' as a share of the parent's there
    pub radius: Vec<f64>,
    /// rings along a branch, corners round it
    pub sections: Vec<f64>,
    pub segments: Vec<f64>,
    /// where on the parent the first branch is (0..1)
    pub start: Vec<f64>,
    pub taper: Vec<f64>,
    pub twist: Vec<f64>,
    /// a pull on the branches' way (up: towards the light; negative: away from it)
    pub force_x: f64,
    pub force_y: f64,
    pub force_z: f64,
    pub force: f64,
    /// the bark's kind and colour (0xrrggbb), its picture's repeats round a unit of radius
    pub bark: String,
    pub bark_tint: i64,
    pub bark_scale: f64,
    /// the leaves' kind and colour
    pub leaf: String,
    pub leaf_tint: i64,
    /// two crossed squares a leaf
    pub leaf_double: bool,
    pub leaf_angle: f64,
    /// leaves a branch of the last level
    pub leaf_count: i64,
    pub leaf_start: f64,
    pub leaf_size: f64,
    pub leaf_variance: f64,
}

fn four(a: f64, b: f64, c: f64, d: f64) -> Vec<f64> {
    let mut v: Vec<f64> = Vec::new();
    v.push(a);
    v.push(b);
    v.push(c);
    v.push(d);
    v
}

/// `{ "0": 7, "1": 5 }` or `[7, 5]` over the numbers there are
fn read_four(j: &Json, old: &Vec<f64>) -> Vec<f64> {
    let mut v: Vec<f64> = old.clone();
    let items = j.items();
    if items.len() > 0 {
        let mut i: usize = 0;
        while i < items.len() && i < 4 {
            v[i] = items[i].as_num(v[i]);
            i = i + 1;
        }
        return v;
    }
    v[0] = j.get("0").as_num(v[0]);
    v[1] = j.get("1").as_num(v[1]);
    v[2] = j.get("2").as_num(v[2]);
    v[3] = j.get("3").as_num(v[3]);
    v
}

impl TreeOptions {
    /// EZ-Tree's defaults.
    pub fn new() -> TreeOptions {
        TreeOptions {
            seed: 0,
            evergreen: false,
            levels: 3,
            angle: four(0.0, 70.0, 60.0, 60.0),
            children: four(7.0, 7.0, 5.0, 0.0),
            gnarliness: four(0.15, 0.2, 0.3, 0.02),
            length: four(20.0, 20.0, 10.0, 1.0),
            radius: four(1.5, 0.7, 0.7, 0.7),
            sections: four(12.0, 10.0, 8.0, 6.0),
            segments: four(8.0, 6.0, 4.0, 3.0),
            start: four(0.0, 0.4, 0.3, 0.3),
            taper: four(0.7, 0.7, 0.7, 0.7),
            twist: four(0.0, 0.0, 0.0, 0.0),
            force_x: 0.0,
            force_y: 1.0,
            force_z: 0.0,
            force: 0.01,
            bark: "oak".to_string(),
            bark_tint: 0xffffff,
            bark_scale: 1.0,
            leaf: "oak".to_string(),
            leaf_tint: 0xffffff,
            leaf_double: true,
            leaf_angle: 10.0,
            leaf_count: 1,
            leaf_start: 0.0,
            leaf_size: 2.5,
            leaf_variance: 0.7,
        }
    }

    /// Takes what an EZ-Tree JSON (a preset, or its editor's export) says over what is set.
    pub fn read(&mut self, j: &Json) {
        self.seed = j.get("seed").as_num(self.seed as f64) as i64;
        let ty = j.get("type").as_str();
        if ty.len() > 0 {
            self.evergreen = ty == "evergreen";
        }
        let b = j.get("branch");
        self.levels = b.get("levels").as_num(self.levels as f64) as i64;
        if b.get("angle").items().len() > 0 {
            self.angle = read_four(&b.get("angle"), &self.angle);
        } else {
            self.angle[1] = b.get("angle").get("1").as_num(self.angle[1]);
            self.angle[2] = b.get("angle").get("2").as_num(self.angle[2]);
            self.angle[3] = b.get("angle").get("3").as_num(self.angle[3]);
        }
        self.children = read_four(&b.get("children"), &self.children);
        self.gnarliness = read_four(&b.get("gnarliness"), &self.gnarliness);
        self.length = read_four(&b.get("length"), &self.length);
        self.radius = read_four(&b.get("radius"), &self.radius);
        self.sections = read_four(&b.get("sections"), &self.sections);
        self.segments = read_four(&b.get("segments"), &self.segments);
        self.start = read_four(&b.get("start"), &self.start);
        self.taper = read_four(&b.get("taper"), &self.taper);
        self.twist = read_four(&b.get("twist"), &self.twist);
        let f = b.get("force");
        self.force = f.get("strength").as_num(self.force);
        let d = f.get("direction");
        self.force_x = d.get("x").as_num(self.force_x);
        self.force_y = d.get("y").as_num(self.force_y);
        self.force_z = d.get("z").as_num(self.force_z);
        let k = j.get("bark");
        let kt = k.get("type").as_str();
        if kt.len() > 0 {
            self.bark = kt;
        }
        self.bark_tint = k.get("tint").as_num(self.bark_tint as f64) as i64;
        self.bark_scale = k.get("textureScale").get("x").as_num(self.bark_scale);
        let l = j.get("leaves");
        let lt = l.get("type").as_str();
        if lt.len() > 0 {
            self.leaf = lt;
        }
        self.leaf_tint = l.get("tint").as_num(self.leaf_tint as f64) as i64;
        let bb = l.get("billboard").as_str();
        if bb.len() > 0 {
            self.leaf_double = bb != "single";
        }
        self.leaf_angle = l.get("angle").as_num(self.leaf_angle);
        self.leaf_count = l.get("count").as_num(self.leaf_count as f64) as i64;
        self.leaf_start = l.get("start").as_num(self.leaf_start);
        self.leaf_size = l.get("size").as_num(self.leaf_size);
        self.leaf_variance = l.get("sizeVariance").as_num(self.leaf_variance);
        self.tidy();
    }

    /// Numbers a tree can be grown from (a typing error must not grow for ever).
    fn tidy(&mut self) {
        if self.levels < 0 {
            self.levels = 0;
        }
        if self.levels > 3 {
            self.levels = 3;
        }
        let mut i: usize = 0;
        while i < 4 {
            self.children[i] = self.children[i].floor().max(0.0).min(200.0);
            self.sections[i] = self.sections[i].floor().max(1.0).min(64.0);
            self.segments[i] = self.segments[i].floor().max(3.0).min(32.0);
            i = i + 1;
        }
        if self.leaf_count < 0 {
            self.leaf_count = 0;
        }
        if self.leaf_count > 200 {
            self.leaf_count = 200;
        }
    }
}

// ---------------------------------------------------------------------------
// The skeleton

#[derive(Clone)]
struct Section {
    origin: P3,
    turn: P3,
    radius: f64,
}

/// A branch waiting to be grown.
#[derive(Clone)]
struct Bud {
    origin: P3,
    turn: P3,
    length: f64,
    radius: f64,
    level: i64,
    sections: i64,
    segments: i64,
}

struct Branch {
    sections: Vec<Section>,
    segments: i64,
    base: f64,
}

struct Leaf {
    origin: P3,
    turn: P3,
    size: f64,
}

/// A place between two sections of a branch.
struct Spot {
    origin: P3,
    turn: P3,
    radius: f64,
}

/// A grown tree: its branches and leaves, not yet triangles.
pub struct Tree {
    pub options: TreeOptions,
    branches: Vec<Branch>,
    leaves: Vec<Leaf>,
}

/// How finely a tree is made into triangles (EZ-Tree's LOD detail).
#[derive(Clone)]
pub struct TreeDetail {
    /// every n:th ring along the branches (the first and last always)
    pub section_step: i64,
    /// the corners round a branch times this (at least 3)
    pub segment_scale: f64,
    /// every n:th leaf, each this much bigger
    pub leaf_step: i64,
    pub leaf_scale: f64,
    /// one square a leaf even where the tree has two
    pub leaf_single: bool,
    /// branches thinner than this at their start are left out (0: none)
    pub min_radius: f64,
}

impl TreeDetail {
    pub fn full() -> TreeDetail {
        TreeDetail { section_step: 1, segment_scale: 1.0, leaf_step: 1, leaf_scale: 1.0, leaf_single: false, min_radius: 0.0 }
    }
}

/// Triangles: three numbers a corner in `verts` and `normals`, two in `uvs`
/// (v up a leaf; EZ-Tree's 0 / 1 from ring to ring on bark), three corners a
/// triangle in `tris`.
pub struct TreeMesh {
    pub verts: Vec<f64>,
    pub normals: Vec<f64>,
    pub uvs: Vec<f64>,
    pub tris: Vec<i64>,
    /// bark: how far along its branch a corner is, in repeats of a square picture
    pub along: Vec<f64>,
    /// bark: the branch's radius at a corner
    pub radii: Vec<f64>,
}

impl TreeMesh {
    fn empty() -> TreeMesh {
        TreeMesh { verts: Vec::new(), normals: Vec::new(), uvs: Vec::new(), tris: Vec::new(), along: Vec::new(), radii: Vec::new() }
    }

    fn corner(&mut self, p: &P3, n: &P3, u: f64, v: f64) {
        self.verts.push(p.x);
        self.verts.push(p.y);
        self.verts.push(p.z);
        self.normals.push(n.x);
        self.normals.push(n.y);
        self.normals.push(n.z);
        self.uvs.push(u);
        self.uvs.push(v);
    }

    fn tri(&mut self, a: i64, b: i64, c: i64) {
        self.tris.push(a);
        self.tris.push(b);
        self.tris.push(c);
    }
}

fn copy_section(s: &Section) -> Section {
    Section { origin: s.origin.clone(), turn: s.turn.clone(), radius: s.radius }
}

/// The place at `at` (0..1) along a branch.
fn spot_at(sections: &Vec<Section>, at: f64) -> Spot {
    let last = (sections.len() as i64) - 1;
    let n = last as f64;
    let mut i = (at * n).floor() as i64;
    if i > last {
        i = last;
    }
    if i < 0 {
        i = 0;
    }
    let mut k = i + 1;
    if k > last {
        k = last;
    }
    let a = copy_section(&sections[i as usize]);
    let b = copy_section(&sections[k as usize]);
    let t = (at - (i as f64) / n) / (1.0 / n);
    let qa = quat_of_euler(&a.turn);
    let qb = quat_of_euler(&b.turn);
    // (from b towards a, as the original has it: its trees are kept as they are)
    let q = quat_slerp(&qb, &qa, t);
    Spot { origin: lerp3(&a.origin, &b.origin, t), turn: euler_of_quat(&q), radius: (1.0 - t) * a.radius + t * b.radius }
}

/// The way of something that leaves a branch at `angle` degrees, `round` round it.
fn turn_off(parent: &P3, angle: f64, round: f64) -> P3 {
    let q1 = quat_of_axis(&p3(1.0, 0.0, 0.0), angle / (180.0 / PI));
    let q2 = quat_of_axis(&p3(0.0, 1.0, 0.0), round);
    let q3 = quat_of_euler(parent);
    let q21 = quat_mul(&q2, &q1);
    euler_of_quat(&quat_mul(&q3, &q21))
}

/// Grows a tree.
pub fn grow(options: &TreeOptions) -> Tree {
    let mut o = options.clone();
    o.tidy();
    let mut rng = TreeRng::start(o.seed);
    let mut t = Tree { options: o.clone(), branches: Vec::new(), leaves: Vec::new() };
    let mut buds: Vec<Bud> = Vec::new();
    buds.push(Bud {
        origin: p3(0.0, 0.0, 0.0),
        turn: p3(0.0, 0.0, 0.0),
        length: o.length[0],
        radius: o.radius[0],
        level: 0,
        sections: o.sections[0] as i64,
        segments: o.segments[0] as i64,
    });
    let mut at: usize = 0;
    while at < buds.len() {
        let bud = buds[at].clone();
        at = at + 1;
        let sections = grow_branch(&o, &bud, &mut rng);
        let end = copy_section(&sections[sections.len() - 1]);
        if !o.evergreen {
            // a broadleaf's branch goes on from its end
            if bud.level < o.levels {
                let next = bud.level + 1;
                buds.push(Bud {
                    origin: end.origin.clone(),
                    turn: end.turn.clone(),
                    length: o.length[next as usize],
                    radius: end.radius,
                    level: next,
                    sections: bud.sections,
                    segments: bud.segments,
                });
            } else {
                add_leaf(&o, &mut t, &end.origin, &end.turn, &mut rng);
            }
        }
        if bud.level == o.levels {
            grow_leaves(&o, &mut t, &sections, &mut rng);
        } else {
            grow_children(&o, &mut buds, &sections, bud.level, &mut rng);
        }
        t.branches.push(Branch { sections: sections, segments: bud.segments, base: bud.radius });
    }
    t
}

fn grow_branch(o: &TreeOptions, bud: &Bud, rng: &mut TreeRng) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    let mut origin = bud.origin.clone();
    let mut way = bud.turn.clone();
    let count = bud.sections as f64;
    let step = bud.length / count;
    let lv = bud.level as usize;
    let target = unit(&p3(o.force_x, o.force_y, o.force_z));
    let up = p3(0.0, 1.0, 0.0);
    let mut i: i64 = 0;
    while i <= bud.sections {
        let along = (i as f64) / count;
        let mut radius = bud.radius;
        if i == bud.sections && bud.level == o.levels {
            radius = 0.001;
        } else if o.evergreen {
            radius = radius * (1.0 - along);
        } else {
            radius = radius * (1.0 - o.taper[lv] * along);
        }
        sections.push(Section { origin: origin.clone(), turn: way.clone(), radius: radius });
        let d = turn(&quat_of_euler(&way), &p3(0.0, step, 0.0));
        origin = p3(origin.x + d.x, origin.y + d.y, origin.z + d.z);

        // crooked: more so the thinner
        let g = (1.0 / radius.sqrt()).max(1.0) * o.gnarliness[lv];
        way.x = way.x + rng.between(g, -g);
        way.z = way.z + rng.between(g, -g);
        let mut q = quat_mul(&quat_of_euler(&way), &quat_of_axis(&up, o.twist[lv]));

        // towards the force (away from it below 0), never past it
        let u = turn(&q, &up);
        let ax = p3(u.y * target.z - u.z * target.y, u.z * target.x - u.x * target.z, u.x * target.y - u.y * target.x);
        let s = (ax.x * ax.x + ax.y * ax.y + ax.z * ax.z).sqrt();
        if s > 0.000001 {
            let full = s.atan2(u.x * target.x + u.y * target.y + u.z * target.z);
            let by = (o.force / radius).min(full).max(-full);
            q = quat_mul(&quat_of_axis(&p3(ax.x / s, ax.y / s, ax.z / s), by), &q);
        }
        way = euler_of_quat(&q);
        i = i + 1;
    }
    sections
}

fn grow_children(o: &TreeOptions, buds: &mut Vec<Bud>, sections: &Vec<Section>, parent: i64, rng: &mut TreeRng) {
    let count = o.children[parent as usize] as i64;
    let level = parent + 1;
    let lv = level as usize;
    let round = rng.next();
    let from = o.start[lv];
    let step = (1.0 - from) / (count as f64);
    let slots = rng.shuffled(count);
    let mut i: i64 = 0;
    while i < count {
        let at = from + ((i as f64) + rng.next()) * step;
        let s = spot_at(sections, at);
        let jitter = rng.between(0.5, -0.5);
        let angle = 2.0 * PI * (round + ((slots[i as usize] as f64) + jitter) / (count as f64));
        let mut length = o.length[lv];
        if o.evergreen {
            length = length * (1.0 - at);
        }
        buds.push(Bud {
            origin: s.origin.clone(),
            turn: turn_off(&s.turn, o.angle[lv], angle),
            length: length,
            radius: o.radius[lv] * s.radius,
            level: level,
            sections: o.sections[lv] as i64,
            segments: o.segments[lv] as i64,
        });
        i = i + 1;
    }
}

fn grow_leaves(o: &TreeOptions, t: &mut Tree, sections: &Vec<Section>, rng: &mut TreeRng) {
    let count = o.leaf_count;
    let round = rng.next();
    let step = (1.0 - o.leaf_start) / (count as f64);
    let slots = rng.shuffled(count);
    let mut i: i64 = 0;
    while i < count {
        let at = o.leaf_start + ((i as f64) + rng.next()) * step;
        let s = spot_at(sections, at);
        let jitter = rng.between(0.5, -0.5);
        let angle = 2.0 * PI * (round + ((slots[i as usize] as f64) + jitter) / (count as f64));
        let way = turn_off(&s.turn, o.leaf_angle, angle);
        add_leaf(o, t, &s.origin, &way, rng);
        i = i + 1;
    }
}

fn add_leaf(o: &TreeOptions, t: &mut Tree, origin: &P3, way: &P3, rng: &mut TreeRng) {
    let size = o.leaf_size * (1.0 + rng.between(o.leaf_variance, -o.leaf_variance));
    t.leaves.push(Leaf { origin: origin.clone(), turn: way.clone(), size: size });
}

// ---------------------------------------------------------------------------
// Triangles

impl Tree {
    pub fn branch_count(&self) -> i64 {
        self.branches.len() as i64
    }

    pub fn leaf_count(&self) -> i64 {
        self.leaves.len() as i64
    }

    /// The bark's triangles (fronts anticlockwise).
    pub fn bark_mesh(&self, d: &TreeDetail) -> TreeMesh {
        let mut m = TreeMesh::empty();
        let step = d.section_step.max(1);
        let mut bi: usize = 0;
        while bi < self.branches.len() {
            let b = &self.branches[bi];
            bi = bi + 1;
            if b.base < d.min_radius {
                continue;
            }
            let round = ((b.segments as f64) * d.segment_scale + 0.5).floor().max(3.0);
            let n = round as i64;
            // whole repeats of the picture round the branch
            let wraps = (b.base * self.options.bark_scale + 0.5).floor().max(1.0);
            let tile = (2.0 * PI * b.base / wraps).max(0.000001);
            let first = (m.verts.len() / 3) as i64;
            let last = (b.sections.len() as i64) - 1;
            let seg = seg_length(&b.sections);
            let mut rings: i64 = 0;
            let mut i: i64 = 0;
            while i <= last {
                let s = &b.sections[i as usize];
                let q = quat_of_euler(&s.turn);
                let along = seg * (i as f64) / tile;
                let mut v = 0.0;
                if rings % 2 == 1 {
                    v = 1.0;
                }
                let mut j: i64 = 0;
                while j <= n {
                    // (the last corner is the first again, with the picture's other side)
                    let a = 2.0 * PI * ((j % n) as f64) / round;
                    let dir = turn(&q, &p3(a.cos(), 0.0, a.sin()));
                    let p = p3(s.origin.x + dir.x * s.radius, s.origin.y + dir.y * s.radius, s.origin.z + dir.z * s.radius);
                    m.corner(&p, &dir, (j as f64) / round * wraps, v);
                    m.along.push(along);
                    m.radii.push(s.radius);
                    j = j + 1;
                }
                rings = rings + 1;
                if i == last {
                    break;
                }
                i = (i + step).min(last);
            }
            let w = n + 1;
            let mut r: i64 = 0;
            while r < rings - 1 {
                let mut j: i64 = 0;
                while j < n {
                    let v1 = first + r * w + j;
                    m.tri(v1, v1 + w, v1 + 1);
                    m.tri(v1 + 1, v1 + w, v1 + w + 1);
                    j = j + 1;
                }
                r = r + 1;
            }
        }
        m
    }

    /// The leaves' squares (one or two crossed a leaf), to be seen from both
    /// sides, the normals rounded over each leaf.
    pub fn leaf_mesh(&self, d: &TreeDetail) -> TreeMesh {
        let mut m = TreeMesh::empty();
        let step = d.leaf_step.max(1) as usize;
        let mut sides = 1;
        if self.options.leaf_double && !d.leaf_single {
            sides = 2;
        }
        let mut li: usize = 0;
        if self.options.leaf_size <= 0.0 {
            // a bare tree
            return m;
        }
        while li < self.leaves.len() {
            let l = &self.leaves[li];
            li = li + step;
            let q = quat_of_euler(&l.turn);
            let size = l.size * d.leaf_scale;
            let n = turn(&q, &p3(0.0, 0.0, 1.0));
            let mut side = 0;
            while side < sides {
                let mut across = p3(size / 2.0, 0.0, 0.0);
                if side == 1 {
                    across = p3(0.0, 0.0, -size / 2.0);
                }
                let c = turn(&q, &across);
                let h = turn(&q, &p3(0.0, size, 0.0));
                let first = (m.verts.len() / 3) as i64;
                m.leaf_corner(&l.origin, &n, &p3(h.x - c.x, h.y - c.y, h.z - c.z), 0.0, 1.0);
                m.leaf_corner(&l.origin, &n, &p3(-c.x, -c.y, -c.z), 0.0, 0.0);
                m.leaf_corner(&l.origin, &n, &c, 1.0, 0.0);
                m.leaf_corner(&l.origin, &n, &p3(h.x + c.x, h.y + c.y, h.z + c.z), 1.0, 1.0);
                m.tri(first, first + 1, first + 2);
                m.tri(first, first + 2, first + 3);
                side = side + 1;
            }
        }
        m
    }
}

/// the length between two rings of a branch
fn seg_length(s: &Vec<Section>) -> f64 {
    if s.len() < 2 {
        return 0.0;
    }
    let a = &s[0].origin;
    let b = &s[1].origin;
    let x = b.x - a.x;
    let y = b.y - a.y;
    let z = b.z - a.z;
    (x * x + y * y + z * z).sqrt()
}

impl TreeMesh {
    fn leaf_corner(&mut self, origin: &P3, n: &P3, off: &P3, u: f64, v: f64) {
        let p = p3(origin.x + off.x, origin.y + off.y, origin.z + off.z);
        let r = unit(&p3(n.x + off.x, n.y + off.y, n.z + off.z));
        self.corner(&p, &r, u, v);
    }
}
