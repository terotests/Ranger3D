// SPDX-License-Identifier: AGPL-3.0-or-later
//! The engine's own 3D layer: a small three.js-style scene of low-poly
//! shapes, drawn as flat-shaded polygons into the same draw stream as the
//! 2D view, under it. Being plain polygons it needs no WebGL or GPU API, so
//! it draws the same on the web canvas, the native Android canvas and a
//! Raspberry Pi. A game drives it with `rg.three(op, args)`:
//!
//! ```text
//! rg.three("scene",  { background: "#87ceeb" | ["#top", "#bottom"], fog: [near, far] | { type: "exp" | "exp2", density, height, falloff }, fogColor,
//!                      post: { bloom: true | { intensity, threshold, knee, radius }, tonemap: "aces", exposure, vignette: n | { amount, softness }, dof: { focus, range, blur }, shafts: n | { intensity, decay } },   // screen passes on a GL host (rg_gl post.rs)
//!                      ground: { y, color } })            // an endless floor at height y
//!                      shadows: true | { size, res, depth, bias } | false
//!                                     // the strongest sun casts shadows of the meshes drawn on the
//!                                     // GPU onto them (`gdraws`; a GL host): a square `size` units
//!                                     // across round the camera (30), its picture res pixels
//!                                     // square (1024), depth units deep (80), bias in shadow map
//!                                     // depth (0.002); elsewhere none
//!                      water: { surface, color, absorb: [r, g, b], scatter, caustics, causticScale, time }
//!                                     // under water (see `Water`): light and distance take each
//!                                     // colour away at its own rate (red first), sunlight
//!                                     // ripples over the faces (caustics); water: false ends it
//! rg.three("camera", { x, y, z, lookAt: [x, y, z], fov, up: [x, y, z], near })
//!                    near: the near plane in the game's units (0.05); it stays until set again
//! rg.three("light",  { id, type: "ambient" | "directional" | "point", color, intensity, x, y, z, range })
//!                    type "env": a still surrounding that objects with env > 0 mirror
//!                    (a polished hull over a moon): x, y, z the way up, color the ground
//!                    below the horizon, sky the colour above it (black), intensity
//! rg.three("add",    { id, shape: "box" | "sphere" | "cylinder" | "cone" | "plane" | "torus" | "star"
//!                             | "prism" | "roof" | "dome"     // prism: size [length (x), height, width (z)], base at y 0;
//!                             | "mesh"         // verts: [x, y, z, ...], tris: [a, b, c, ...] (counter-
//!                                               // clockwise seen from outside), colors: a 0xrrggbb a
//!                                               // triangle (else `color`), glow: the triangles drawn
//!                                               // unlit; smooth: true lights a corner (normals and
//!                                               // colours averaged, GL); a ship from RangerSpaceshipBuilder
//!                                               // src: "rocks/eros.rgm" a baked mesh file instead of
//!                                               // verts, tris and colors (`mesh_file`; part: which of
//!                                               // its meshes, 0; a lod entry { px, part } takes another)
//!                                               // or "models/wreck.glb" (.gltf) a glTF model at rest:
//!                                               // its parts are its primitives by picture, each with
//!                                               // its picture as `texture`;
//!                                               // uvs: [u, v, ...] a corner's place on `texture`
//!                             | "dust"         // as puffs with two numbers more a puff (seed, age 0…1):
//!                                               // a few lumps turning round it and drifting apart with age
//!                             | "puffs"        // soft round puffs facing the eye (smoke, a cloud):
//!                                               // set { puffs: [x, y, z, r, alpha, bright, …] }, six
//!                                               // numbers a puff, x y z from the object's place; each
//!                                               // is a few rings, fainter outwards; `color` × bright
//!                             | "burst"        // up to 20 000 sparks flung from x, y, z (burst.rs):
//!                                               // count, speed: [min, max], dir: [x, y, z] + spread
//!                                               // (half angle, radians; π or no dir: every way),
//!                                               // v: [x, y, z] added to all, g: [x, y, z] a pull,
//!                                               // gravity: { x, y, z, gm, r } a point mass (from the
//!                                               // object's place; inside r they are gone), drag,
//!                                               // life: [min, max] s, size: [start, end] (world),
//!                                               // palette: colours over a life, bright, seed;
//!                                               // streak: s (thin triangles along the motion, the
//!                                               // tail where it was s ago, fading), far: d (half
//!                                               // the size at d from the start), maxPx: the most
//!                                               // a spark's half width on the screen (40), split: n,
//!                                               // splitAt: [min, max] (share of a life),
//!                                               // splitSpeed (sparks break into n pieces);
//!                                               // set { id, time } the seconds since it went off
//!                                               // (back in time runs it again), bright;
//!                                               // look: "glow" soft glowing sprites where the host
//!                                               // draws GPU splats (else the squares), material:
//!                                               // { shader, u } a game's sprite() (rg.shader kind
//!                                               // "sprite", shaders/README.md)
//!                             | "particles"    // GPU particles (particles.rs), nothing simulated a
//!                                               // frame: count, mode: "field" (default: fill box:
//!                                               // [x, y, z] round x, y, z and stay put in the world,
//!                                               // drifting by v: [x, y, z]; edge: the share that
//!                                               // fades at the sides) or "stream" (from x, y, z in
//!                                               // dir + spread at speed: [min, max], v added, g a
//!                                               // pull, life: [min, max] s, born again), size:
//!                                               // [start, end] (a field: smallest, biggest), color,
//!                                               // colorEnd, alpha: [start, end], sway (units) and
//!                                               // swayHz, near (none nearer the eye), bright,
//!                                               // blend: "add" (light) or see-through, seed; time
//!                                               // runs with the frames unless set { time }; where
//!                                               // meshes are not drawn on the GPU: puffs in color
//!                             | "tree"         // a grown tree or a forest (tree.rs has its options):
//!                                               // preset: "oak" "birch" "spruce" …, seed, height,
//!                                               // places: [[x, y, z, turn, scale], …]; moved by
//!                                               // the scene's wind: 0..1 | { x, z, strength }
//!                             | "splats"       // a baked particle run (src: a .rgps, splats.rs): axes,
//!                                               // scale, palette (cold to hot), time; res (0.5: the
//!                                               // density picture's pixels a screen pixel, less is
//!                                               // cheaper), max (80: the biggest splat, px);
//!                                               // look: "liquid" (a lit surface) or "gas" (see-
//!                                               // through dust, density: 1.5 a splat)
//!                             | "heightfield",  // size [w (x), d (z), nx, nz], heights: (nx+1)*(nz+1) numbers,
//!                                               // row by row from -z; cells that are 0 at every corner are left out
//!                                                   // roof: the prism's two slopes only (an open gable roof);
//!                                                   // dome: a half sphere, size [r], its flat bottom at y 0
//!                      size: [..], color, x, y, z, rx, ry, rz, sx, sy, sz, detail, emissive, double,
//!                      layer,                            // -1: flat on the floor, drawn first
//!                      shiny,                            // 0..1: a glint of each light off the faces
//!                                                        // that turn it towards the camera
//!                      env,                              // 0..1: how much it mirrors the "env" light's
//!                                                        // ground and sky (polished metal)
//!                      opacity,                          // 0..1 (1): below 1 a see-through light, a flame
//!                                                        // (with layer -1 a backdrop: added at the far
//!                                                        // end, everything else is drawn over it)
//!                      wy,                               // a turn round world y after rx, ry, rz
//!                      blur,                             // out of focus: how soft, in thousandths of a
//!                                                        // radian on the screen (2 is a little, 6 a lot);
//!                                                        // solid objects, a host that paints with GL
//!                                                        // (`btris`); elsewhere drawn sharp
//!                      material: { shader, u },          // a game's mesh() hook per pixel (rg.shader kind
//!                                                        // "mesh", shaders/README.md; `mtris`)
//!                      texture: "img/rust.jpg",          // a picture on the mesh by its corners' places
//!                                                        // (uvs, a mesh file's, a heightfield's 0..1);
//!                                                        // GL hosts sample it per pixel (`mtris`), the
//!                                                        // others colour each face by it (PNG, baseline
//!                                                        // JPEG; picture.rs); "" takes it off (also "set")
//!                      textureRepeat: [u, v],            // the places times these (1, 1): tiles the picture
//!                      uvOffset: [u, v],                 // added to the places after the repeat (0, 0)
//!                      uvMode: "world",                  // the picture by the world's places, not the
//!                                                        // corners': each face on the side it looks most
//!                                                        // to (walls across and down, roofs x, z),
//!                                                        // textureRepeat then tiles a unit; no places
//!                                                        // needed (a box); GL hosts' GPU meshes, elsewhere
//!                                                        // the corners' places ("" back to those)
//!                      tint: "#ffcc88" | [r, g, b],      // the colours and picture times this (1, 1, 1);
//!                                                        // objects alike but for tint and uvOffset are
//!                                                        // still one GPU draw (one mesh, instances)
//!                      normalMap: "img/rust_n.png",      // the surface's small bumps by the same places
//!                                                        // (OpenGL convention: green up); the sun and
//!                                                        // lamps light them per pixel on the GPU path
//!                                                        // (`gdraws`), elsewhere the mesh is drawn
//!                                                        // smooth; "" takes it off (also "set")
//!                      normalScale: 1,                   // how much the map tilts the normal (0..)
//!                      group })                          // objects of one group (a house) are sorted
//!                                                        // as one thing by the group's middle, and by
//!                                                        // layer only among themselves
//! rg.three("set",    { id, x, y, z, rx, ry, rz, wy, sx, sy, sz, color, visible, shiny, opacity, blur, tint, uvOffset,
//!                      heights,                          // a heightfield's new heights
//!                      puffs })                          // a "puffs" object's puffs (one call for all)
//! rg.three("remove", { id })
//! rg.three("clear")
//! rg.three("globe",  { regions, lon, lat, r, colors, … })   // a map globe, see globe.rs
//! rg.three("planet", { id, x, y, z, r, spin, tilt, glowing, remove,  // a globe in the scene, in
//!                      regions, ocean, land, colors, bands, … })      // perspective (globe.rs's options)
//!                      texture: "img/earth.jpg"   // a map of the surface (equirectangular,
//!                                                 // longitude -180…180, north up): hosts that
//!                                                 // can draw it (web, phone, screenshots) do,
//!                                                 // others draw the regions
//!                      flow: 1, flowTime: t       // the cloud bands drift: 1 = Jupiter's winds
//!                                                 // (0.3 for a calmer giant), t the planet's
//!                                                 // time in seconds (the game's clock, warp
//!                                                 // and all), set each frame
//!                      turbulence: 1              // the clouds morph (a rolling warp of the
//!                                                 // picture, EVG's smoke); default: as `flow`
//!                      material: { shader: "lava", u: { glow: 2 } }
//!                                                 // a game's surface shader (rg.shader kind
//!                                                 // "surface", shaders/README.md), t = flowTime
//!                      vortices: [{ lat, lon, r, ell, turns, depth }]
//!                                                 // storms turning in the clouds (at most 4):
//!                                                 // middle and radius in degrees, width /
//!                                                 // height, turns an hour of flowTime
//!                                                 // (+ counter-clockwise from outside), how
//!                                                 // much the middle turns (0..1)
//! rg.three("space",  { sun: [x, y, z], stars })   // the light of the planets; a sky of `stars` stars
//! ```
//!
//! Planets are drawn after the sky (and stars), far ones first, and before
//! the shapes, so a ship flying near a planet stays in front of it.
//!
//! With a GL host (`gl` set: WebGL on the web, GLES on Android) the scene goes
//! out as depth-tested triangles instead (`tris`, see `render`): every pixel
//! shows the nearest face, so parts never show through each other. The host
//! draws them under the 2D view. Scenes with a globe, planets or stars still
//! use the painter path below.
//!
//! Faces are sorted far to near (painter's algorithm) and the ones facing
//! away are skipped, so solid convex shapes look right; a big flat floor is
//! the `ground` of the scene rather than one huge face that would sort badly.

use crate::draw::DrawStream;
use rg_core::json::Json;
use rg_shader::gpu::{GDraw, GMesh, GENV, GHEAD, GLIGHTS, GSTRIDE};
use std::rc::Rc;

type V3 = [f64; 3];

/// Meshes up to this many numbers (about 1 000 triangles) are looked for
/// among the others (`shared_gmesh`): a big one is seldom repeated, and an
/// animated sea, made anew each frame, would pay for hashing it each time.
const SHARE_MAX: usize = 48 * 1024;

/// The depth range `dn`…`df` in powers of two (dn rounded down, df up),
/// keeping the last frame's `prev` while it still holds the range and is
/// at most 4 times wider at either end: a range fitted anew each frame
/// moved every surface's depth a little each frame and each eye, and close
/// surfaces took turns in front. At most 2 of the 24 depth bits are lost.
fn steady_range(prev: (f64, f64), dn: f64, df: f64) -> (f64, f64) {
    let n = if prev.0 > 0.0 && prev.0 <= dn && prev.0 * 4.0 >= dn { prev.0 } else { dn.log2().floor().exp2() };
    let f = if prev.1 >= df && prev.1 <= df * 4.0 { prev.1 } else { df.log2().ceil().exp2() };
    (n, f.max(n * 2.0))
}

fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn add(a: V3, b: V3) -> V3 { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
fn mul(a: V3, k: f64) -> V3 { [a[0] * k, a[1] * k, a[2] * k] }
fn dot(a: V3, b: V3) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn norm(a: V3) -> V3 {
    let l = dot(a, a).sqrt();
    if l < 1e-12 { [0.0, 0.0, 0.0] } else { mul(a, 1.0 / l) }
}

/// Floats a corner of `Scene::mtris`.
pub const MSTRIDE: usize = 27;
/// Floats of `Scene::menv`.
pub const MENV: usize = 24;

/// A material's `u` ({ heat: 0.8, tint: [1, 0.5, 0.2] }) as the draw stream
/// carries it: "heat=0.8;tint=1,0.5,0.2" (names of letters, digits and _,
/// 1 to 4 numbers; anything else is left out).
pub(crate) fn uniforms_text(u: &[rg_core::json::JsonMember]) -> String {
    let mut out = String::new();
    for m in u {
        let name = &m.key;
        if name.is_empty() || name.len() > 32 || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            continue;
        }
        let nums: Vec<f64> = match &m.value {
            Json::Num(n) => vec![*n],
            Json::Bool(b) => vec![if *b { 1.0 } else { 0.0 }],
            Json::Arr(v) => v.iter().map(|x| x.as_num(0.0)).collect(),
            _ => continue,
        };
        if nums.is_empty() || nums.len() > 4 || !nums.iter().all(|n| n.is_finite()) {
            continue;
        }
        if !out.is_empty() {
            out.push(';');
        }
        out.push_str(name);
        out.push('=');
        out.push_str(&nums.iter().map(|n| format!("{}", *n as f32)).collect::<Vec<_>>().join(","));
    }
    out
}

/// "#rgb", "#rrggbb", a number 0xrrggbb, or "rgb(r,g,b)" as 0..1 channels.
pub fn color(v: &Json, fallback: V3) -> V3 {
    if let Json::Num(n) = v {
        let n = *n as i64;
        return [((n >> 16) & 255) as f64 / 255.0, ((n >> 8) & 255) as f64 / 255.0, (n & 255) as f64 / 255.0];
    }
    let s = v.as_str();
    let s = s.trim();
    if let Some(h) = s.strip_prefix('#') {
        let hex = |t: &str| i64::from_str_radix(t, 16).unwrap_or(0) as f64;
        if h.len() == 3 {
            let d: Vec<String> = h.chars().map(|c| format!("{}{}", c, c)).collect();
            return [hex(&d[0]) / 255.0, hex(&d[1]) / 255.0, hex(&d[2]) / 255.0];
        }
        if h.len() >= 6 {
            return [hex(&h[0..2]) / 255.0, hex(&h[2..4]) / 255.0, hex(&h[4..6]) / 255.0];
        }
    }
    if let Some(inner) = s.strip_prefix("rgb(").or_else(|| s.strip_prefix("rgba(")) {
        let p: Vec<f64> = inner.trim_end_matches(')').split(',').map(|x| x.trim().parse::<f64>().unwrap_or(0.0)).collect();
        if p.len() >= 3 {
            return [p[0] / 255.0, p[1] / 255.0, p[2] / 255.0];
        }
    }
    fallback
}

struct Mesh {
    verts: Vec<V3>,
    faces: Vec<Vec<usize>>,
    /// a colour a face ("mesh"); empty: the object's colour
    cols: Vec<V3>,
    /// the faces drawn unlit ("mesh"); empty: the object's `emissive`
    glow: Vec<bool>,
    /// a baked file's horizons ("RGM2"): for each corner how high the mesh
    /// itself stands round it, in 16 directions (see `horizon_light`); empty:
    /// the mesh casts no shadow on itself
    horizon: Vec<[u8; 16]>,
    /// each corner's place on the object's picture (`Obj::texture`; 0, 0 its
    /// top left, 1, 1 its bottom right, repeating past): from "mesh" `uvs`,
    /// a mesh file ("RGM3", glTF) or a heightfield (0..1 across); empty: none
    uvs: Vec<[f32; 2]>,
    /// where the picture is not drawn per pixel (`Scene::bake_pictures`): the
    /// picture's colour on each face, times the face's own; empty otherwise
    tint: Vec<V3>,
}

impl Mesh {
    fn plain(verts: Vec<V3>, faces: Vec<Vec<usize>>) -> Mesh {
        Mesh { verts, faces, cols: Vec::new(), glow: Vec::new(), horizon: Vec::new(), uvs: Vec::new(), tint: Vec::new() }
    }
    /// face `f`'s colour and whether it is unlit, given the object's
    fn face_paint(&self, f: usize, color: V3, emissive: bool) -> (V3, bool) {
        let c = *self.cols.get(f).unwrap_or(&color);
        let c = match self.tint.get(f) {
            Some(t) => [c[0] * t[0], c[1] * t[1], c[2] * t[2]],
            None => c,
        };
        (c, emissive || *self.glow.get(f).unwrap_or(&false))
    }
    /// a picture's colour on each face (the mean of its corners' and its
    /// middle's), `scale` times the corners' places on it
    fn bake(&mut self, pic: &crate::picture::Pic, scale: [f64; 2]) {
        self.tint = self.faces.iter().map(|f| {
            let (mut s, mut mu, mut mv) = ([0.0; 3], 0.0, 0.0);
            for &i in f.iter() {
                let uv = self.uvs[i];
                let (u, v) = (uv[0] as f64 * scale[0], uv[1] as f64 * scale[1]);
                s = add(s, pic.sample(u, v));
                mu += u;
                mv += v;
            }
            let n = f.len().max(1) as f64;
            s = add(s, pic.sample(mu / n, mv / n));
            mul(s, 1.0 / (n + 1.0))
        }).collect();
    }
}

/// A triangle mesh from flat lists (`rg.three("add", { shape: "mesh" })`);
/// triangles that point past the corners are left out.
fn tri_mesh(a: &Json) -> Mesh {
    let v: Vec<f64> = a.get("verts").items().iter().map(|x| x.as_num(0.0)).collect();
    let verts: Vec<V3> = v.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
    let t: Vec<usize> = a.get("tris").items().iter().map(|x| x.as_num(0.0).max(0.0) as usize).collect();
    let cols_in = a.get("colors").items();
    let glow_in: Vec<usize> = a.get("glow").items().iter().map(|x| x.as_num(-1.0)).filter(|x| *x >= 0.0).map(|x| x as usize).collect();
    let fallback = color(&a.get("color"), [0.8, 0.8, 0.8]);
    let mut m = Mesh::plain(verts, Vec::new());
    let uv: Vec<f32> = a.get("uvs").items().iter().map(|x| x.as_num(0.0) as f32).collect();
    if uv.len() == m.verts.len() * 2 && !uv.is_empty() {
        m.uvs = uv.chunks_exact(2).map(|c| [c[0], c[1]]).collect();
    }
    for (i, c) in t.chunks_exact(3).enumerate() {
        if c.iter().any(|&k| k >= m.verts.len()) {
            continue;
        }
        m.faces.push(c.to_vec());
        if !cols_in.is_empty() {
            m.cols.push(cols_in.get(i).map(|x| color(x, fallback)).unwrap_or(fallback));
        }
        m.glow.push(glow_in.binary_search(&i).is_ok());
    }
    // (no glowing face: no list, so that a smooth mesh given in numbers takes the
    // quick ways a baked one does)
    if !m.glow.iter().any(|g| *g) {
        m.glow.clear();
    }
    m
}

/// The meshes of a baked mesh file (a mesh's `src`, "RGM1"): made ahead by a
/// tool, read as they are, with no numbers through the game's script. Little
/// endian: "RGM1", u32 the count of parts; a part: u32 corners, u32 triangles,
/// the corners x, y, z (f32), the triangles' three corners (u16 when the part
/// has at most 65 536 corners, else u32), a colour r, g, b (u8) a triangle.
/// "RGM2" has after each part's colours its horizons, 16 bytes a corner
/// (`horizon_light`): the mesh then shadows itself from the sun.
/// "RGM3" has a u32 of flags after the count of parts (1: horizons, 2: a
/// place on the picture a corner, `Mesh::uvs`); a part with flag 2 has
/// after its corners u, v (f32) a corner.
/// A file that ends early gives the whole parts before the end.
fn mesh_file(b: &[u8]) -> Vec<Mesh> {
    let mut out = Vec::new();
    if b.len() < 8 || (&b[0..4] != b"RGM1" && &b[0..4] != b"RGM2" && &b[0..4] != b"RGM3") {
        return out;
    }
    let u32_at = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize;
    let flags = match &b[0..4] {
        b"RGM2" => 1,
        b"RGM3" if b.len() >= 12 => u32_at(8),
        b"RGM3" => return out,
        _ => 0,
    };
    let (shaded, mapped) = (flags & 1 != 0, flags & 2 != 0);
    let parts = u32_at(4).min(64);
    let mut at = if &b[0..4] == b"RGM3" { 12 } else { 8 };
    for _ in 0..parts {
        if at + 8 > b.len() {
            break;
        }
        let (nv, nt) = (u32_at(at), u32_at(at + 4));
        at += 8;
        let wide = nv > 65536;
        let need = nv.saturating_mul(if mapped { 20 } else { 12 }).saturating_add(nt.saturating_mul(if wide { 12 } else { 6 })).saturating_add(nt.saturating_mul(3)).saturating_add(if shaded { nv.saturating_mul(16) } else { 0 });
        if need > b.len() - at {
            break;
        }
        let verts: Vec<V3> = (0..nv).map(|i| {
            let f = |k: usize| f32::from_le_bytes([b[at + i * 12 + k], b[at + i * 12 + k + 1], b[at + i * 12 + k + 2], b[at + i * 12 + k + 3]]) as f64;
            [f(0), f(4), f(8)]
        }).collect();
        at += nv * 12;
        let mut m = Mesh::plain(verts, Vec::with_capacity(nt));
        if mapped {
            let f = |i: usize| f32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
            m.uvs = (0..nv).map(|i| [f(at + i * 8), f(at + i * 8 + 4)]).collect();
            at += nv * 8;
        }
        let idx = at;
        at += nt * if wide { 12 } else { 6 };
        for t in 0..nt {
            let c: Vec<usize> = (0..3).map(|k| if wide { u32_at(idx + (t * 3 + k) * 4) } else { u16::from_le_bytes([b[idx + (t * 3 + k) * 2], b[idx + (t * 3 + k) * 2 + 1]]) as usize }).collect();
            if c.iter().any(|&k| k >= nv) {
                continue;
            }
            m.faces.push(c);
            m.cols.push([b[at + t * 3] as f64 / 255.0, b[at + t * 3 + 1] as f64 / 255.0, b[at + t * 3 + 2] as f64 / 255.0]);
        }
        at += nt * 3;
        if shaded {
            m.horizon = (0..nv).map(|i| {
                let mut h = [0u8; 16];
                h.copy_from_slice(&b[at + i * 16..at + i * 16 + 16]);
                h
            }).collect();
            at += nv * 16;
        }
        out.push(m);
    }
    out
}

/// A glTF part's pictures: its base colour's and normal map's paths ("" none)
/// and the normal map's scale.
#[derive(Default, Clone)]
struct GltfPics {
    texture: String,
    normal: String,
    normal_k: f64,
}

/// A glTF model's meshes at rest, grouped by pictures (`Scene::set_gltf`):
/// a colour a face (the mean of its corners', linear to the engine's sRGB),
/// the corners' places on the pictures, and the pictures' paths.
fn gltf_parts(asset: &crate::gltf::Asset, pics: &[String]) -> Vec<(Mesh, GltfPics)> {
    let world = crate::gltf::world_matrices(asset, &crate::gltf::pose(asset, &[]));
    let srgb = |c: f32| -> f64 {
        let c = c.clamp(0.0, 1.0) as f64;
        if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
    };
    let mut groups: Vec<((Option<usize>, Option<(usize, u32)>), Mesh)> = Vec::new();
    for (ni, node) in asset.nodes.iter().enumerate() {
        let Some(mi) = node.mesh else { continue };
        let Some(prims) = asset.meshes.get(mi) else { continue };
        for p in prims.iter() {
            if !p.brush.is_null() || p.pos.is_empty() {
                continue;
            }
            let has_uv = p.uv.len() == p.pos.len();
            let key = (p.image.filter(|_| has_uv), p.normal.filter(|_| has_uv).map(|(i, k)| (i, k.to_bits())));
            let gi = match groups.iter().position(|g| g.0 == key) {
                Some(i) => i,
                None => {
                    groups.push((key, Mesh::plain(Vec::new(), Vec::new())));
                    groups.len() - 1
                }
            };
            let m = &mut groups[gi].1;
            let base = m.verts.len();
            for (k, v) in p.pos.iter().enumerate() {
                let q = crate::gltf::transform_point(&world[ni], *v);
                m.verts.push([q[0] as f64, q[1] as f64, q[2] as f64]);
                if key.0.is_some() || key.1.is_some() {
                    m.uvs.push(p.uv[k]);
                }
            }
            for t in p.tris.chunks_exact(3) {
                m.faces.push(t.iter().map(|&i| base + i as usize).collect());
                let c = t.iter().fold([0.0f32; 3], |a, &i| { let c = p.col[i as usize]; [a[0] + c[0], a[1] + c[1], a[2] + c[2]] });
                m.cols.push([srgb(c[0] / 3.0), srgb(c[1] / 3.0), srgb(c[2] / 3.0)]);
                m.glow.push(p.unlit);
            }
        }
    }
    let pic = |i: Option<usize>| i.and_then(|i| pics.get(i).cloned()).unwrap_or_default();
    groups
        .into_iter()
        .map(|((t, n), m)| (m, GltfPics { texture: pic(t), normal: pic(n.map(|n| n.0)), normal_k: n.map(|n| f32::from_bits(n.1) as f64).unwrap_or(1.0) }))
        .collect()
}

/// How much of the sun (unit `l`, towards it) reaches a corner with baked
/// horizons, 0..1. `up` is the way from the mesh's middle out through the
/// corner (unit), `yv` and `xv` the mesh's own y and x axes in the world.
/// The 16 directions go round `up` from east = yv x up (xv at the poles)
/// towards north = up x east; a byte is the height of the mesh's own
/// horizon that way, -90° (0) to 90° (255) over the plane across `up`.
/// The edge of the shadow is soft over about 7°: it is known only at corners.
fn horizon_light(h: &[u8; 16], up: V3, yv: V3, xv: V3, l: V3) -> f64 {
    let e = cross(yv, up);
    let east = if dot(e, e) < 1e-12 { xv } else { norm(e) };
    let north = cross(up, east);
    let (le, ln, lu) = (dot(l, east), dot(l, north), dot(l, up));
    let elev = lu.atan2((le * le + ln * ln).sqrt());
    let f = (ln.atan2(le) / std::f64::consts::TAU * 16.0).rem_euclid(16.0);
    let i = (f as usize).min(15);
    let t = f - i as f64;
    let ang = |b: u8| (b as f64 / 255.0 - 0.5) * std::f64::consts::PI;
    let hz = ang(h[i]) * (1.0 - t) + ang(h[(i + 1) % 16]) * t;
    let k = ((elev - hz) / 0.12 + 0.5).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

fn ring(r: f64, y: f64, n: usize, phase: f64) -> Vec<V3> {
    (0..n).map(|i| {
        let a = phase + i as f64 / n as f64 * std::f64::consts::TAU;
        [a.cos() * r, y, -a.sin() * r]
    }).collect()
}

fn mesh(shape: &str, size: &[f64], detail: usize) -> Mesh {
    let s = |i: usize, d: f64| size.get(i).copied().unwrap_or(d);
    let mut verts: Vec<V3> = Vec::new();
    let mut faces: Vec<Vec<usize>> = Vec::new();
    match shape {
        "sphere" => {
            let r = s(0, 0.5);
            let seg = detail.max(6);
            let rings = (seg / 2).max(4);
            verts.push([0.0, r, 0.0]);
            for j in 1..rings {
                let phi = j as f64 / rings as f64 * std::f64::consts::PI;
                verts.extend(ring(r * phi.sin(), r * phi.cos(), seg, 0.0));
            }
            verts.push([0.0, -r, 0.0]);
            let bottom = verts.len() - 1;
            for i in 0..seg {
                let n = (i + 1) % seg;
                faces.push(vec![0, 1 + i, 1 + n]);
                for j in 0..rings - 2 {
                    let a = 1 + j * seg;
                    let b = a + seg;
                    faces.push(vec![a + i, b + i, b + n, a + n]);
                }
                let a = 1 + (rings - 2) * seg;
                faces.push(vec![a + i, bottom, a + n]);
            }
        }
        "cylinder" | "cone" => {
            let (rt, rb, h) = if shape == "cone" { (0.0, s(0, 0.5), s(1, 1.0)) } else { (s(0, 0.5), s(1, s(0, 0.5)), s(2, 1.0)) };
            let seg = detail.max(5);
            if rt > 0.0 {
                verts.extend(ring(rt, h / 2.0, seg, 0.0));
            } else {
                verts.push([0.0, h / 2.0, 0.0]);
            }
            let base = verts.len();
            verts.extend(ring(rb, -h / 2.0, seg, 0.0));
            for i in 0..seg {
                let n = (i + 1) % seg;
                if rt > 0.0 {
                    faces.push(vec![i, base + i, base + n, n]);
                } else {
                    faces.push(vec![0, base + i, base + n]);
                }
            }
            if rt > 0.0 {
                faces.push((0..seg).collect());
            }
            faces.push((0..seg).rev().map(|i| base + i).collect());
        }
        "plane" => {
            let (w, d) = (s(0, 10.0) / 2.0, s(1, 10.0) / 2.0);
            verts = vec![[-w, -d, 0.0], [w, -d, 0.0], [w, d, 0.0], [-w, d, 0.0]];
            faces.push(vec![0, 1, 2, 3]);
        }
        "torus" => {
            let (big, small) = (s(0, 0.5), s(1, 0.2));
            let seg = detail.max(8);
            let tube = (seg / 2).max(4);
            for i in 0..seg {
                let a = i as f64 / seg as f64 * std::f64::consts::TAU;
                for j in 0..tube {
                    let b = j as f64 / tube as f64 * std::f64::consts::TAU;
                    let r = big + small * b.cos();
                    verts.push([r * a.cos(), r * a.sin(), small * b.sin()]);
                }
            }
            for i in 0..seg {
                let ni = (i + 1) % seg;
                for j in 0..tube {
                    let nj = (j + 1) % tube;
                    faces.push(vec![i * tube + j, ni * tube + j, ni * tube + nj, i * tube + nj]);
                }
            }
        }
        "prism" | "roof" => {
            // a triangular prism along x (a gable roof): its base the rectangle at y = 0,
            // its ridge at y = size[1] over the middle (z = 0)
            let (w, h, d) = (s(0, 1.0) / 2.0, s(1, 0.5), s(2, 1.0) / 2.0);
            verts = vec![[-w, 0.0, d], [w, 0.0, d], [w, 0.0, -d], [-w, 0.0, -d], [-w, h, 0.0], [w, h, 0.0]];
            faces = vec![vec![0, 1, 5, 4], vec![2, 3, 4, 5]];
            if shape == "prism" {
                faces.extend(vec![vec![1, 2, 5], vec![3, 0, 4], vec![3, 2, 1, 0]]);
            }
        }
        "dome" => {
            // the upper half of a sphere, standing on its flat bottom at y = 0
            let r = s(0, 0.5);
            let seg = detail.max(6);
            let rings = (seg / 4).max(2);
            verts.push([0.0, r, 0.0]);
            for j in 1..=rings {
                let phi = j as f64 / rings as f64 * std::f64::consts::FRAC_PI_2;
                verts.extend(ring(r * phi.sin(), r * phi.cos(), seg, 0.0));
            }
            for i in 0..seg {
                let n = (i + 1) % seg;
                faces.push(vec![0, 1 + i, 1 + n]);
                for j in 0..rings - 1 {
                    let a = 1 + j * seg;
                    let b = a + seg;
                    faces.push(vec![a + i, b + i, b + n, a + n]);
                }
            }
            let last = 1 + (rings - 1) * seg;
            faces.push((0..seg).rev().map(|i| last + i).collect());
        }
        "star" => {
            // a star, flat in the XY plane, `size[1]` thick; `size[2]` points (5), `size[3]` inner radius share (0.45)
            let (r, d) = (s(0, 0.5), s(1, 0.2) / 2.0);
            let k = (s(2, 5.0).round() as usize).clamp(3, 12);
            let inner = s(3, 0.45);
            let pts: Vec<(f64, f64)> = (0..2 * k).map(|i| {
                let a = std::f64::consts::FRAC_PI_2 + i as f64 * std::f64::consts::PI / k as f64;
                let rr = if i % 2 == 0 { r } else { r * inner };
                (a.cos() * rr, a.sin() * rr)
            }).collect();
            verts.push([0.0, 0.0, d * 1.6]);
            verts.push([0.0, 0.0, -d * 1.6]);
            for p in pts.iter() {
                verts.push([p.0, p.1, 0.0]);
            }
            // two shallow pyramids: front and back
            for i in 0..2 * k {
                let n = (i + 1) % (2 * k);
                faces.push(vec![0, 2 + i, 2 + n]);
                faces.push(vec![1, 2 + n, 2 + i]);
            }
        }
        _ => {
            // box
            let (w, h, d) = (s(0, 1.0) / 2.0, s(1, s(0, 1.0)) / 2.0, s(2, s(0, 1.0)) / 2.0);
            verts = vec![
                [-w, -h, d], [w, -h, d], [w, h, d], [-w, h, d],
                [-w, -h, -d], [w, -h, -d], [w, h, -d], [-w, h, -d],
            ];
            faces = vec![
                vec![0, 1, 2, 3], vec![5, 4, 7, 6], vec![1, 5, 6, 2],
                vec![4, 0, 3, 7], vec![3, 2, 6, 7], vec![4, 5, 1, 0],
            ];
        }
    }
    Mesh::plain(verts, faces)
}

/// A grid of (nx+1)*(nz+1) heights over w × d, centred on the origin: two
/// triangles a cell, facing up; cells flat at 0 are left out (the floor shows).
fn heightfield(size: &[f64], heights: &[f64]) -> Mesh {
    let s = |i: usize, d: f64| size.get(i).copied().unwrap_or(d);
    let (w, d) = (s(0, 1.0), s(1, 1.0));
    let nx = (s(2, 8.0) as usize).clamp(1, 64);
    let nz = (s(3, 8.0) as usize).clamp(1, 64);
    let mut verts = Vec::with_capacity((nx + 1) * (nz + 1));
    for j in 0..=nz {
        for i in 0..=nx {
            let y = heights.get(j * (nx + 1) + i).copied().unwrap_or(0.0);
            verts.push([-w / 2.0 + w * i as f64 / nx as f64, y, -d / 2.0 + d * j as f64 / nz as f64]);
        }
    }
    let uvs = (0..=nz).flat_map(|j| (0..=nx).map(move |i| [i as f32 / nx as f32, j as f32 / nz as f32])).collect();
    let mut faces = Vec::new();
    for j in 0..nz {
        for i in 0..nx {
            let a = j * (nx + 1) + i;
            let (b, c, dd) = (a + 1, a + nx + 2, a + nx + 1);
            if [a, b, c, dd].iter().all(|&k| verts[k][1].abs() < 0.003) {
                continue;
            }
            // split along the diagonal that keeps the surface convex-ish
            if (verts[a][1] - verts[c][1]).abs() < (verts[b][1] - verts[dd][1]).abs() {
                faces.push(vec![a, dd, c]);
                faces.push(vec![a, c, b]);
            } else {
                faces.push(vec![a, dd, b]);
                faces.push(vec![b, dd, c]);
            }
        }
    }
    let mut m = Mesh::plain(verts, faces);
    m.uvs = uvs;
    m
}

fn label_shape(shape: &str) -> bool {
    shape == "label"
}

/// A label's text and look (shape "label": text, size in px, color,
/// opacity, align "center" | "left" | "right", dx/dy px from its place,
/// weight)
struct Label {
    text: String,
    size: f64,
    color: V3,
    opacity: f64,
    align: u8,
    dx: f64,
    dy: f64,
    weight: String,
}

impl Label {
    fn new(a: &Json) -> Label {
        let mut l = Label { text: String::new(), size: 14.0, color: [1.0; 3], opacity: 1.0, align: 0, dx: 0.0, dy: 0.0, weight: "600".into() };
        l.set(a);
        l
    }

    fn set(&mut self, a: &Json) {
        if !a.get("text").is_null() {
            self.text = a.get("text").as_str();
        }
        self.size = a.get("size").as_num(self.size).max(1.0);
        if !a.get("color").is_null() {
            self.color = color(&a.get("color"), self.color);
        }
        self.opacity = a.get("opacity").as_num(self.opacity).clamp(0.0, 1.0);
        match a.get("align").as_str().as_str() {
            "center" => self.align = 0,
            "left" => self.align = 1,
            "right" => self.align = 2,
            _ => {}
        }
        self.dx = a.get("dx").as_num(self.dx);
        self.dy = a.get("dy").as_num(self.dy);
        if !a.get("weight").is_null() {
            self.weight = a.get("weight").as_str();
        }
    }
}

/// An object's mesh from its "add" (or one `lod` entry, `parent` the
/// object's own: an entry without a shape takes the object's).
fn obj_mesh(a: &Json, shape: &str, size: &[f64], detail: Option<usize>) -> Mesh {
    if label_shape(shape) {
        Mesh::plain(Vec::new(), Vec::new())
    } else if shape == "heightfield" {
        let hs: Vec<f64> = a.get("heights").items().iter().map(|v| v.as_num(0.0)).collect();
        heightfield(size, &hs)
    } else if shape == "mesh" {
        tri_mesh(a)
    } else if shape == "puffs" || shape == "dust" || shape == "burst" || shape == "splats" || shape == "particles" || shape == "tree" {
        Mesh::plain(Vec::new(), Vec::new())
    } else {
        mesh(shape, size, detail.unwrap_or(a.get("detail").as_num(12.0) as usize))
    }
}

/// The shapes `detail: "auto"` makes coarser forms of (their detail is a
/// count of segments round): the segments and each form's limit on the
/// screen (units across), finest first.
const AUTO_DETAIL: [(usize, f64); 4] = [(48, f64::MAX), (24, 160.0), (12, 60.0), (6, 16.0)];

/// The object's forms of detail from its "add":
///
/// - `lod: [{ px: 40, shape: "mesh", verts, tris, colors }, { px: 8, shape: "box", size: [1] }, { px: 2, hide: true }]`:
///   each entry is a coarser form, drawn once the object is under `px`
///   units across on the screen (its bounding ball's diameter; units are
///   about CSS pixels); `hide: true` draws nothing (too small to see).
///   An entry without a shape takes the object's shape and size, so
///   `{ px: 30, detail: 8 }` is the same sphere with fewer segments.
///   `{ px: 400, part: 1 }` is part 1 of the object's baked mesh file (`src`).
/// - `detail: "auto"` on a sphere, cylinder or cone: 48, 24, 12 and 6
///   segments by its size.
/// - `lodMargin` (0.15): how far past a limit before the form changes.
fn lod_forms(o: &mut Obj, a: &Json, shape: &str, size: &[f64], parts: &mut [Option<Mesh>]) {
    let mut forms: Vec<Mesh> = Vec::new();
    let mut px: Vec<f64> = Vec::new();
    let auto = a.get("detail").as_str() == "auto" && matches!(shape, "sphere" | "cylinder" | "cone");
    if auto {
        for (i, (seg, lim)) in AUTO_DETAIL.iter().enumerate() {
            forms.push(mesh(shape, size, *seg));
            if i > 0 {
                px.push(*lim);
            }
        }
    } else {
        let entries = a.get("lod").items();
        if entries.is_empty() {
            return;
        }
        let mut steps: Vec<(f64, Mesh)> = Vec::new();
        for e in entries.iter() {
            let lim = e.get("px").as_num(0.0);
            if lim <= 0.0 {
                continue;
            }
            let m = if e.get("hide").as_bool() {
                Mesh::plain(Vec::new(), Vec::new())
            } else if let Some(m) = (!e.get("part").is_null()).then(|| parts.get_mut(e.get("part").as_num(0.0).max(0.0) as usize).and_then(|m| m.take())).flatten() {
                // a part of the object's baked mesh file
                m
            } else {
                let es = e.get("shape").as_str();
                let (sh, sz): (String, Vec<f64>) = if es.is_empty() {
                    (shape.to_string(), if e.get("size").is_null() { size.to_vec() } else { e.get("size").items().iter().map(|v| v.as_num(1.0)).collect() })
                } else {
                    (es, e.get("size").items().iter().map(|v| v.as_num(1.0)).collect())
                };
                obj_mesh(e, &sh, &sz, None)
            };
            steps.push((lim, m));
        }
        if steps.is_empty() {
            return;
        }
        steps.sort_by(|x, y| y.0.partial_cmp(&x.0).unwrap_or(std::cmp::Ordering::Equal));
        forms.push(std::mem::replace(&mut o.mesh, Mesh::plain(Vec::new(), Vec::new())));
        for (lim, m) in steps {
            px.push(lim);
            forms.push(m);
        }
    }
    o.lod_r = forms.iter().flat_map(|m| m.verts.iter()).map(|v| dot(*v, *v).sqrt()).fold(0.0, f64::max);
    // the finest form in use; its slot empty
    o.mesh = std::mem::replace(&mut forms[0], Mesh::plain(Vec::new(), Vec::new()));
    o.forms = forms;
    o.lod_px = px;
    o.lod_at = 0;
}

struct Obj {
    id: String,
    /// for the host: the same object in both eyes' `gdraws` (multiview)
    uid: u64,
    mesh: Mesh,
    /// shape "label": a name at `pos`, always facing the viewer and the same
    /// size on the screen (a planet's or a landmark's name; in VR each eye
    /// sees it at its place in the world)
    label: Option<Label>,
    /// a heightfield's size, kept for new heights
    hf: Option<Vec<f64>>,
    color: V3,
    pos: V3,
    rot: V3,
    scale: V3,
    visible: bool,
    emissive: bool,
    double: bool,
    /// 0..1: how strongly the lights glint off it (a polished hull)
    shiny: f64,
    /// 0..1: how much it mirrors the "env" lights (polished metal)
    env: f64,
    /// "mesh" with smooth: true: lit a corner, with each corner's normal the
    /// mean of its faces' and each corner's colour the mean of its faces', so
    /// that light bends round a rounded rock instead of showing flat facets
    /// (GL only; the painter draws it faceted)
    smooth: bool,
    /// the water's surface (rg.three add { surface: true }): its corners
    /// take `Water::surface_color` instead of being lit
    wsurf: bool,
    /// 1: solid; below 1 a see-through light (a flame, a glow): the painter
    /// blends it over what is behind, GL adds its colour times this
    opacity: f64,
    /// drawn before the higher layers whatever the depth: flat things on the
    /// floor (a road, a shadow) use -1 so that nothing standing on them sinks in
    layer: i32,
    /// a turn round world y applied after the object's own rx, ry, rz
    wy: f64,
    /// out of focus by this much (the blur's sigma in thousandths of a radian), 0: sharp
    blur: f64,
    /// 0: none; objects of one group sort against others as one thing
    group: i32,
    /// a "puffs" object: x, y, z (from `pos`), radius, alpha, brightness a puff
    puffs: Vec<f64>,
    /// a "dust" object: its puffs have two numbers more, seed and age (0…1):
    /// each is a few lumps that turn round its centre and drift apart with age
    dust: bool,
    /// a "burst" object: its particles (burst.rs), placed from `pos`
    burst: Option<Box<crate::burst::Burst>>,
    /// a "particles" object: drawn on the GPU from the time (particles.rs)
    parts: Option<Box<crate::particles::Particles>>,
    /// a "tree" object: grown trees where they stand (tree.rs)
    trees: Option<Box<crate::tree::Trees>>,
    /// a "splats" object: its baked run and how it lies in the world
    splats: Option<Box<SplatRun>>,
    /// material.shader: a game's mesh() hook (rg.shader kind "mesh"), "" for the engine's look
    shader: String,
    /// material.u as "name=1;tint=1,0.5,0.2" (u_ + name in the GLSL)
    uniforms: String,
    /// `texture`: a picture on the mesh by its corners' places (`Mesh::uvs`),
    /// a path in the files ("" none)
    texture: String,
    /// `textureRepeat: [u, v]` (1, 1): the corners' places on the picture times these
    /// (with `uvMode: "world"`: tiles a world unit)
    uv_scale: [f64; 2],
    /// `uvOffset: [u, v]` (0, 0): added to the places after the repeat
    uv_off: [f64; 2],
    /// `uvMode: "world"`: the picture by the pixel's place in the world (on
    /// the side the face looks most to: walls and roofs tile without
    /// places of their own), not by the corners' places; GL hosts' GPU meshes
    uv_world: bool,
    /// `tint`: the object's colours (its picture's too) times this (1, 1, 1);
    /// objects alike apart from it still share one GPU mesh (one draw)
    tint: V3,
    /// `normalMap`: the surface's bumps by the same places, a path in the
    /// files ("" none), and `normalScale` (1)
    normal_map: String,
    normal_k: f64,
    /// the picture `mesh.tint` was baked from ("" none)
    baked: String,
    /// Level of detail (lod.rs): the object's other forms, a coarser one each
    /// step (`lod: [{ px, shape, ... }]` or `detail: "auto"`). forms[i] is
    /// step i's mesh, except the step in use, whose mesh is `mesh` (its slot
    /// then holds an empty one). Empty: one form.
    forms: Vec<Mesh>,
    /// each coarser step's limit: step i + 1 is drawn below lod_px[i] units
    /// across on the screen (largest first)
    lod_px: Vec<f64>,
    /// the step in use
    lod_at: usize,
    /// the finest form's reach from its middle (before `scale`)
    lod_r: f64,
    /// how far past a limit the size must go before the step changes (0.15)
    lod_margin: f64,
    /// a new number whenever `mesh` is replaced (a new heightfield, a level of
    /// detail): `cache` is for one mesh
    gen: u64,
    /// the corners in the world and a ball round them, kept while the object
    /// neither moves nor changes: a reef of still corals is placed once, not
    /// twice a frame (each eye), and a coral out of view is left out by its ball
    cache: Option<Box<WorldCache>>,
    /// a smooth mesh's corners kept from frame to frame while nothing they come from
    /// changes (render_gl): the key (turn, scale, colour, mesh, the sun's way), the
    /// normals, the colours and the sun reaching each corner (`horizon_light`)
    corners: std::cell::RefCell<(Vec<f64>, Vec<V3>, Vec<V3>, Vec<f64>)>,
    /// drawn on the GPU (`Scene::gdraws`): its meshes' corners as the GPU takes
    /// them, by what they were made from (a few: the levels of detail it swaps
    /// between), the latest first
    gmeshes: std::cell::RefCell<Vec<(Vec<f64>, Rc<GMesh>)>>,
    /// the ball round the mesh in its own units (gen, middle, reach)
    gball: std::cell::Cell<(u64, V3, f64)>,
    /// a hooked smooth mesh's corners for the GPU (`Scene::mgpu`), kept while
    /// nothing they come from changes
    gpu: std::cell::RefCell<GpuCorners>,
}

/// See `Scene::mgpu`.
/// How a mesh was drawn in the last frame when it was not one of `gdraws`
/// (`Scene::diag`): which path and why not the GPU's. Hooked meshes on the CPU
/// ("cpu-hook") and `mgpu` ("gpu-hook") end the headset's one-pass multiview
/// (both eyes are then painted one by one); "blur" does too.
#[derive(Clone, Debug, PartialEq)]
pub struct PathNote {
    /// the object's id (rg.three add's id)
    pub id: String,
    /// "gpu-hook" (mgpu), "cpu-hook" (mtris), "blur" (btris), "see-through" or "cpu" (tris);
    /// "gpu" only for a mesh on the GPU whose look is not all drawn (`lost`)
    pub path: &'static str,
    /// why it is not drawn on the GPU (`gdraws`)
    pub why: &'static str,
    /// a hooked mesh on the CPU: why not on `mgpu` ("" otherwise)
    pub why_hook: &'static str,
    /// what this path leaves out of the object's look ("" nothing): an
    /// out-of-focus object is drawn without its picture, normal map and hook
    pub lost: &'static str,
}

impl PathNote {
    /// Whether this path ends the headset's one-pass multiview.
    pub fn ends_multiview(&self) -> bool {
        matches!(self.path, "gpu-hook" | "cpu-hook" | "blur")
    }
}

pub type GpuMesh = (String, String, u64, u64, std::rc::Rc<Vec<f32>>, std::rc::Rc<Vec<u32>>, [f32; GPU_VIEW], String);

/// Floats a corner of `Scene::mgpu`, in the mesh's own frame (sized, not
/// turned): the place from its middle x y z, the smooth normal, the colour,
/// its 16 horizon bytes (`horizon_light`) in four floats' bits, 0 without, then
/// its place on the object's picture u, v (times `textureRepeat`; 0 without).
pub const GPU_STRIDE: usize = 15;

/// Floats of an `mgpu` mesh's view (rg_gl meshes.rs, mesh/mesh_gpu.vs's uniforms):
/// 0 the view's rows times the turn (9), 9 the middle in view space (worked out in
/// f64: the world's numbers are too big for the GPU's floats), 12 the screen's
/// middle x y and focal length, 15 the depth as clip z = a z - b (the scene's own:
/// 1/z between dn and df, less the layer's bias), 17 the turn's rows (9), 26 the
/// place, 29 the ambient light, 32 the strongest directional light's way in the
/// mesh's frame and 1 when the mesh has horizons, 36 four directional lights:
/// way, colour times intensity (zero where there are fewer), 60: 1 when the
/// corners have places on a picture (the hook's `tex` and `dk`).
pub const GPU_VIEW: usize = 61;

/// (numbers for `mgpu`: objects and versions, never the same twice)
static GPU_SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
fn gpu_serial() -> u64 {
    GPU_SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

#[derive(Default)]
struct GpuCorners {
    id: u64,
    key: Vec<f64>,
    version: u64,
    verts: std::rc::Rc<Vec<f32>>,
    idx: std::rc::Rc<Vec<u32>>,
}

/// A smooth mesh's corners for the GPU (`GPU_STRIDE`) and its triangles: as
/// render_gl's smooth corners (area-weighted normals, the faces' colours
/// averaged), in the mesh's frame sized but not turned.
fn gpu_corners(o: &Obj) -> (Vec<f32>, Vec<u32>) {
    let nv = o.mesh.verts.len();
    let ps: Vec<V3> = o.mesh.verts.iter().map(|v| [v[0] * o.scale[0], v[1] * o.scale[1], v[2] * o.scale[2]]).collect();
    let (mut vn, mut vc, mut cnt) = (vec![[0.0; 3]; nv], vec![[0.0; 3]; nv], vec![0.0f64; nv]);
    let mut idx = Vec::with_capacity(o.mesh.faces.len() * 3);
    for (fi, face) in o.mesh.faces.iter().enumerate() {
        if face.iter().any(|&i| i >= nv) {
            continue;
        }
        let a = ps[face[0]];
        let n = cross(sub(ps[face[1]], a), sub(ps[face[face.len() - 1]], a));
        let (fc, _) = o.paint(fi);
        for &i in face.iter() {
            vn[i] = add(vn[i], n);
            vc[i] = add(vc[i], fc);
            cnt[i] += 1.0;
        }
        for k in 1..face.len().saturating_sub(1) {
            idx.extend_from_slice(&[face[0] as u32, face[k] as u32, face[k + 1] as u32]);
        }
    }
    // (a mirrored size turns the faces round: the triangles too, so that GL keeps the fronts)
    if o.scale[0] * o.scale[1] * o.scale[2] < 0.0 {
        for t in idx.chunks_exact_mut(3) {
            t.swap(1, 2);
        }
    }
    let hz = o.mesh.horizon.len() == nv;
    let mut out = Vec::with_capacity(nv * GPU_STRIDE);
    for i in 0..nv {
        let c = if cnt[i] > 0.0 { mul(vc[i], 1.0 / cnt[i]) } else { o.color };
        for x in [ps[i], norm(vn[i]), c].iter().flatten() {
            out.push(*x as f32);
        }
        for k in 0..4 {
            let b = if hz { [o.mesh.horizon[i][k * 4], o.mesh.horizon[i][k * 4 + 1], o.mesh.horizon[i][k * 4 + 2], o.mesh.horizon[i][k * 4 + 3]] } else { [0; 4] };
            out.push(f32::from_bits(u32::from_le_bytes(b)));
        }
        let uv = if o.mesh.uvs.len() == nv { o.mesh.uvs[i] } else { [0.0; 2] };
        out.push((uv[0] as f64 * o.uv_scale[0] + o.uv_off[0]) as f32);
        out.push((uv[1] as f64 * o.uv_scale[1] + o.uv_off[1]) as f32);
    }
    (out, idx)
}

/// An object's world corners and the ball round them (`Obj::cache`).
struct WorldCache {
    /// gen, visible, emissive, pos, rot, scale, wy, color
    key: [f64; 16],
    world: Vec<V3>,
    /// the ball round the corners: its middle and reach
    centre: V3,
    radius: f64,
}

static MESH_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
pub(crate) fn next_gen() -> u64 {
    MESH_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl Obj {
    /// face `fi`'s colour (times `tint`) and whether it is unlit
    fn paint(&self, fi: usize) -> (V3, bool) {
        let (c, unlit) = self.mesh.face_paint(fi, self.color, self.emissive);
        ([c[0] * self.tint[0], c[1] * self.tint[1], c[2] * self.tint[2]], unlit)
    }
    fn cache_key(&self) -> [f64; 16] {
        [self.gen as f64, if self.visible { 1.0 } else { 0.0 }, if self.emissive { 1.0 } else { 0.0 },
         self.pos[0], self.pos[1], self.pos[2], self.rot[0], self.rot[1], self.rot[2],
         self.scale[0], self.scale[1], self.scale[2], self.wy, self.color[0], self.color[1], self.color[2]]
    }

    /// `cache` brought up to date (only when something about it changed)
    fn refresh_cache(&mut self) {
        if !self.visible || self.opacity <= 0.0 {
            return;
        }
        let key = self.cache_key();
        if self.cache.as_ref().map_or(false, |c| c.key == key) {
            return;
        }
        let (sx, cx) = self.rot[0].sin_cos();
        let (sy, cy) = self.rot[1].sin_cos();
        let (sz, cz) = self.rot[2].sin_cos();
        let (sw, cw) = self.wy.sin_cos();
        let world: Vec<V3> = self.mesh.verts.iter().map(|v| {
            let p = [v[0] * self.scale[0], v[1] * self.scale[1], v[2] * self.scale[2]];
            let p = [p[0] * cz - p[1] * sz, p[0] * sz + p[1] * cz, p[2]];
            let p = [p[0] * cy + p[2] * sy, p[1], -p[0] * sy + p[2] * cy];
            let p = [p[0], p[1] * cx - p[2] * sx, p[1] * sx + p[2] * cx];
            let p = if self.wy != 0.0 { [p[0] * cw + p[2] * sw, p[1], -p[0] * sw + p[2] * cw] } else { p };
            add(p, self.pos)
        }).collect();
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for p in world.iter() {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        let centre = if world.is_empty() { self.pos } else { mul(add(lo, hi), 0.5) };
        let radius = world.iter().map(|p| { let d = sub(*p, centre); dot(d, d) }).fold(0.0, f64::max).sqrt();
        self.cache = Some(Box::new(WorldCache { key, world, centre, radius }));
    }
}

/// An object's `material: { shader, u }` into its shader name and uniforms.
/// `texture`, `normalMap` (paths in the game's folder, or absolute; "" none),
/// `normalScale` and `textureRepeat: [u, v]` of an "add" or "set".
fn read_texture(a: &Json, dir: &str, o: &mut Obj) {
    let path = |t: String| if t.is_empty() || t.starts_with('/') { t } else { rg_core::vfs::join(dir, &t) };
    if let Json::Str(t) = a.get("texture") {
        o.texture = path(t);
    }
    if let Json::Str(t) = a.get("normalMap") {
        o.normal_map = path(t);
    }
    if !a.get("normalScale").is_null() {
        o.normal_k = a.get("normalScale").as_num(1.0).clamp(0.0, 8.0);
    }
    let scale = &mut o.uv_scale;
    let r: Vec<f64> = a.get("textureRepeat").items().iter().map(|v| v.as_num(1.0)).collect();
    if !r.is_empty() {
        *scale = [r[0], r.get(1).copied().unwrap_or(r[0])];
    }
    let off: Vec<f64> = a.get("uvOffset").items().iter().map(|v| v.as_num(0.0)).collect();
    if !off.is_empty() {
        o.uv_off = [off[0], off.get(1).copied().unwrap_or(0.0)];
    }
    if let Json::Str(m) = a.get("uvMode") {
        o.uv_world = m == "world";
    }
    let t = a.get("tint");
    let ts = t.items();
    if ts.len() >= 3 {
        // [r, g, b] factors (above 1 brightens)
        o.tint = [0, 1, 2].map(|k| ts[k].as_num(1.0).clamp(0.0, 4.0));
    } else if !t.is_null() {
        o.tint = color(&t, [1.0, 1.0, 1.0]);
    }
}

fn read_material(a: &Json, shader: &mut String, uniforms: &mut String) {
    let m = a.get("material");
    if let Json::Obj(_) = m {
        if let Json::Str(sh) = m.get("shader") {
            *shader = sh.clone();
        }
        if let Json::Obj(u) = m.get("u") {
            *uniforms = uniforms_text(&u);
        }
    }
}

/// A "splats" object's run (splats.rs): the file's x, y, z axes in the world,
/// file units to world units, colours over temperature (cold to hot).
struct SplatRun {
    run: crate::splats::Splats,
    axes: [V3; 3],
    scale: f64,
    palette: Vec<V3>,
    /// the density picture's pixels a screen pixel (0.5; less is cheaper and softer)
    res: f64,
    /// the biggest splat, screen pixels (80; less is cheaper close by)
    max: f64,
    /// look "gas": see-through dust (alpha 1 - exp(-density × thickness)),
    /// not a liquid surface
    gas: bool,
    /// how thick the gas is a splat (1.5)
    density: f64,
    /// material.shader: a game shader's name (rg.shader), "" for the engine's look
    shader: String,
    /// material.u: its uniforms as "name=1;tint=1,0.5,0.2" (u_ + name in the GLSL)
    uniforms: String,
}

impl SplatRun {
    fn new(run: crate::splats::Splats, a: &Json) -> SplatRun {
        let mut s = SplatRun { run, axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], scale: 1.0, palette: Vec::new(), res: 0.5, max: 80.0, gas: false, density: 1.5, shader: String::new(), uniforms: String::new() };
        s.set(a);
        if s.palette.is_empty() {
            s.palette = vec![[0.25, 0.08, 0.05], [0.65, 0.12, 0.04], [1.0, 0.42, 0.08], [1.0, 0.72, 0.3], [1.0, 0.9, 0.6]];
        }
        s
    }

    fn set(&mut self, a: &Json) {
        let ax = a.get("axes").items();
        if ax.len() >= 3 {
            for k in 0..3 {
                let v = ax[k].items();
                if v.len() >= 3 {
                    self.axes[k] = [v[0].as_num(0.0), v[1].as_num(0.0), v[2].as_num(0.0)];
                }
            }
        }
        self.scale = a.get("scale").as_num(self.scale);
        if let Json::Arr(v) = a.get("palette") {
            if !v.is_empty() {
                self.palette = v.iter().map(|c| color(c, [1.0; 3])).collect();
            }
        }
        self.run.time = a.get("time").as_num(self.run.time);
        self.res = a.get("res").as_num(self.res).clamp(0.1, 1.0);
        self.max = a.get("max").as_num(self.max).clamp(1.0, 200.0);
        if let Json::Str(l) = a.get("look") {
            self.gas = l == "gas";
        }
        self.density = a.get("density").as_num(self.density).clamp(0.01, 50.0);
        let m = a.get("material");
        if let Json::Obj(_) = m {
            if let Json::Str(sh) = m.get("shader") {
                self.shader = sh.clone();
            }
            if let Json::Obj(u) = m.get("u") {
                self.uniforms = uniforms_text(&u);
            }
        }
    }

    /// a place in the file into the world, from the object's place
    fn world(&self, pos: V3, p: V3) -> V3 {
        let k = self.scale;
        let a = &self.axes;
        [
            pos[0] + k * (a[0][0] * p[0] + a[1][0] * p[1] + a[2][0] * p[2]),
            pos[1] + k * (a[0][1] * p[0] + a[1][1] * p[1] + a[2][1] * p[2]),
            pos[2] + k * (a[0][2] * p[0] + a[1][2] * p[1] + a[2][2] * p[2]),
        ]
    }
}

/// The rings of one puff: (radius share, alpha share). Inner rings over outer
/// ones make it soft at the edge; the shares differ a little so that the rings
/// never merge into one path (the painter joins faces of one colour and alpha).
const PUFF_RINGS: [(f64, f64); 4] = [(1.0, 0.22), (0.78, 0.26), (0.56, 0.3), (0.34, 0.34)];

/// A puff's rings on the screen: (corners, alpha share), outer first; empty when
/// it is behind the eye, too small or off the screen. v: the centre in view space.
fn puff_rings(v: V3, r: f64, focal: f64, w: f64, h: f64, near: f64) -> Vec<(Vec<f64>, f64)> {
    puff_rings_of(v, r, focal, w, h, near, &PUFF_RINGS)
}

/// A dust lump's two rings (alpha shares a little apart from PUFF_RINGS').
const DUST_RINGS: [(f64, f64); 2] = [(1.0, 0.41), (0.55, 0.57)];
const DUST_LUMPS: usize = 5;

/// A "dust" puff: DUST_LUMPS lumps round the centre (in the view plane), turned
/// by seed and age and drifting apart as it ages, each lump fading and shrinking:
/// a cloud of dust that breaks up and turns (Tero: Chicxulub's debris).
/// pf: x y z r alpha bright seed age; v: the centre in view space.
fn dust_rings(v: V3, pf: &[f64], focal: f64, w: f64, h: f64, near: f64) -> Vec<(Vec<f64>, f64)> {
    let mut out = Vec::new();
    for (c, lr, fade) in dust_lumps(v, pf) {
        for (pts, k) in puff_rings_of(c, lr, focal, w, h, near, &DUST_RINGS) {
            out.push((pts, k * fade));
        }
    }
    out
}

/// The lumps of a "dust" puff: (centre in view space, radius, how much of its alpha).
fn dust_lumps(v: V3, pf: &[f64]) -> Vec<(V3, f64, f64)> {
    let (r, seed, age) = (pf[3], pf[6], pf[7].clamp(0.0, 1.0));
    let spin = 1.0 + 2.5 * seed.fract();
    (0..DUST_LUMPS).map(|j| {
        let hj = ((seed * 7.31 + j as f64 * 3.17).sin() * 43758.5453).fract().abs();
        let th = seed * std::f64::consts::TAU + j as f64 * std::f64::consts::TAU / DUST_LUMPS as f64 + age * spin * std::f64::consts::TAU;
        let d = r * (0.18 + 0.75 * age) * (0.6 + 0.6 * hj);
        let lr = r * (0.62 - 0.3 * age) * (0.75 + 0.5 * hj);
        ([v[0] + th.cos() * d, v[1] + th.sin() * d, v[2]], lr, (1.0 - 0.55 * age) * (0.7 + 0.3 * hj))
    }).collect()
}

/// A soft disc's alpha for a dust lump's: as much light in all as DUST_RINGS'
/// two rings give (0.58 of the alpha on the average; a soft disc gives 0.51).
const DUST_SOFT: f64 = 1.14;

fn puff_rings_of(v: V3, r: f64, focal: f64, w: f64, h: f64, near: f64, set: &[(f64, f64)]) -> Vec<(Vec<f64>, f64)> {
    if v[2] < near + r * 0.5 {
        return Vec::new();
    }
    let pr = r / v[2] * focal;
    let (cx, cy) = (w / 2.0 + v[0] / v[2] * focal, h / 2.0 - v[1] / v[2] * focal);
    if pr < 0.4 || cx + pr < 0.0 || cy + pr < 0.0 || cx - pr > w || cy - pr > h {
        return Vec::new();
    }
    let rings: &[(f64, f64)] = if pr < 3.0 { &set[set.len() / 2..set.len() / 2 + 1] } else { set };
    let sides = (8.0 + pr / 5.0).clamp(8.0, 20.0) as usize;
    rings.iter().map(|&(k, a)| {
        let mut pts = Vec::with_capacity(sides * 2);
        for i in 0..sides {
            let t = i as f64 / sides as f64 * std::f64::consts::TAU;
            pts.push(cx + t.cos() * pr * k);
            pts.push(cy + t.sin() * pr * k);
        }
        (pts, if pr < 3.0 { 0.8 } else { a })
    }).collect()
}

/// A puff on the GL path: its rim on the screen (x, y a corner), or None
/// where the painter's rings are kept (behind the eye, off the screen, or a
/// speck of under 3 pixels, which is one flat ring either way).
fn puff_disc(v: V3, r: f64, focal: f64, w: f64, h: f64, near: f64) -> Option<Vec<f64>> {
    if v[2] < near + r * 0.5 {
        return None;
    }
    let pr = r / v[2] * focal;
    let (cx, cy) = (w / 2.0 + v[0] / v[2] * focal, h / 2.0 - v[1] / v[2] * focal);
    if pr < 3.0 || cx + pr < 0.0 || cy + pr < 0.0 || cx - pr > w || cy - pr > h {
        return None;
    }
    let sides = (8.0 + pr / 5.0).clamp(8.0, 32.0) as usize;
    let mut pts = Vec::with_capacity(sides * 2);
    for i in 0..sides {
        let t = i as f64 / sides as f64 * std::f64::consts::TAU;
        pts.push(cx + t.cos() * pr);
        pts.push(cy + t.sin() * pr);
    }
    Some(pts)
}

/// A soft puff's light across it, as a share of its colour: SOFT_MID[0] in the
/// middle, SOFT_MID[2] at SOFT_MID[1] of the radius, nothing at the rim, straight
/// between. As much light in all as PUFF_RINGS' four rings give, and about as
/// bright in the middle (their 1.12), only without the rings' steps.
const SOFT_MID: [f64; 3] = [1.22, 0.55, 0.75];

/// The see-through triangles of a soft puff (scene `tris`): `rim` its corners
/// round the middle (x, y, depth), `c` its colour times its alpha.
fn soft_disc(tris: &mut Vec<f32>, rim: &[V3], c: V3) {
    let n = rim.len();
    if n < 3 {
        return;
    }
    let mid = rim.iter().fold([0.0; 3], |m, p| add(m, *p));
    let mid = mul(mid, 1.0 / n as f64);
    let ring: Vec<V3> = rim.iter().map(|p| add(mid, mul(sub(*p, mid), SOFT_MID[1]))).collect();
    let (ca, cb) = (mul(c, SOFT_MID[0]), mul(c, SOFT_MID[2]));
    let mut put = |p: V3, k: V3| tris.extend_from_slice(&[p[0] as f32, p[1] as f32, p[2] as f32, k[0] as f32, k[1] as f32, k[2] as f32]);
    for i in 0..n {
        let j = (i + 1) % n;
        put(mid, ca); put(ring[i], cb); put(ring[j], cb);
        put(ring[i], cb); put(rim[i], [0.0; 3]); put(rim[j], [0.0; 3]);
        put(ring[i], cb); put(rim[j], [0.0; 3]); put(ring[j], cb);
    }
}

struct Light {
    id: String,
    kind: String,
    color: V3,
    intensity: f64,
    pos: V3,
    range: f64,
    /// "env": the colour above the horizon
    sky: V3,
    /// a point light made a spot: its way (unit) and the cosine of its half angle
    cone: Option<(V3, f64)>,
}

/// Under water (rg.three("scene", { water })): instead of the fog, what lies
/// `d` metres away keeps exp(-(absorb + scatter) d) of each colour and takes
/// the rest from `color` (the water's own glow), so red goes first and far
/// things turn blue-green. The light from above (directional and ambient)
/// has come down through the water: at depth `surface - y` it keeps
/// exp(-absorb depth) of each colour. Faces turned up to a directional
/// light get caustics: the bright net that the waves focus onto the
/// bottom, moving with `time`, `causticScale` metres across, `caustics`
/// strong (0…1), fainter and softer deeper down. All of it is in the light
/// the engine works out at a face or corner, so every host draws it.
#[derive(Clone, Copy)]
pub struct Water {
    pub surface: f64,
    pub color: V3,
    pub absorb: V3,
    pub scatter: f64,
    pub caustics: f64,
    pub scale: f64,
    pub time: f64,
    /// the sky above the surface as seen through it (Snell's window)
    pub sky: V3,
    /// the way to the sun in the air (unit; from the first directional light)
    pub sun: V3,
    pub sun_color: V3,
}

impl Water {
    fn from(a: &Json, old: Option<Water>) -> Water {
        let o = old.unwrap_or(Water { surface: 0.0, color: [0.05, 0.25, 0.32], absorb: [0.45, 0.07, 0.04], scatter: 0.06, caustics: 0.6, scale: 3.0, time: 0.0,
            sky: [0.75, 0.88, 1.0], sun: [0.0, 1.0, 0.0], sun_color: [1.0, 1.0, 1.0] });
        let absorb = match a.get("absorb") {
            Json::Arr(v) if v.len() >= 3 => [v[0].as_num(0.45), v[1].as_num(0.07), v[2].as_num(0.04)],
            _ => o.absorb,
        };
        Water {
            surface: a.get("surface").as_num(o.surface),
            // a colour as "#rrggbb", or [r, g, b] in 0…1 (light: may go past 1)
            color: match a.get("color") {
                Json::Null => o.color,
                Json::Arr(v) if v.len() >= 3 => [v[0].as_num(0.0), v[1].as_num(0.0), v[2].as_num(0.0)],
                c => color(&c, o.color),
            },
            absorb,
            scatter: a.get("scatter").as_num(o.scatter),
            caustics: a.get("caustics").as_num(o.caustics),
            scale: a.get("causticScale").as_num(o.scale).max(0.05),
            time: a.get("time").as_num(o.time),
            sky: if a.get("sky").is_null() { o.sky } else { color(&a.get("sky"), o.sky) },
            sun: o.sun,
            sun_color: o.sun_color,
        }
    }

    /// The water itself seen from height y0 along the unit way d, as far as
    /// the light goes (or up to the surface): sunlight scattered into the
    /// ray all along it. The light at height y is exp(-absorb (surface - y))
    /// of the light just under the surface, and the ray loses
    /// exp(-(absorb + scatter) s) over s metres, so the sum along the ray is
    /// color * σt / k * (1 - exp(-k s_max)) with k = σt - absorb * d.y: up
    /// it brightens towards the surface, down it goes dark, and the deeper
    /// the eye the darker and bluer all of it. `color` is the water's glow
    /// looking level just under the surface. A little forward scattering
    /// round the sun's way under water.
    pub fn backdrop(&self, y0: f64, d: V3) -> V3 {
        let c = self.inscatter(y0, d, f64::INFINITY);
        if d[1] <= 1e-6 {
            return c;
        }
        // a way up meets the (calm) surface: what is seen there, dimmed by the water between
        let depth = (self.surface - y0).max(0.0);
        let s = depth / d[1];
        let p = [d[0] * s, self.surface, d[2] * s];
        let sc = self.surface_seen([0.0, 1.0, 0.0], d, p);
        let mut o = c;
        for i in 0..3 {
            o[i] += sc[i] * (-(self.absorb[i] + self.scatter) * s).exp();
        }
        o
    }

    /// The light scattered into a ray `dist` long (see `backdrop`).
    fn inscatter(&self, y0: f64, d: V3, dist: f64) -> V3 {
        let depth = (self.surface - y0).max(0.0);
        let smax = if d[1] > 1e-6 { (depth / d[1]).min(dist) } else { dist };
        let sw = self.sun_water();
        let cs = dot(d, sw).max(0.0);
        // sea water scatters mostly forwards, and the light comes from above:
        // little of it turns back up to an eye that looks down. Measured under
        // water the light from straight below is about a fifth of the light
        // from the side (and that a tenth of the light from above), so the
        // deep under a diver is dark. Looking down: 0.3 of the level look
        // here, on top of the longer way's loss below (st / k).
        let phase = (0.8 + 0.6 * cs.powi(4) + 0.8 * cs.powi(24)) * (1.0 + 0.7 * d[1].min(0.0));
        let mut o = [0.0; 3];
        for i in 0..3 {
            let st = self.absorb[i] + self.scatter;
            let k = (st - self.absorb[i] * d[1]).max(1e-4);
            let fill = if smax.is_finite() { 1.0 - (-k * smax).exp() } else { 1.0 };
            o[i] = self.color[i] * st / k * (-self.absorb[i] * depth).exp() * fill * phase;
        }
        o
    }

    /// The sun's way under water: bent down towards the vertical (Snell).
    fn sun_water(&self) -> V3 {
        let s = self.sun;
        let h = (s[0] * s[0] + s[2] * s[2]).sqrt();
        if h < 1e-6 {
            return [0.0, 1.0, 0.0];
        }
        let sin_t = (h / 1.333).min(1.0);
        let cos_t = (1.0 - sin_t * sin_t).sqrt();
        [s[0] / h * sin_t, cos_t, s[2] / h * sin_t]
    }

    /// The surface seen from below at p, from the eye, with the wave's
    /// normal n (unit, out of the water): inside Snell's window (about 49°
    /// from the normal) the sky and the sun come through, bent, less what
    /// the surface mirrors (Fresnel); outside it the surface is a mirror of
    /// the water below (total internal reflection). Each wave tilts its
    /// own window, which makes the bright and dark net of a real surface.
    pub fn surface_color(&self, n: V3, p: V3, eye: V3) -> V3 {
        self.surface_seen(n, norm(sub(p, eye)), p)
    }

    /// `surface_color` for the unit way v from the eye.
    fn surface_seen(&self, n: V3, v: V3, p: V3) -> V3 {
        let n = if n[1] < 0.0 { mul(n, -1.0) } else { n };
        let c = dot(v, n);
        let refl = |c: f64| -> V3 {
            let r = norm(sub(v, mul(n, 2.0 * c)));
            let r = if r[1] > -0.02 { norm([r[0], -0.02, r[2]]) } else { r };
            self.backdrop(p[1] - 0.01, r)
        };
        if c <= 0.0 {
            return refl(c.max(0.0));
        }
        let (n1, n2) = (1.333, 1.0);
        let sin_i = (1.0 - c * c).max(0.0).sqrt();
        let sin_t = n1 / n2 * sin_i;
        if sin_t >= 1.0 {
            return refl(c);
        }
        let cos_t = (1.0 - sin_t * sin_t).sqrt();
        let rs = (n1 * c - n2 * cos_t) / (n1 * c + n2 * cos_t);
        let rp = (n1 * cos_t - n2 * c) / (n1 * cos_t + n2 * c);
        let r = ((rs * rs + rp * rp) / 2.0).clamp(0.0, 1.0);
        let eta = n1 / n2;
        // the way out into the air
        let t = norm(add(mul(v, eta), mul(n, cos_t - eta * c)));
        let s = dot(t, self.sun).max(0.0);
        // the sun and its glow: soft enough that a corner-lit wave keeps it round
        let glare = s.powi(150) * 6.0 + s.powi(24) * 0.9 + s.powi(4) * 0.15;
        let sky = add(mul(self.sky, 0.45 + 0.3 * t[1].max(0.0)), mul(self.sun_color, glare));
        add(mul(sky, 1.0 - r), mul(refl(c), r))
    }

    /// How much of each colour the light from above keeps at height y.
    fn down(&self, y: f64) -> V3 {
        let d = (self.surface - y).max(0.0);
        [(-self.absorb[0] * d).exp(), (-self.absorb[1] * d).exp(), (-self.absorb[2] * d).exp()]
    }

    /// What an eye at height y0 sees of colour `c` `dist` away along the
    /// unit way d: c dimmed by the water between, plus the light the water
    /// scatters into that stretch (see `backdrop`).
    fn seen(&self, c: V3, dist: f64, y0: f64, d: V3) -> V3 {
        let add_in = self.inscatter(y0, d, dist.max(0.0));
        let mut o = [0.0; 3];
        for i in 0..3 {
            let k = (-(self.absorb[i] + self.scatter) * dist.max(0.0)).exp();
            o[i] = c[i] * k + add_in[i];
        }
        o
    }

    /// The caustics' light at (x, z), y deep: about 1 on average, bright
    /// threads up to ~3 and dim cells between, fading towards 1 deeper down.
    pub fn caustic(&self, x: f64, y: f64, z: f64) -> f64 {
        if self.caustics <= 0.0 {
            return 1.0;
        }
        let depth = (self.surface - y).max(0.0);
        // the net grows and blurs with depth (the waves' lenses focus less)
        let s = self.scale * (1.0 + depth * 0.04);
        let v = caustic_net(x / s, z / s, self.time * 0.6);
        let fade = self.caustics * (-depth / 25.0).exp();
        // deeper the threads soften (a power below 1); minus the net's mean
        // there, so the floor is as bright on average as without caustics
        let p = 0.5 + 0.5 * (-depth / 15.0).exp();
        1.0 + fade * 3.5 * (v.powf(p) - 0.92 * 0.15f64.powf(p))
    }
}

/// A tiling net of bright threads 0…1 (the well-known turbulent sine
/// iteration for water caustics), one period across a unit.
pub fn caustic_net(u: f64, v: f64, t: f64) -> f64 {
    const TAU: f64 = std::f64::consts::TAU;
    let px = (u * TAU).rem_euclid(TAU) - 250.0;
    let py = (v * TAU).rem_euclid(TAU) - 250.0;
    let (mut ix, mut iy) = (px, py);
    let mut c = 1.0;
    let inten = 0.005;
    for n in 0..4 {
        let tt = t * (1.0 - 3.5 / (n as f64 + 1.0));
        let nx = px + (tt - ix).cos() + (tt + iy).sin();
        let ny = py + (tt - iy).sin() + (tt + ix).cos();
        ix = nx;
        iy = ny;
        let a = px / ((ix + tt).sin() / inten);
        let b = py / ((iy + tt).cos() / inten);
        c += 1.0 / (a * a + b * b).sqrt().max(1e-6);
    }
    c /= 4.0;
    let c = (1.17 - c.powf(1.4)).abs();
    c.powi(8).min(1.0)
}

/// The scene's air (rg.three("scene", { fog })): linear between near and far
/// (`fog: [near, far]` or a number: far, near at 0.3 of it), or exponential
/// by distance (`fog: { type: "exp" | "exp2", density, height, falloff }`),
/// thinning upwards from `height` by e every 1/falloff units when falloff > 0
/// (a valley's haze between the towers, clear above). shaders/lib/fog.glsl
/// works the same per pixel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fog {
    /// 1 linear, 2 exp, 3 exp2
    pub mode: u8,
    /// linear: near; exp: density
    pub a: f64,
    /// linear: far; exp: the height the air thins from
    pub b: f64,
    /// how fast it thins upwards (1/units), 0: the same at every height
    pub falloff: f64,
}

impl Fog {
    pub fn from_json(v: &Json) -> Option<Fog> {
        match v {
            Json::Arr(x) if x.len() >= 2 => {
                let (n, f) = (x[0].as_num(10.0), x[1].as_num(50.0));
                if f > n { Some(Fog { mode: 1, a: n, b: f, falloff: 0.0 }) } else { None }
            }
            Json::Num(n) if *n > 0.0 => Some(Fog { mode: 1, a: n * 0.3, b: *n, falloff: 0.0 }),
            Json::Obj(_) => {
                let t = v.get("type").as_str();
                if t == "exp" || t == "exp2" {
                    let d = v.get("density").as_num(0.02);
                    if d <= 0.0 { return None; }
                    Some(Fog { mode: if t == "exp" { 2 } else { 3 }, a: d, b: v.get("height").as_num(0.0), falloff: v.get("falloff").as_num(0.0).max(0.0) })
                } else {
                    let (n, f) = (v.get("near").as_num(10.0), v.get("far").as_num(50.0));
                    if f > n { Some(Fog { mode: 1, a: n, b: f, falloff: 0.0 }) } else { None }
                }
            }
            _ => None,
        }
    }

    /// The share of the fog's colour (0…1) a point `dist` away at height `py`
    /// takes, seen from height `ey`.
    pub fn amount(&self, dist: f64, ey: f64, py: f64) -> f64 {
        if self.mode == 1 {
            return ((dist - self.a) / (self.b - self.a)).clamp(0.0, 1.0);
        }
        let mut od = self.a * dist.max(0.0);
        if self.falloff > 0.0 {
            let (x, y) = (self.falloff * (ey - self.b), self.falloff * (py - self.b));
            let d = y - x;
            od *= if d.abs() < 1e-4 { (-x).exp() } else { ((-x).exp() - (-y).exp()) / d };
        }
        if self.mode == 2 { 1.0 - (-od).exp() } else { 1.0 - (-od * od).exp() }
    }

    /// How far the fog hides everything (the endless floor's reach).
    pub fn reach(&self) -> f64 {
        match self.mode {
            1 => self.b,
            2 => 4.6 / self.a,
            _ => 2.15 / self.a,
        }
    }

    /// rg_fog for the shaders: mode, a, b, falloff.
    pub fn uniform(&self) -> [f64; 4] {
        [self.mode as f64, self.a, self.b, self.falloff]
    }
}

/// The screen passes after the 3D layer (rg.three("scene", { post: { bloom,
/// tonemap, exposure, vignette } })), drawn by a GL host (rg_gl post.rs) and
/// skipped by the others. `bloom: { intensity, threshold, knee, radius }`:
/// what is brighter than threshold (0…1, softened over knee) spreads over the
/// screen, radius 1…6 halvings; `tonemap: "aces"`; `exposure`: a factor
/// before it; `vignette: { amount, softness }` darkens the corners.
/// The passes take the whole scene (`post_span`): its sky, stars, globes,
/// 3D layer and splats, so a planet blooms and tone maps with its meshes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Post {
    pub bloom: f64,
    pub threshold: f64,
    pub knee: f64,
    pub radius: f64,
    pub tonemap: bool,
    pub exposure: f64,
    pub vignette: f64,
    pub vsoft: f64,
    /// depth of field: the largest circle of confusion in px at 1080 high (0: off)
    pub dof: f64,
    /// the distance in focus, and how far either side of it stays sharp
    pub focus: f64,
    pub range: f64,
    /// light shafts from the first directional light: intensity (0: off) and
    /// how much weaker each step away from the pixel is (0.96)
    pub shafts: f64,
    pub decay: f64,
}

impl Default for Post {
    fn default() -> Post {
        Post { bloom: 0.0, threshold: 0.8, knee: 0.2, radius: 5.0, tonemap: false, exposure: 1.0, vignette: 0.0, vsoft: 0.5, dof: 0.0, focus: 20.0, range: 0.0, shafts: 0.0, decay: 0.96 }
    }
}

impl Post {
    pub fn from_json(v: &Json) -> Post {
        let mut p = Post::default();
        if let Json::Bool(false) = v {
            return Post::default();
        }
        match v.get("bloom") {
            Json::Bool(true) => { p.bloom = 0.8; p.threshold = 0.8; p.knee = 0.2; p.radius = 5.0; }
            b @ Json::Obj(_) => {
                p.bloom = b.get("intensity").as_num(0.8).max(0.0);
                p.threshold = b.get("threshold").as_num(0.8).clamp(0.0, 4.0);
                p.knee = b.get("knee").as_num(0.2).clamp(0.0, 1.0);
                p.radius = b.get("radius").as_num(5.0).clamp(1.0, 6.0).round();
            }
            Json::Num(n) => { p.bloom = n.max(0.0); p.threshold = 0.8; p.knee = 0.2; p.radius = 5.0; }
            _ => {}
        }
        p.tonemap = matches!(v.get("tonemap"), Json::Bool(true)) || v.get("tonemap").as_str() == "aces";
        p.exposure = v.get("exposure").as_num(1.0).max(0.0);
        match v.get("vignette") {
            Json::Num(n) => { p.vignette = n.clamp(0.0, 1.0); p.vsoft = 0.5; }
            Json::Bool(true) => { p.vignette = 0.4; p.vsoft = 0.5; }
            g @ Json::Obj(_) => {
                p.vignette = g.get("amount").as_num(0.4).clamp(0.0, 1.0);
                p.vsoft = g.get("softness").as_num(0.5).clamp(0.01, 1.0);
            }
            _ => {}
        }
        if let d @ Json::Obj(_) = v.get("dof") {
            p.dof = d.get("blur").as_num(8.0).clamp(0.0, 32.0);
            p.focus = d.get("focus").as_num(20.0).max(0.0);
            p.range = d.get("range").as_num(0.0).max(0.0);
        }
        match v.get("shafts") {
            Json::Bool(true) => p.shafts = 0.6,
            Json::Num(n) => p.shafts = n.clamp(0.0, 8.0),
            g @ Json::Obj(_) => {
                p.shafts = g.get("intensity").as_num(0.6).clamp(0.0, 8.0);
                p.decay = g.get("decay").as_num(0.96).clamp(0.5, 1.0);
            }
            _ => {}
        }
        p
    }

    /// Nothing to do: the layer is drawn straight into the frame.
    pub fn off(&self) -> bool {
        self.bloom <= 0.0 && !self.tonemap && self.vignette <= 0.0 && self.dof <= 0.0 && self.shafts <= 0.0 && (self.exposure - 1.0).abs() < 1e-6
    }

    /// The 3D layer command's extra numbers: version 1, bloom intensity,
    /// threshold, knee, radius, tonemap, exposure, vignette, its softness;
    /// with depth of field also its largest circle, focus, range and the
    /// frame's depth range (near, far: how the depth buffer maps to distance);
    /// with light shafts (and the sun on the screen's side: `sun` its place,
    /// uv from the bottom left, how much it faces the eye 0..1, and colour)
    /// also their intensity, the sun's place, colour and the decay; none when off.
    pub fn extras(&self, depth: (f64, f64), sun: Option<([f64; 2], f64, V3)>) -> Vec<f32> {
        if self.off() {
            return Vec::new();
        }
        let mut v = vec![1.0, self.bloom, self.threshold, self.knee, self.radius, if self.tonemap { 1.0 } else { 0.0 }, self.exposure, self.vignette, self.vsoft];
        let ranged = depth.0 > 0.0 && depth.1 > depth.0;
        let sun = sun.filter(|_| self.shafts > 0.0);
        if (self.dof > 0.0 && ranged) || sun.is_some() {
            let dof = if ranged { self.dof } else { 0.0 };
            v.extend_from_slice(&[dof, self.focus, self.range, depth.0, depth.1]);
        }
        if let Some((uv, k, c)) = sun {
            v.extend_from_slice(&[self.shafts * k, uv[0], uv[1], c[0], c[1], c[2], self.decay]);
        }
        v.iter().map(|&x| x as f32).collect()
    }
}

pub struct Scene {
    pub active: bool,
    pub water: Option<Water>,
    /// the eye the frame is drawn from (for the water's way-dependent fog)
    fog_eye: std::cell::Cell<V3>,
    /// the first directional light's way and colour (the water's sun)
    sun_of_light: Option<(V3, V3)>,
    objs: Vec<Obj>,
    lights: Vec<Light>,
    sky: Option<(V3, V3)>,
    fog: Option<Fog>,
    fog_color: V3,
    /// `shadows`: size, res, depth, bias (None: none)
    shadow: Option<[f64; 4]>,
    /// the shadow map's frame: its number and middle (the world), the same for both eyes
    shadow_at: (u64, V3),
    /// which VR eye `render_eye` draws (the first sets the frame's shadow map)
    pub eye_no: usize,
    ground: Option<(f64, V3)>,
    /// `wind`: its way (x, z) and strength, for the trees; and the frames' time (s)
    wind: [f64; 3],
    time: f64,
    cam: V3,
    look: V3,
    /// the camera's up (default world up): a ship can roll over
    up: V3,
    fov: f64,
    /// the near plane, in the game's units (camera `near`; 0.05)
    near: f64,
    /// the depth range of the last frame (`steady_range`)
    depth_range: (f64, f64),
    /// polygons drawn in the last frame
    pub drawn: usize,
    /// the host draws depth-tested triangles (set by the engine every frame)
    pub gl: bool,
    /// the host draws the whole stream with GL (rg_gl): the scene's objects
    /// are triangles even with globes and stars, and a layer command (kind 9)
    /// in the stream says where they go
    pub unified: bool,
    /// the host draws textured globes itself (draw kind 8, draw.rs `sphere`)
    pub textures: bool,
    /// the host draws a sphere command only inside a window (a planet's
    /// `detail` pictures)
    pub detail: bool,
    /// the host draws real heights (globe.rs `height`)
    pub terrain: bool,
    /// the game's folder (textures are given in it)
    pub dir: String,
    /// the host draws liquid splats (draw kind 10; set by the engine every frame)
    pub splats_ok: bool,
    /// the bytes of the mesh file (`src`) the next add reads (lib.rs reads them)
    pub mesh_bytes: Option<Vec<u8>>,
    /// a glTF model's parts the next add reads (`set_gltf`), each with its picture
    mesh_gltf: Option<Vec<(Mesh, GltfPics)>>,
    /// textured meshes' pictures read on the CPU (`pictures_wanted`), None: unreadable
    pics: std::collections::HashMap<String, Option<std::rc::Rc<crate::picture::Pic>>>,
    /// the bytes of the "splats" file the next add reads (lib.rs reads them)
    pub splat_bytes: Option<Vec<u8>>,
    /// the game's shaders (rg.shader): name and rg_shader key ("" when it failed)
    shaders: Vec<(String, String)>,
    /// the last frame's triangles when `gl`: 6 floats a corner, x, y (the
    /// game's units, as the draw stream), depth 0 (near) … 1 (far), r, g, b (0…1).
    /// See-through faces (`opacity` below 1) come last, far ones first, with
    /// depth + 2 (2…3) and their colour already times the opacity: the host
    /// draws them at depth - 2, adding their colour (alpha 0 under premultiplied
    /// blending); a host that does not know this clips them away.
    /// Empty when the scene is off or drawn with the painter.
    pub tris: Vec<f32>,
    /// VR: the eye the triangles are drawn for (xr.rs), else the game camera
    pub eye: Option<crate::xr::Eye>,
    /// VR in a headset: the frame's own picture of the scene is not drawn
    /// (each eye's is, by `render_eye`)
    pub eyes_only: bool,
    /// A JSX world is drawn after this scene (lib.rs): a host that draws by layers gets
    /// this scene's layer without its see-through triangles, which lib.rs puts in a
    /// layer of their own after the world's (`through_from`: where they start in `tris`)
    pub split_through: bool,
    /// the screen passes after the 3D layer (rg.three scene { post }), rg_gl
    pub post: Post,
    /// how many of `tris`' numbers, from the first see-through triangle, are backdrop
    /// faces (see-through objects with a layer below 0): they stay before a JSX world
    pub through_back: usize,
    /// Smooth lit meshes for per-pixel (Phong) light, only for a host that
    /// draws everything with GL (`unified`): 18 floats a corner, x, y, depth
    /// (as `tris`), the face's own colour r, g, b, the light that is the same
    /// everywhere on the face (ambient and point lights, worked out at the
    /// corner) r, g, b, the normal x, y, z and the way to the camera x, y, z
    /// (world, unit), shiny, fog 0…1, 0. The host adds the directional lights
    /// of `plights` a pixel (Blinn-Phong, power 24, as `shade_shiny`).
    pub ptris: Vec<f32>,
    /// the host draws meshes through a game's mesh() hook (rg.shader kind
    /// "mesh"; set by the engine every frame)
    pub mesh_ok: bool,
    /// Meshes with a game's mesh() hook (`material: { shader }`) or a picture
    /// (`texture`), when `mesh_ok`: 27 floats a corner, x, y, depth (as `tris`), the view
    /// depth z, the place in the world x, y, z, the normal x, y, z (unit,
    /// towards the eye's side), the engine's colour (lit, fogged) r, g, b, the
    /// object's own colour r, g, b, the light that is not the sun r, g, b and
    /// the sun's light without caustics r, g, b, the place on the picture
    /// u, v (times `textureRepeat`) and what a unit of the object's colour
    /// becomes on the screen there r, g, b (lit, fogged; 0 without a picture)
    /// (shaders/mesh/mesh.vs). Solid: drawn with the scene's depth, before `tris`.
    pub mtris: Vec<f32>,
    /// the hooks of `mtris`: rg_shader key ("" the engine's own), uniforms
    /// ("a=1;b=2,3"), first corner, corners and the picture's path ("" none)
    pub mbatches: Vec<(String, String, usize, usize, String)>,
    /// what every hook gets (MENV floats): the eye x, y, z, the water's time,
    /// water 0/1, its surface, colour r, g, b, absorb r, g, b, scatter, the
    /// sun's way x, y, z, its colour r, g, b, the sky r, g, b, caustics,
    /// caustic scale
    pub menv: Vec<f32>,
    /// the host draws meshes on the GPU (`gdraws`; rg_gl: set by the engine every frame)
    pub gpu_ok: bool,
    /// Meshes drawn on the GPU (rg_shader gpu.rs), when `gpu_ok`: solid objects
    /// that need nothing done per face on the CPU (no see-through, no blur, not
    /// lit per pixel on a flat screen): their corners stay on
    /// the GPU and each is one draw with its matrix from its own units to the
    /// world minus the eye, in f64 here; the GPU lights and projects them as
    /// the CPU does the other faces (shaders/mesh/gmesh.vs), with the same
    /// depth, so they and `tris` hide each other right. Drawn before `tris`.
    pub gdraws: Vec<GDraw>,
    /// the eye `gdraws` are placed from (their matrices' places are relative to it)
    pub gcam: [f64; 3],
    /// GPU meshes by their corners' hash: objects of one shape (a school's
    /// fish) share one, so that the host draws them as one instanced draw
    gshare: std::cell::RefCell<std::collections::HashMap<u64, std::rc::Weak<GMesh>>>,
    /// what the draws share (gpu.rs `GENV` floats): the view's right, up and
    /// forward, focal, its centre x and y, depth's near and far ends, the fog
    /// (on, near, far, colour), the lights' count and the lights (`GLIGHT` each)
    pub genv: Vec<f32>,
    /// the host keeps hooked meshes' corners on the GPU (`mgpu`; rg_gl, set by the
    /// engine every frame)
    pub mesh_gpu: bool,
    /// Hooked smooth meshes whose corners the host keeps on the GPU and turns into
    /// the view itself (rg_gl meshes.rs), instead of `mtris`' corners projected here
    /// each frame for each eye (Solar Pilot's gallery: six rocks of 20 000 triangles
    /// cost 21 ms a VR frame that way on a desktop's CPU, 26 MB to GL). Each: hook
    /// key, uniforms, the object's number, the corners' version (new numbers when
    /// they changed), the corners (GPU_STRIDE floats each: from the object's middle,
    /// then as `mtris`' after its first four), the triangles (corner numbers) and
    /// the view (`gpu_view`).
    pub mgpu: Vec<GpuMesh>,
    /// the host draws out-of-focus objects (`btris`; set by the engine every frame)
    pub blur_ok: bool,
    /// Dev tools (rg shot, rg run, the Quest's log): `render_gl` notes in `paths`
    /// how each mesh was drawn and why not on a faster path. Off: nothing is noted.
    pub diag: bool,
    /// The last frame's meshes that left the GPU path (`gdraws`), with `diag`.
    pub paths: Vec<PathNote>,
    /// The objects that are out of focus (`blur` above 0, solid), as `tris`, level by
    /// level: objects about as soft as each other share a level. The host (rg_gl
    /// blur.rs) paints each level into a small picture of its own, blurs it and lays
    /// it over the solid triangles of `tris`, the far levels first.
    pub btris: Vec<f32>,
    /// `btris`' levels: where in `tris` (a float index) the see-through triangles
    /// start (the levels go before them), how many levels, then 8 numbers a level:
    /// its first float and its end in `btris`, the blur's sigma in the view's units,
    /// the depth it is laid at (a little nearer than its nearest corner, so that a
    /// sharp thing in front of it stays in front and the ground under it does not
    /// cut its soft edge), and its box on the screen (x0, y0, x1, y1 in units)
    pub blurs: Vec<f32>,
    /// a layer of clouds (rg.three "clouds", clouds.rs)
    pub clouds: Option<crate::clouds::CloudLayer>,
    /// the cloud layer for a host that paints with GL (rg_gl clouds.rs): the numbers
    /// its rays are cast by (`CloudLayer::describe`), empty when there is none. The
    /// host lays the clouds over the solid triangles of `tris`, after the blurs.
    pub cloudv: Vec<f32>,
    /// the directional lights for `ptris` (at most 4), 8 floats each: the way
    /// to the light x, y, z (unit), intensity, colour r, g, b, the glint's
    /// strength (intensity, at most 1.5); then the fog's colour r, g, b and 0
    /// as the last 4 floats
    pub plights: Vec<f32>,
    /// a globe of map outlines (rg.three("globe", …)), drawn over the sky
    pub globe: Option<crate::globe::Globe>,
    planets: Vec<Planet>,
    sun: Option<V3>,
    stars: Vec<(V3, f64)>,
}

/// A globe placed in the scene (rg.three("planet", …)).
struct Planet {
    id: String,
    globe: crate::globe::Globe,
    pos: V3,
    r: f64,
    spin: f64,
    tilt: f64,
    glowing: bool,
    /// material.shader: a game shader's name (rg.shader, kind "surface"), "" for the engine's look
    shader: String,
    /// material.u as "name=1;tint=1,0.5,0.2" (u_ + name in the GLSL)
    uniforms: String,
}

impl Planet {
    /// The world directions of the globe's own x, y and z: its north pole is
    /// world up (tilted by `tilt` round z), and it turns by `spin` round its pole.
    fn axes(&self) -> [V3; 3] {
        let (ss, cs) = self.spin.sin_cos();
        let (st, ct) = self.tilt.sin_cos();
        // untilted: own z (north) = world y; own x, y in the world's x-z plane
        let x0 = [cs, 0.0, -ss];
        let y0 = [-ss, 0.0, -cs];
        let z0 = [0.0, 1.0, 0.0];
        let tilt = |v: V3| -> V3 { [v[0] * ct - v[1] * st, v[0] * st + v[1] * ct, v[2]] };
        [tilt(x0), tilt(y0), tilt(z0)]
    }
}

/// A burst spark on the screen (eye space `vh`, and `vt` where it was a
/// streak ago): four corners (x, y) with how much of its colour each carries,
/// and how bright it is. A square, or along its motion a thin kite: the tip
/// ahead, the head's sides, the tail (0: it fades out to there). A spark
/// smaller than half a pixel stays half a pixel and is dimmer by its area;
/// a long streak is dimmer, as a moving light is spread over its path. `max_px`:
/// the most its half width is (the burst's `maxPx`).
/// None: off the screen.
fn spark_shape(vh: V3, vt: Option<V3>, size: f64, focal: f64, w: f64, h: f64, near: f64, max_px: f64) -> Option<([[f64; 2]; 4], [f64; 4], f64)> {
    let mut px = size * focal / vh[2];
    let mut bright = 1.0;
    if px < 0.5 {
        bright = (px / 0.5) * (px / 0.5);
        px = 0.5;
    }
    let px = px.min(max_px);
    let x = w / 2.0 + vh[0] / vh[2] * focal;
    let y = h / 2.0 - vh[1] / vh[2] * focal;
    if let Some(t) = vt.filter(|t| t[2] >= near) {
        let tx = w / 2.0 + t[0] / t[2] * focal;
        let ty = h / 2.0 - t[1] / t[2] * focal;
        let (dx, dy) = (x - tx, y - ty);
        let l = (dx * dx + dy * dy).sqrt();
        if l > 1.5 * px {
            let (nx, ny) = (dx / l, dy / l);
            let (l, tx, ty) = if l > 400.0 { (400.0, x - nx * 400.0, y - ny * 400.0) } else { (l, tx, ty) };
            if (x.max(tx) < -px) || (y.max(ty) < -px) || (x.min(tx) > w + px) || (y.min(ty) > h + px) {
                return None;
            }
            // a short streak is thin: at most a fifth of its length to a side (a
            // short wide kite is a triangle on the screen)
            let px = px.min(l / 5.0).max(0.5);
            let (qx, qy) = (-ny * px, nx * px);
            let pts = [[x + nx * px, y + ny * px], [x + qx, y + qy], [tx, ty], [x - qx, y - qy]];
            return Some((pts, [1.0, 1.0, 0.0, 1.0], bright * (3.0 * px / l).sqrt().min(1.0)));
        }
    }
    if x < -px || y < -px || x > w + px || y > h + px {
        return None;
    }
    Some(([[x - px, y - px], [x + px, y - px], [x + px, y + px], [x - px, y + px]], [1.0; 4], bright))
}

/// How much of a streaked spark at `v` (eye space) is left when the eye is
/// close to it: a streak longer than half its distance from the eye is a line
/// across the whole view (and in VR at a different place in each eye), so it
/// fades out from a quarter and is gone at a half. 1 without a streak.
fn streak_near(v: V3, vel: V3, streak: f64) -> f64 {
    if streak <= 0.0 {
        return 1.0;
    }
    let len = dot(vel, vel).sqrt() * streak;
    let dist = dot(v, v).sqrt();
    (2.0 - 4.0 * len / dist.max(1e-9)).clamp(0.0, 1.0)
}

/// A burst particle's colour bucket: 5 bits a channel (the painter draws one
/// path a bucket).
fn burst_key(c: V3) -> u32 {
    let q = |x: f64| ((x.clamp(0.0, 1.0) * 31.0).round()) as u32;
    q(c[0]) << 10 | q(c[1]) << 5 | q(c[2])
}

/// A point (view space, the eye at 0) behind one of the planets' balls.
fn hidden(v: V3, discs: &[(V3, f64)]) -> bool {
    let l = dot(v, v).sqrt();
    if l <= 0.0 {
        return false;
    }
    let dir = mul(v, 1.0 / l);
    discs.iter().any(|(c, r)| {
        let t = dot(*c, dir);
        let d2 = dot(*c, *c) - t * t;
        d2 < r * r && t > 0.0 && t - (r * r - d2).sqrt() < l
    })
}

struct Poly {
    /// the sort key: (outer layer, outer depth, group, layer, depth); a poly
    /// of no group has its own layer and depth as the outer ones
    olayer: i32,
    odepth: f64,
    group: i32,
    layer: i32,
    depth: f64,
    pts: Vec<f32>,
    rgb: V3,
    /// 1 solid, less: see-through (Obj `opacity`)
    alpha: f64,
    /// several rings in `pts` (their ends, as DrawStream's), or empty: one
    ends: Vec<f32>,
    /// its colour added to what is under it (burst sparks)
    added: bool,
}

fn get3(a: &Json, keys: [&str; 3], d: V3) -> V3 {
    [a.get(keys[0]).as_num(d[0]), a.get(keys[1]).as_num(d[1]), a.get(keys[2]).as_num(d[2])]
}

impl Scene {
    pub fn new() -> Scene {
        let mut s = Scene {
            active: false,
            water: None,
            fog_eye: std::cell::Cell::new([0.0; 3]),
            sun_of_light: None,
            objs: Vec::new(),
            lights: Vec::new(),
            sky: None,
            fog: None,
            shadow: None,
            shadow_at: (0, [0.0; 3]),
            eye_no: 0,
            fog_color: [1.0, 1.0, 1.0],
            ground: None,
            wind: [0.8, 0.6, 0.4],
            time: 0.0,
            cam: [0.0, 4.0, 8.0],
            look: [0.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            fov: 50.0,
            near: 0.05,
            depth_range: (0.0, 0.0),
            drawn: 0,
            gl: false,
            unified: false,
            mesh_ok: false,
            mtris: Vec::new(),
            mbatches: Vec::new(),
            blur_ok: false,
            diag: false,
            paths: Vec::new(),
            mesh_gpu: false,
            mgpu: Vec::new(),
            btris: Vec::new(),
            blurs: Vec::new(),
            clouds: None,
            cloudv: Vec::new(),
            menv: Vec::new(),
            gpu_ok: false,
            gdraws: Vec::new(),
            gcam: [0.0; 3],
            gshare: Default::default(),
            genv: Vec::new(),
            ptris: Vec::new(),
            plights: Vec::new(),
            textures: false,
            detail: false,
            terrain: false,
            dir: String::new(),
            splats_ok: false,
            splat_bytes: None,
            mesh_bytes: None,
            mesh_gltf: None,
            pics: Default::default(),
            shaders: Vec::new(),
            tris: Vec::new(),
            eye: None,
            eyes_only: false,
            split_through: false,
            post: Post::default(),
            through_back: 0,
            globe: None,
            planets: Vec::new(),
            sun: None,
            stars: Vec::new(),
        };
        s.default_lights();
        s
    }

    fn default_lights(&mut self) {
        self.lights = vec![
            Light { id: "ambient".into(), kind: "ambient".into(), color: [1.0, 1.0, 1.0], intensity: 0.55, pos: [0.0; 3], range: 0.0, sky: [0.0; 3], cone: None },
            Light { id: "sun".into(), kind: "directional".into(), color: [1.0, 1.0, 1.0], intensity: 0.75, pos: [3.0, 6.0, 4.0], range: 0.0, sky: [0.0; 3], cone: None },
        ];
    }

    pub fn command(&mut self, op: &str, a: &Json) {
        match op {
            "clear" => {
                let dir = std::mem::take(&mut self.dir);
                *self = Scene::new();
                self.dir = dir;
                return;
            }
            "scene" => {
                let bg = a.get("background");
                if let Json::Arr(v) = &bg {
                    if v.len() >= 2 {
                        self.sky = Some((color(&v[0], [0.5; 3]), color(&v[1], [0.8; 3])));
                    }
                } else if !bg.is_null() {
                    let c = color(&bg, [0.5; 3]);
                    self.sky = Some((c, c));
                }
                let fog = a.get("fog");
                if !fog.is_null() {
                    self.fog = Fog::from_json(&fog);
                }
                match a.get("wind") {
                    Json::Null => {}
                    w @ Json::Obj(_) => {
                        let (x, z) = (w.get("x").as_num(0.0), w.get("z").as_num(0.0));
                        let l = (x * x + z * z).sqrt();
                        let way = if l > 1e-9 { [x / l, z / l] } else { [self.wind[0], self.wind[1]] };
                        self.wind = [way[0], way[1], w.get("strength").as_num(self.wind[2]).clamp(0.0, 4.0)];
                    }
                    w => self.wind[2] = w.as_num(0.0).clamp(0.0, 4.0),
                }
                if !a.get("post").is_null() {
                    self.post = Post::from_json(&a.get("post"));
                }
                match a.get("shadows") {
                    Json::Bool(true) => self.shadow = Some([30.0, 1024.0, 80.0, 0.002]),
                    Json::Bool(false) => self.shadow = None,
                    sh @ Json::Obj(_) => {
                        self.shadow = Some([
                            sh.get("size").as_num(30.0).max(0.1),
                            sh.get("res").as_num(1024.0).clamp(64.0, 4096.0).round(),
                            sh.get("depth").as_num(80.0).max(0.1),
                            sh.get("bias").as_num(0.002).max(0.0),
                        ])
                    }
                    _ => {}
                }
                if !a.get("fogColor").is_null() {
                    self.fog_color = color(&a.get("fogColor"), [1.0; 3]);
                } else if let Some((_, b)) = self.sky {
                    self.fog_color = b;
                }
                match a.get("water") {
                    Json::Null => {}
                    Json::Bool(false) => self.water = None,
                    w => self.water = Some(Water::from(&w, self.water)),
                }
                let g = a.get("ground");
                if g.is_null() {
                } else if let Json::Bool(false) = g {
                    self.ground = None;
                } else {
                    self.ground = Some((g.get("y").as_num(0.0), color(&g.get("color"), [0.4, 0.7, 0.3])));
                }
            }
            "camera" => {
                self.cam = get3(a, ["x", "y", "z"], self.cam);
                if let Json::Arr(v) = a.get("lookAt") {
                    if v.len() >= 3 {
                        self.look = [v[0].as_num(0.0), v[1].as_num(0.0), v[2].as_num(0.0)];
                    }
                }
                if let Json::Arr(v) = a.get("up") {
                    if v.len() >= 3 {
                        let up = norm([v[0].as_num(0.0), v[1].as_num(1.0), v[2].as_num(0.0)]);
                        if dot(up, up) > 0.5 {
                            self.up = up;
                        }
                    }
                }
                self.fov = a.get("fov").as_num(self.fov);
                // a world in kilometres seen from a metre away (VR at 1:1) needs it closer
                self.near = a.get("near").as_num(self.near).clamp(1e-7, 1e6);
            }
            "light" => {
                let id = a.get("id").as_str();
                if a.get("type").as_str() == "directional" && !self.lights.iter().any(|l| l.kind == "directional" && l.id != id) {
                    self.sun_of_light = Some((norm(get3(a, ["x", "y", "z"], [0.0, 5.0, 0.0])), color(&a.get("color"), [1.0; 3])));
                }
                let kind = { let k = a.get("type").as_str(); if k.is_empty() { "point".to_string() } else { k } };
                let l = Light {
                    id: id.clone(),
                    kind,
                    color: color(&a.get("color"), [1.0; 3]),
                    intensity: a.get("intensity").as_num(1.0),
                    pos: get3(a, ["x", "y", "z"], [0.0, 5.0, 0.0]),
                    range: a.get("range").as_num(10.0),
                    sky: color(&a.get("sky"), [0.0; 3]),
                    cone: match a.get("dir") {
                        Json::Arr(v) if v.len() >= 3 => Some((norm([v[0].as_num(0.0), v[1].as_num(0.0), v[2].as_num(-1.0)]), a.get("cone").as_num(0.5).cos())),
                        _ => None,
                    },
                };
                if let Some(old) = self.lights.iter_mut().find(|x| x.id == id) {
                    *old = l;
                } else {
                    self.lights.push(l);
                }
            }
            "add" => {
                self.active = true;
                let id = a.get("id").as_str();
                let size: Vec<f64> = a.get("size").items().iter().map(|v| v.as_num(1.0)).collect();
                let shape = a.get("shape").as_str();
                let label = if shape == "label" { Some(Label::new(a)) } else { None };
                let hf = shape == "heightfield";
                let o = Obj {
                    id: id.clone(),
                    uid: next_gen(),
                    label,
                    mesh: obj_mesh(a, &shape, &size, None),
                    hf: if hf { Some(size.clone()) } else { None },
                    color: color(&a.get("color"), [0.8, 0.8, 0.8]),
                    pos: get3(a, ["x", "y", "z"], [0.0; 3]),
                    rot: get3(a, ["rx", "ry", "rz"], [0.0; 3]),
                    scale: get3(a, ["sx", "sy", "sz"], [1.0; 3]),
                    visible: !matches!(a.get("visible"), Json::Bool(false)),
                    emissive: a.get("emissive").as_bool(),
                    double: a.get("double").as_bool() || shape == "plane",
                    shiny: a.get("shiny").as_num(0.0).clamp(0.0, 1.0),
                    env: a.get("env").as_num(0.0).clamp(0.0, 1.0),
                    smooth: a.get("smooth").as_bool() || a.get("surface").as_bool(),
                    wsurf: a.get("surface").as_bool(),
                    opacity: a.get("opacity").as_num(1.0).clamp(0.0, 1.0),
                    layer: a.get("layer").as_num(0.0) as i32,
                    wy: a.get("wy").as_num(0.0),
                    blur: a.get("blur").as_num(0.0).clamp(0.0, 50.0),
                    group: a.get("group").as_num(0.0) as i32,
                    puffs: a.get("puffs").items().iter().map(|v| v.as_num(0.0)).collect(),
                    dust: shape == "dust",
                    burst: if shape == "burst" { Some(Box::new(crate::burst::Burst::new(a))) } else { None },
                    parts: None,
                    trees: None,
                    splats: if shape == "splats" {
                        self.splat_bytes.take().and_then(crate::splats::Splats::new).map(|r| Box::new(SplatRun::new(r, a)))
                    } else {
                        None
                    },
                    shader: String::new(),
                    uniforms: String::new(),
                    texture: String::new(),
                    uv_scale: [1.0, 1.0],
                    uv_off: [0.0, 0.0],
                    uv_world: false,
                    tint: [1.0, 1.0, 1.0],
                    normal_map: String::new(),
                    normal_k: 1.0,
                    baked: String::new(),
                    forms: Vec::new(),
                    lod_px: Vec::new(),
                    lod_at: 0,
                    lod_r: 0.0,
                    lod_margin: a.get("lodMargin").as_num(0.15).clamp(0.0, 0.9),
                    gen: next_gen(),
                    cache: None,
                    corners: Default::default(),
                    gpu: Default::default(),
                    gmeshes: Default::default(),
                    gball: std::cell::Cell::new((0, [0.0; 3], 0.0)),
                };
                let mut o = o;
                if shape == "particles" {
                    o.parts = Some(Box::new(crate::particles::Particles::new(a, o.color)));
                }
                if shape == "tree" {
                    // (`mesh`: the coarsest level, for picking and hosts without GPU meshes)
                    let t = crate::tree::Trees::new(a, &self.dir);
                    o.mesh = Mesh::plain(t.grown.verts.clone(), t.grown.faces.clone());
                    o.mesh.cols = t.grown.cols.clone();
                    o.double = true;
                    o.trees = Some(Box::new(t));
                }
                // a baked mesh file: the object's mesh is one of its parts
                // (a glTF model: its parts are its primitives by picture, each with its picture)
                let (meshes, pics): (Vec<Mesh>, Vec<GltfPics>) = match self.mesh_gltf.take() {
                    Some(g) => g.into_iter().unzip(),
                    None => self.mesh_bytes.take().map(|b| mesh_file(&b)).unwrap_or_default().into_iter().map(|m| (m, GltfPics::default())).unzip(),
                };
                let mut parts: Vec<Option<Mesh>> = meshes.into_iter().map(Some).collect();
                if shape == "mesh" && !parts.is_empty() {
                    let k = a.get("part").as_num(0.0).max(0.0) as usize;
                    if let Some(m) = parts.get_mut(k).and_then(|m| m.take()) {
                        o.mesh = m;
                        if let Some(p) = pics.get(k) {
                            o.texture = p.texture.clone();
                            o.normal_map = p.normal.clone();
                            o.normal_k = p.normal_k;
                        }
                    }
                }
                read_texture(a, &self.dir, &mut o);
                lod_forms(&mut o, a, &shape, &size, &mut parts);
                if o.burst.is_none() && o.splats.is_none() {
                    read_material(a, &mut o.shader, &mut o.uniforms);
                }
                self.objs.retain(|x| x.id != id || id.is_empty());
                self.objs.push(o);
            }
            "set" => {
                let id = a.get("id").as_str();
                if let Some(o) = self.objs.iter_mut().find(|x| x.id == id) {
                    o.pos = get3(a, ["x", "y", "z"], o.pos);
                    o.rot = get3(a, ["rx", "ry", "rz"], o.rot);
                    o.wy = a.get("wy").as_num(o.wy);
                    o.scale = get3(a, ["sx", "sy", "sz"], o.scale);
                    if !a.get("color").is_null() {
                        o.color = color(&a.get("color"), o.color);
                    }
                    if let Json::Bool(v) = a.get("visible") {
                        o.visible = v;
                    }
                    if !a.get("shiny").is_null() {
                        o.shiny = a.get("shiny").as_num(0.0).clamp(0.0, 1.0);
                    }
                    if !a.get("env").is_null() {
                        o.env = a.get("env").as_num(0.0).clamp(0.0, 1.0);
                    }
                    if !a.get("blur").is_null() {
                        o.blur = a.get("blur").as_num(0.0).clamp(0.0, 50.0);
                    }
                    if !a.get("opacity").is_null() {
                        o.opacity = a.get("opacity").as_num(1.0).clamp(0.0, 1.0);
                    }
                    if !a.get("puffs").is_null() {
                        o.puffs = a.get("puffs").items().iter().map(|v| v.as_num(0.0)).collect();
                    }
                    if let Some(sp) = o.splats.as_mut() {
                        sp.set(a);
                    } else if o.burst.is_none() {
                        read_material(a, &mut o.shader, &mut o.uniforms);
                        read_texture(a, &self.dir, o);
                    }
                    if let Some(l) = o.label.as_mut() {
                        l.set(a);
                    }
                    if let Some(p) = o.parts.as_mut() {
                        p.set(a, o.color, false);
                    }
                    if let Some(t) = o.trees.as_mut() {
                        t.set(a);
                    }
                    if let Some(b) = o.burst.as_mut() {
                        b.time = a.get("time").as_num(b.time);
                        b.bright = a.get("bright").as_num(b.bright).max(0.0);
                        b.set_look(a);
                    }
                    if let Some(size) = &o.hf {
                        if !a.get("heights").is_null() {
                            let hs: Vec<f64> = a.get("heights").items().iter().map(|v| v.as_num(0.0)).collect();
                            o.mesh = heightfield(size, &hs);
                            o.gen = next_gen();
                        }
                    }
                }
            }
            "remove" => {
                let id = a.get("id").as_str();
                self.objs.retain(|x| x.id != id);
            }
            "planet" => {
                self.active = true;
                let id = a.get("id").as_str();
                if a.get("remove").as_bool() {
                    self.planets.retain(|p| p.id != id);
                    return;
                }
                let i = match self.planets.iter().position(|p| p.id == id) {
                    Some(i) => i,
                    None => {
                        let mut g = crate::globe::Globe::new();
                        // planets: no map grid, no borders, no glow unless asked for
                        g.command(&rg_core::json::parse(r#"{"grid":false,"border":false,"glow":false,"night":0.85}"#));
                        self.planets.push(Planet { id: id.clone(), globe: g, pos: [0.0; 3], r: 1.0, spin: 0.0, tilt: 0.0, glowing: false, shader: String::new(), uniforms: String::new() });
                        self.planets.len() - 1
                    }
                };
                let p = &mut self.planets[i];
                p.pos = get3(a, ["x", "y", "z"], p.pos);
                p.r = a.get("r").as_num(p.r);
                p.spin = a.get("spin").as_num(p.spin);
                p.tilt = a.get("tilt").as_num(p.tilt);
                if let Json::Bool(v) = a.get("glowing") {
                    p.glowing = v;
                }
                let m = a.get("material");
                if let Json::Obj(_) = m {
                    if let Json::Str(sh) = m.get("shader") {
                        p.shader = sh.clone();
                    }
                    if let Json::Obj(u) = m.get("u") {
                        p.uniforms = uniforms_text(&u);
                    }
                }
                p.globe.command(a);
                p.globe.texture_in(&self.dir);
            }
            "clouds" => {
                // a layer of clouds with thickness (clouds.rs); false takes it away
                if let Json::Bool(false) = a {
                    self.clouds = None;
                } else {
                    self.active = true;
                    self.clouds.get_or_insert_with(crate::clouds::CloudLayer::default).command(a);
                }
            }
            "space" => {
                self.active = true;
                if let Json::Arr(v) = a.get("sun") {
                    if v.len() >= 3 {
                        self.sun = Some([v[0].as_num(0.0), v[1].as_num(0.0), v[2].as_num(0.0)]);
                    }
                }
                let n = a.get("stars");
                if !n.is_null() {
                    let n = n.as_num(0.0).max(0.0) as usize;
                    let mut seed: u32 = 7;
                    let mut rnd = || {
                        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                        (seed >> 8) as f64 / 16777216.0
                    };
                    self.stars = (0..n).map(|_| {
                        let z = rnd() * 2.0 - 1.0;
                        let t = rnd() * std::f64::consts::TAU;
                        let s = (1.0 - z * z).sqrt();
                        let b = rnd();
                        ([s * t.cos(), z, s * t.sin()], b * b)
                    }).collect();
                }
            }
            "globe" => {
                self.active = true;
                self.globe.get_or_insert_with(crate::globe::Globe::new).command(a);
            }
            _ => {}
        }
        if op == "scene" || op == "camera" || op == "light" {
            self.active = true;
        }
        if let (Some(w), Some((d, c))) = (self.water.as_mut(), self.sun_of_light) {
            w.sun = d;
            w.sun_color = c;
        }
    }

    fn shade(&self, n: V3, centre: V3, base: V3) -> V3 {
        self.shade_shiny(n, centre, base, 0.0, centre, 0.0)
    }

    /// What a mirror with the normal n shows towards the eye (unit, to the
    /// camera) of the "env" lights: the ground below their horizon, the sky
    /// above it, with a soft edge
    fn env_light(&self, n: V3, eye: V3) -> V3 {
        let mut c = [0.0, 0.0, 0.0];
        for l in self.lights.iter().filter(|l| l.kind == "env") {
            let r = sub(mul(n, 2.0 * dot(n, eye)), eye);
            let t = dot(r, norm(l.pos));
            let x = ((0.08 - t) / 0.2).clamp(0.0, 1.0);
            let g = x * x * (3.0 - 2.0 * x);
            c = add(c, mul(add(mul(l.sky, 1.0 - g), mul(l.color, g)), l.intensity));
        }
        c
    }

    /// `shade` with a glint: each directional or point light adds white of
    /// its colour where the face's normal is near the half-way direction
    /// between the light and the camera (Blinn-Phong, one value per face)
    fn shade_shiny(&self, n: V3, centre: V3, base: V3, shiny: f64, cam: V3, env: f64) -> V3 {
        self.shade_sunlit(n, centre, base, shiny, cam, env, 1.0)
    }

    /// `shade_shiny` with `lit` (0..1) of the directional lights reaching the
    /// point (a mesh's own shadow, `horizon_light`)
    fn shade_sunlit(&self, n: V3, centre: V3, base: V3, shiny: f64, cam: V3, env: f64, lit: f64) -> V3 {
        let (rest, sun, glint) = self.light_parts(n, centre, shiny, cam, env);
        let net = match &self.water {
            Some(w) => w.caustic(centre[0], centre[1], centre[2]),
            None => 1.0,
        };
        let light = add(rest, mul(sun, net * lit));
        [base[0] * light[0] + glint[0] * lit, base[1] * light[1] + glint[1] * lit, base[2] * light[2] + glint[2] * lit]
    }

    /// The light on a point split for `shade_shiny` and the mesh() hooks:
    /// what is not the sun (ambient, lamps, env), the directional lights'
    /// (n . l, without the caustics), and the glints; under water each has
    /// lost colour on its way
    fn light_parts(&self, n: V3, centre: V3, shiny: f64, cam: V3, env: f64) -> (V3, V3, V3) {
        let mut light = [0.0, 0.0, 0.0];
        let mut sunl = [0.0, 0.0, 0.0];
        let mut glint = [0.0, 0.0, 0.0];
        let eye = norm(sub(cam, centre));
        // under water the light from above has lost colour on its way down
        let down = match &self.water {
            Some(w) => w.down(centre[1]),
            None => [1.0; 3],
        };
        for l in self.lights.iter() {
            let k = match l.kind.as_str() {
                "ambient" => l.intensity,
                "env" => 0.0,
                "directional" => dot(n, norm(l.pos)).max(0.0) * l.intensity,
                _ => {
                    let d = sub(l.pos, centre);
                    let dist = dot(d, d).sqrt();
                    let fall = (1.0 - dist / l.range.max(0.01)).max(0.0);
                    // a spot (cone: `x, y, z` the place, `dir` and `cone` set) lights only ahead
                    let spot = match l.cone {
                        Some((dir, cos_out)) => {
                            let c = dot(mul(norm(d), -1.0), dir);
                            ((c - cos_out) / (1.0 - cos_out).max(1e-3) * 2.5).clamp(0.0, 1.0)
                        }
                        None => 1.0,
                    };
                    dot(n, norm(d)).max(0.0) * l.intensity * fall * fall * spot
                }
            };
            let lc = if l.kind != "ambient" && l.kind != "directional" && l.kind != "env" && self.water.is_some() {
                // under water a lamp's light loses colour on its way (red first)
                let w = self.water.as_ref().unwrap();
                let d = sub(l.pos, centre);
                let dist = dot(d, d).sqrt();
                [l.color[0] * (-w.absorb[0] * dist).exp(), l.color[1] * (-w.absorb[1] * dist).exp(), l.color[2] * (-w.absorb[2] * dist).exp()]
            } else if l.kind == "ambient" || l.kind == "directional" { [l.color[0] * down[0], l.color[1] * down[1], l.color[2] * down[2]] } else { l.color };
            if l.kind == "directional" {
                sunl = add(sunl, mul(lc, k));
            } else {
                light = add(light, mul(lc, k));
            }
            if shiny > 0.0 && l.kind != "ambient" && l.kind != "env" && k > 0.0 {
                let to = if l.kind == "directional" { norm(l.pos) } else { norm(sub(l.pos, centre)) };
                let h = norm(add(to, eye));
                let s = dot(n, h).max(0.0).powi(24) * shiny * l.intensity.min(1.5);
                glint = add(glint, mul(l.color, s));
            }
        }
        if env > 0.0 {
            light = add(light, mul(self.env_light(n, eye), env));
        }
        (light, sunl, glint)
    }

    /// The part of `shade` that the host's per-pixel light leaves out: the
    /// ambient and the point lights (no glint), times nothing yet
    fn rest_light(&self, n: V3, at: V3) -> V3 {
        let mut light = [0.0, 0.0, 0.0];
        for l in self.lights.iter() {
            let k = match l.kind.as_str() {
                "ambient" => l.intensity,
                "directional" | "env" => 0.0,
                _ => {
                    let d = sub(l.pos, at);
                    let dist = dot(d, d).sqrt();
                    let fall = (1.0 - dist / l.range.max(0.01)).max(0.0);
                    dot(n, norm(d)).max(0.0) * l.intensity * fall * fall
                }
            };
            light = add(light, mul(l.color, k));
        }
        light
    }

    /// Only ambient light and up to four directional lights (the light mesh_gpu.vs knows).
    fn plain_light(&self) -> bool {
        self.lights.iter().all(|l| l.kind == "ambient" || l.kind == "directional")
            && self.lights.iter().filter(|l| l.kind == "directional").count() <= 4
    }

    /// How much of the fog's colour a point `dist` away takes (0…1).
    fn fog_k(&self, dist: f64) -> f64 {
        if let Some(w) = &self.water {
            return 1.0 - (-(w.absorb[1] + w.scatter) * dist.max(0.0)).exp();
        }
        match self.fog {
            Some(f) => { let e = self.fog_eye.get()[1]; f.amount(dist, e, e) }
            None => 0.0,
        }
    }

    /// `fogged` for a point p (under water the fog depends on the way).
    fn fogged_at(&self, c: V3, p: V3) -> V3 {
        let e = self.fog_eye.get();
        let d = sub(p, e);
        let dist = dot(d, d).sqrt();
        match &self.water {
            Some(w) => w.seen(c, dist, e[1], if dist > 1e-9 { mul(d, 1.0 / dist) } else { [0.0, 0.0, -1.0] }),
            None => match self.fog {
                Some(f) => {
                    let k = f.amount(dist, e[1], p[1]);
                    add(mul(c, 1.0 - k), mul(self.fog_color, k))
                }
                None => c,
            },
        }
    }

    fn fogged(&self, c: V3, dist: f64) -> V3 {
        if let Some(w) = &self.water {
            // no point given: as if level
            let e = self.fog_eye.get();
            return w.seen(c, dist, e[1], [0.0, 0.0, -1.0]);
        }
        match self.fog {
            Some(f) => {
                let e = self.fog_eye.get()[1];
                let k = f.amount(dist, e, e);
                add(mul(c, 1.0 - k), mul(self.fog_color, k))
            }
            None => c,
        }
    }

    /// Draws the scene into `out` for a view of `w` x `h`.
    pub fn render(&mut self, out: &mut DrawStream, w: f64, h: f64) {
        self.drawn = 0;
        self.tris.clear();
        self.btris.clear();
        self.blurs.clear();
        self.cloudv.clear();
        self.ptris.clear();
        self.plights.clear();
        self.mtris.clear();
        self.mgpu.clear();
        self.mbatches.clear();
        self.gdraws.clear();
        if !self.active {
            return;
        }
        for o in self.objs.iter_mut() {
            if let Some(b) = o.burst.as_mut() {
                b.advance();
            }
        }
        self.pick_lods(w, h);
        self.bake_pictures();
        if self.eyes_only {
            return;
        }
        self.draw_view(out, w, h);
    }

    /// Whether a VR eye needs its own draw stream (`render_eye_stream`):
    /// planets, stars or baked particle runs, which the host draws.
    pub fn needs_stream(&self) -> bool {
        self.active && (!self.planets.is_empty() || !self.stars.is_empty() || self.objs.iter().any(|o| (o.splats.is_some() || o.label.is_some()) && o.visible))
    }

    /// One VR eye as a whole draw stream into `out` (the sky, planets, stars,
    /// particle runs, and the shapes as triangles in `tris`), for an eye with
    /// a symmetric view (`Eye::symmetric`): its units are `eye.size()`.
    pub fn render_eye_stream(&mut self, eye: crate::xr::Eye, out: &mut DrawStream) {
        self.tris.clear();
        self.btris.clear();
        self.blurs.clear();
        self.cloudv.clear();
        self.mtris.clear();
        self.mgpu.clear();
        self.mbatches.clear();
        self.gdraws.clear();
        if !self.active {
            return;
        }
        let (w, h) = eye.size();
        self.bake_pictures();
        self.eye = Some(eye);
        self.draw_view(out, w, h);
        self.eye = None;
    }

    /// The scene into `out` from the camera (or `eye`), `w` x `h` units,
    /// the labels on top.
    fn draw_view(&mut self, out: &mut DrawStream, w: f64, h: f64) {
        self.draw_shapes(out, w, h);
        self.draw_labels(out, w, h);
    }

    /// The labels (shape "label") where their places fall in the view.
    fn draw_labels(&self, out: &mut DrawStream, w: f64, h: f64) {
        let (eye, r, u, f, focal, cx, cy) = self.view_basis(w, h);
        // an eye's units are finer than a phone's: the same angle on the screen
        let k = if self.eye.is_some() { 1.4 } else { 1.0 };
        for o in self.objs.iter() {
            let l = match o.label.as_ref() {
                Some(l) if o.visible && !l.text.is_empty() => l,
                _ => continue,
            };
            let d = sub(o.pos, eye);
            let z = dot(d, f);
            if z <= 0.0 {
                continue;
            }
            let x = cx + dot(d, r) / z * focal;
            let y = cy - dot(d, u) / z * focal;
            let size = l.size * k;
            let tw = size * 0.6 * l.text.chars().count() as f64;
            let (x, y) = (x + l.dx * k, y + l.dy * k);
            let left = match l.align { 0 => x - tw / 2.0, 1 => x, _ => x - tw };
            if left > w || left + tw < 0.0 || y - size > h || y + size < 0.0 {
                continue;
            }
            out.text(left, y - size * 0.6, tw, size * 1.2, l.color, l.opacity * o.opacity, size, &l.text, &l.weight);
        }
    }

    /// Where the see-through triangles (depth 2…3, the last ones) that go over a JSX
    /// world start in `tris` (after the solid ones and the backdrop's).
    pub fn through_from(&self) -> usize {
        (0..self.tris.len() / 18).find(|&c| (1.5..3.5).contains(&self.tris[c * 18 + 2])).map(|c| c * 18 + self.through_back).unwrap_or(self.tris.len())
    }

    /// With screen passes, the 3D layer command at `lay` (if one was written)
    /// tells a GL host which of the scene's commands go into the passes'
    /// picture: in its colour slots, how many numbers before it the scene
    /// starts (the sky, stars and globes drawn first) and how many after it it
    /// ends (the splats). A host that does not read them passes the layer alone.
    fn post_span(&self, out: &mut DrawStream, scene_at: usize, lay: usize) {
        if self.post.off() || out.nums.len() <= lay || out.nums[lay] != 9.0 {
            return;
        }
        out.nums[lay + 5] = (lay - scene_at) as f32;
        out.nums[lay + 6] = (out.nums.len() - lay) as f32;
    }

    /// The scene without the labels.
    fn draw_shapes(&mut self, out: &mut DrawStream, w: f64, h: f64) {
        // where the scene's commands start: with screen passes the sky, the
        // stars, the globes and the splats go through them too (post_span)
        let scene_at = out.nums.len();
        if self.gl && self.globe.is_none() && self.planets.is_empty() && self.stars.is_empty() {
            self.render_gl(w, h, true);
            let lay = out.nums.len();
            if self.unified {
                out.scene_layer3d(0, if self.split_through { self.through_from() } else { self.tris.len() }, !self.ptris.is_empty(), !self.btris.is_empty() || !self.mtris.is_empty() || !self.mgpu.is_empty() || !self.gdraws.is_empty() || !self.cloudv.is_empty(), &self.post.extras(self.depth_range, self.sun_screen(w, h)));
            }
            self.render_splats(out, w, h);
            self.post_span(out, scene_at, lay);
            return;
        }
        if let Some((top, bottom)) = self.sky {
            out.raw(0, 0.0, 0.0, w, h, top, Some(bottom), &[]);
        }
        // (the map globe is flat on the screen: not in VR)
        if let Some(g) = self.globe.as_mut().filter(|_| self.eye.is_none()) {
            g.render(out, w, h);
        }
        // the camera, or a VR eye (symmetric there: its middle is w/2, h/2)
        let (eye, r, u, f, focal, _, _) = self.view_basis(w, h);
        self.fog_eye.set(eye);
        let near = self.near;
        if !self.stars.is_empty() {
            // tiny squares, in three brightnesses, each as one path
            let mut groups: [(Vec<f32>, Vec<f32>); 3] = [(Vec::new(), Vec::new()), (Vec::new(), Vec::new()), (Vec::new(), Vec::new())];
            for (d, b) in self.stars.iter() {
                let z = dot(*d, f);
                if z < 0.05 {
                    continue;
                }
                let x = w / 2.0 + dot(*d, r) / z * focal;
                let y = h / 2.0 - dot(*d, u) / z * focal;
                if x < 0.0 || y < 0.0 || x > w || y > h {
                    continue;
                }
                let k = if *b > 0.6 { 2 } else if *b > 0.2 { 1 } else { 0 };
                let s = (0.6 + 0.5 * k as f64) as f32;
                let (x, y) = (x as f32, y as f32);
                let g = &mut groups[k];
                g.0.extend_from_slice(&[x - s, y - s, x + s, y - s, x + s, y + s, x - s, y + s]);
                g.1.push(g.0.len() as f32);
            }
            for (k, g) in groups.iter().enumerate() {
                if !g.1.is_empty() {
                    let c = [[0.55, 0.6, 0.75], [0.8, 0.82, 0.9], [1.0, 1.0, 1.0]][k];
                    out.rings(6, c, 1.0, 0.0, &g.0, &g.1);
                }
            }
        }
        if !self.planets.is_empty() {
            let cam3 = crate::globe::Cam3 { eye, right: r, up: u, fwd: f, focal, w, h, near: near * 0.2 };
            let mut order: Vec<(f64, usize)> = self.planets.iter().enumerate().map(|(i, p)| {
                let d = sub(p.pos, eye);
                (dot(d, d).sqrt() - p.r, i)
            }).collect();
            order.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
            let sun = self.sun;
            for (_, i) in order {
                let key = self.shader_key(&self.planets[i].shader).to_string();
                let p = &mut self.planets[i];
                let place = crate::globe::Place3 { centre: p.pos, radius: p.r, axes: p.axes() };
                p.globe.detail_ok = self.detail;
                p.globe.terrain_ok = self.terrain;
                let at = out.nums.len();
                p.globe.render_3d(out, &cam3, &place, sun, p.glowing, self.textures);
                if !key.is_empty() {
                    out.spheres_shader(at, &key, &p.uniforms, p.globe.flow_time());
                }
            }
        }
        if self.gl && self.unified {
            // the objects in front of the sky, the globes and the stars, depth-tested
            self.render_gl(w, h, false);
            let lay = out.nums.len();
            out.scene_layer3d(0, if self.split_through { self.through_from() } else { self.tris.len() }, !self.ptris.is_empty(), !self.btris.is_empty() || !self.mtris.is_empty() || !self.mgpu.is_empty() || !self.gdraws.is_empty() || !self.cloudv.is_empty(), &self.post.extras(self.depth_range, self.sun_screen(w, h)));
            self.render_splats(out, w, h);
            self.post_span(out, scene_at, lay);
            return;
        }
        let cam = eye;
        let to_view = |p: V3| -> V3 {
            let d = sub(p, cam);
            [dot(d, r), dot(d, u), dot(d, f)]
        };
        let project = |v: &[V3]| -> Vec<f32> {
            // clip against the near plane, then project
            let mut clipped: Vec<V3> = Vec::with_capacity(v.len() + 2);
            for i in 0..v.len() {
                let a = v[i];
                let b = v[(i + 1) % v.len()];
                if a[2] >= near {
                    clipped.push(a);
                }
                if (a[2] >= near) != (b[2] >= near) {
                    let t = (near - a[2]) / (b[2] - a[2]);
                    clipped.push(add(a, mul(sub(b, a), t)));
                }
            }
            let mut pts = Vec::with_capacity(clipped.len() * 2);
            for p in clipped.iter() {
                pts.push((w / 2.0 + p[0] / p[2] * focal) as f32);
                pts.push((h / 2.0 - p[1] / p[2] * focal) as f32);
            }
            pts
        };

        // the endless floor: a big square under the camera, fogged in bands
        if let Some((gy, gc)) = self.ground {
            let reach = self.fog.map(|f| f.reach()).unwrap_or(200.0).max(20.0);
            let bands = if self.fog.is_some() { 6 } else { 1 };
            let cx = cam[0];
            let cz = cam[2];
            for b in (0..bands).rev() {
                let r0 = reach * (b as f64) / bands as f64;
                let r1 = reach * (b + 1) as f64 / bands as f64 * if b + 1 == bands { 3.0 } else { 1.0 };
                let shade = self.shade([0.0, 1.0, 0.0], [cx, gy, cz], gc);
                let c = self.fogged(shade, (r0 + r1) / 2.0);
                let quad = [[cx - r1, gy, cz - r1], [cx + r1, gy, cz - r1], [cx + r1, gy, cz + r1], [cx - r1, gy, cz + r1]];
                let v: Vec<V3> = quad.iter().map(|p| to_view(*p)).collect();
                let pts = project(&v);
                if pts.len() >= 6 {
                    out.raw(6, 0.0, 0.0, 0.0, 0.0, c, None, &pts);
                }
            }
        }

        // the middle of each group, as the mean depth of its objects
        let mut groups: Vec<(i32, f64, f64)> = Vec::new();
        for o in self.objs.iter() {
            if o.group != 0 && o.visible {
                let z = to_view(o.pos)[2];
                match groups.iter_mut().find(|g| g.0 == o.group) {
                    Some(g) => { g.1 += z; g.2 += 1.0; }
                    None => groups.push((o.group, z, 1.0)),
                }
            }
        }
        let mut polys: Vec<Poly> = Vec::new();
        for o in self.objs.iter() {
            if !o.visible {
                continue;
            }
            let (sx, cx) = o.rot[0].sin_cos();
            let (sy, cy) = o.rot[1].sin_cos();
            let (sz, cz) = o.rot[2].sin_cos();
            let (sw, cw) = o.wy.sin_cos();
            let gdepth = groups.iter().find(|g| g.0 == o.group).map(|g| g.1 / g.2);
            // three.js's XYZ order: v' = Rx * Ry * Rz * (scale * v), then the world turn wy
            let world: Vec<V3> = o.mesh.verts.iter().map(|v| {
                let p = [v[0] * o.scale[0], v[1] * o.scale[1], v[2] * o.scale[2]];
                let p = [p[0] * cz - p[1] * sz, p[0] * sz + p[1] * cz, p[2]];
                let p = [p[0] * cy + p[2] * sy, p[1], -p[0] * sy + p[2] * cy];
                let p = [p[0], p[1] * cx - p[2] * sx, p[1] * sx + p[2] * cx];
                let p = if o.wy != 0.0 { [p[0] * cw + p[2] * sw, p[1], -p[0] * sw + p[2] * cw] } else { p };
                add(p, o.pos)
            }).collect();
            if o.opacity <= 0.0 {
                continue;
            }
            // (particles: as puffs here, `Particles::puffs`)
            let ppuffs = o.parts.as_ref().map(|p| p.puffs(o.pos));
            for pf in ppuffs.as_deref().unwrap_or(&o.puffs).chunks_exact(if o.dust { 8 } else { 6 }) {
                let c = add(o.pos, [pf[0], pf[1], pf[2]]);
                let v = to_view(c);
                let rgb = self.fogged_at(mul(o.color, pf[5]), c);
                let rings = if o.dust { dust_rings(v, pf, focal, w, h, near) } else { puff_rings(v, pf[3], focal, w, h, near) };
                for (pts, k) in rings {
                    let alpha = (pf[4] * k * o.opacity).clamp(0.0, 0.999);
                    if alpha < 0.004 {
                        continue;
                    }
                    let pts: Vec<f32> = pts.iter().map(|x| *x as f32).collect();
                    let (olayer, odepth, group) = match gdepth { Some(g) => (0, g, o.group), None => (o.layer, v[2], 0) };
                    polys.push(Poly { olayer, odepth, group, layer: o.layer, depth: v[2], pts, rgb, alpha, ends: Vec::new(), added: false });
                }
            }
            // burst particles: tiny squares, one path a colour (hidden behind the planets)
            // (look "glow" on a host with GPU splats: soft sprites, render_splats)
            if let Some(b) = o.burst.as_ref().filter(|b| !(b.glow && self.splats_ok)) {
                let discs: Vec<(V3, f64)> = self.planets.iter().map(|p| (to_view(p.pos), p.r)).collect();
                let mut buckets: Vec<(u32, V3, Vec<f32>, Vec<f32>)> = Vec::new();
                let streak = b.streak;
                let max_px = b.max_px;
                b.each(|lp, lv, size, c| {
                    let wp = add(o.pos, lp);
                    let v = to_view(wp);
                    if v[2] < near || hidden(v, &discs) {
                        return;
                    }
                    let vt = if streak > 0.0 { Some(to_view(sub(wp, mul(lv, streak)))) } else { None };
                    let near_k = streak_near(v, lv, streak);
                    if near_k <= 0.0 {
                        return;
                    }
                    let (pts, wts, k) = match spark_shape(v, vt, size, focal, w, h, near, max_px) {
                        Some(s) => s,
                        None => return,
                    };
                    // one colour a path: a streak's fading tail as half its light
                    let k = if wts[2] < 0.5 { k * 0.6 } else { k } * near_k;
                    let rgb = mul(self.fogged_at(c, wp), k);
                    let key = burst_key(rgb);
                    let k = match buckets.iter().position(|e| e.0 == key) {
                        Some(k) => k,
                        None => {
                            buckets.push((key, rgb, Vec::new(), Vec::new()));
                            buckets.len() - 1
                        }
                    };
                    let e = &mut buckets[k];
                    for p in pts.iter() {
                        e.2.extend_from_slice(&[p[0] as f32, p[1] as f32]);
                    }
                    e.3.push(e.2.len() as f32);
                });
                let z = to_view(o.pos)[2];
                let alpha = (o.opacity * 0.999).clamp(0.0, 0.999);
                for (_, rgb, pts, ends) in buckets {
                    let (olayer, odepth, group) = match gdepth { Some(g) => (0, g, o.group), None => (o.layer, z, 0) };
                    polys.push(Poly { olayer, odepth, group, layer: o.layer, depth: z, pts, rgb, alpha, ends, added: true });
                }
            }
            for (fi, face) in o.mesh.faces.iter().enumerate() {
                let a = world[face[0]];
                let b = world[face[1]];
                let c = world[face[face.len() - 1]];
                let mut n = norm(cross(sub(b, a), sub(c, a)));
                let mut centre = [0.0, 0.0, 0.0];
                for &i in face.iter() {
                    centre = add(centre, world[i]);
                }
                centre = mul(centre, 1.0 / face.len() as f64);
                let towards = sub(centre, cam);
                if dot(n, towards) > 0.0 {
                    if !o.double {
                        continue;
                    }
                    n = mul(n, -1.0);
                }
                let view: Vec<V3> = face.iter().map(|&i| to_view(world[i])).collect();
                if view.iter().all(|p| p[2] < near) {
                    continue;
                }
                let pts = project(&view);
                if pts.len() < 6 {
                    continue;
                }
                // off screen
                let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                for k in (0..pts.len()).step_by(2) {
                    x0 = x0.min(pts[k]); x1 = x1.max(pts[k]);
                    y0 = y0.min(pts[k + 1]); y1 = y1.max(pts[k + 1]);
                }
                if x1 < 0.0 || y1 < 0.0 || x0 > w as f32 || y0 > h as f32 {
                    continue;
                }
                let (fc, unlit) = o.paint(fi);
                let lit = if unlit { fc } else { self.shade_shiny(n, centre, fc, o.shiny, cam, o.env) };
                let dist = dot(towards, towards).sqrt();
                let depth = view.iter().map(|p| p[2]).sum::<f64>() / view.len() as f64;
                let (olayer, odepth, group) = match gdepth { Some(g) => (0, g, o.group), None => (o.layer, depth, 0) };
                polys.push(Poly { olayer, odepth, group, layer: o.layer, depth, pts: grow(pts), rgb: self.fogged_at(lit, centre), alpha: o.opacity, ends: Vec::new(), added: false });
            }
        }
        let far = |a: f64, b: f64| b.partial_cmp(&a).unwrap_or(std::cmp::Ordering::Equal);
        polys.sort_by(|a, b| a.olayer.cmp(&b.olayer).then(far(a.odepth, b.odepth)).then(a.group.cmp(&b.group))
            .then(a.layer.cmp(&b.layer)).then(far(a.depth, b.depth)));
        // neighbouring faces of one colour go out as one path of several rings
        let mut i = 0;
        while i < polys.len() {
            let rgb = q(polys[i].rgb);
            let alpha = polys[i].alpha;
            if polys[i].added {
                out.rings_added(rgb_f(rgb), alpha, &polys[i].pts, &polys[i].ends);
                self.drawn += 1;
                i += 1;
                continue;
            }
            let mut j = i;
            let mut pts: Vec<f32> = Vec::new();
            let mut ends: Vec<f32> = Vec::new();
            while j < polys.len() && q(polys[j].rgb) == rgb && polys[j].alpha == alpha && !polys[j].added && (j - i < 24 || !polys[j].ends.is_empty()) {
                let base = pts.len() as f32;
                pts.extend_from_slice(&polys[j].pts);
                if polys[j].ends.is_empty() {
                    ends.push(pts.len() as f32);
                } else {
                    ends.extend(polys[j].ends.iter().map(|e| base + e));
                }
                j += 1;
            }
            if alpha < 1.0 {
                out.rings(6, rgb_f(rgb), alpha, 0.0, &pts, &ends);
            } else {
                out.raw_rings(rgb_f(rgb), &pts, &ends);
            }
            self.drawn += j - i;
            i = j;
        }
        self.render_splats(out, w, h);
    }

    /// A game shader's key (rg.shader), or "" (lib.rs).
    pub fn set_shader(&mut self, name: &str, key: &str) {
        self.shaders.retain(|s| s.0 != name);
        self.shaders.push((name.to_string(), key.to_string()));
    }

    /// A glTF model (`rg.three("add", { shape: "mesh", src: "x.glb" })`, lib.rs
    /// reads it) for the next add: its parts are its primitives as they stand
    /// at rest, those with one picture together, in the file's order;
    /// `pics[i]` is image i's path in the files.
    pub fn set_gltf(&mut self, asset: &crate::gltf::Asset, pics: &[String]) {
        self.mesh_gltf = Some(gltf_parts(asset, pics));
    }

    /// Whether an object's picture is drawn on it (it has one and its corners'
    /// places on it).
    /// The picture bound for a hooked object ("" none): one drawn by its corners'
    /// places, and any `texture` of an object with a game's hook (the hook
    /// samples `rg_tex` by places of its own, as a rock does from three sides).
    fn hook_picture<'a>(&self, o: &'a Obj) -> &'a str {
        if Self::textured(o) || (!o.texture.is_empty() && (o.uv_world || !self.shader_key(&o.shader).is_empty())) { o.texture.as_str() } else { "" }
    }

    fn textured(o: &Obj) -> bool {
        !o.texture.is_empty() && !o.mesh.uvs.is_empty() && o.mesh.uvs.len() == o.mesh.verts.len()
    }

    /// Whether an object's normal map tilts its normals (it has one, its
    /// corners' places on it, and a scale above 0).
    fn bumped(o: &Obj) -> bool {
        !o.normal_map.is_empty() && o.normal_k > 0.0 && !o.mesh.uvs.is_empty() && o.mesh.uvs.len() == o.mesh.verts.len()
    }

    /// Whether the host draws an object per pixel through a mesh() hook (the
    /// game's, or the engine's own for a picture): see `mtris`.
    fn hooked(&self, o: &Obj) -> bool {
        // (an object out of focus is drawn apart, without hooks: `btris`)
        self.mesh_ok && o.opacity >= 1.0 && !(self.blur_ok && o.blur > 0.0) && (!self.shader_key(&o.shader).is_empty() || Self::textured(o) || Self::bumped(o)
            // (by the world's places: on the GPU meshes only)
            || (o.uv_world && self.gpu_ok && (!o.texture.is_empty() || (!o.normal_map.is_empty() && o.normal_k > 0.0))))
    }

    /// The pictures to read on the CPU (lib.rs, before `render`): those of
    /// textured objects the host does not draw per pixel, not read yet.
    pub fn pictures_wanted(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for o in self.objs.iter() {
            if Self::textured(o) && !self.hooked(o) && !self.pics.contains_key(&o.texture) && !out.contains(&o.texture) {
                out.push(o.texture.clone());
            }
        }
        out
    }

    /// A picture read on the CPU (None: it could not be).
    pub fn add_picture(&mut self, path: &str, pic: Option<crate::picture::Pic>) {
        self.pics.insert(path.to_string(), pic.map(std::rc::Rc::new));
    }

    /// A picture changed in the files (dev reload): read again when needed.
    pub fn forget_picture(&mut self, path: &str) {
        if self.pics.remove(path).is_some() {
            for o in self.objs.iter_mut().filter(|o| o.baked == path) {
                o.baked.clear();
            }
        }
    }

    /// Textured objects the host does not draw per pixel get their picture's
    /// colour on each face (`Mesh::tint`); those it does, none.
    fn bake_pictures(&mut self) {
        let want: Vec<bool> = self.objs.iter().map(|o| Self::textured(o) && !self.hooked(o)).collect();
        for (o, want) in self.objs.iter_mut().zip(want) {
            if want {
                if o.baked != o.texture || o.mesh.tint.len() != o.mesh.faces.len() {
                    if let Some(Some(pic)) = self.pics.get(&o.texture) {
                        o.mesh.bake(pic, o.uv_scale);
                        o.baked = o.texture.clone();
                    }
                }
            } else if !o.mesh.tint.is_empty() {
                o.mesh.tint.clear();
                o.baked.clear();
            }
        }
    }

    fn shader_key(&self, name: &str) -> &str {
        if name.is_empty() {
            return "";
        }
        self.shaders.iter().find(|s| s.0 == name).map(|s| s.1.as_str()).unwrap_or("")
    }

    /// Baked particle runs, over the shapes: liquid splats (kind 10), or
    /// added squares where the host cannot draw them.
    fn render_splats(&self, out: &mut DrawStream, w: f64, h: f64) {
        let glow = |o: &Obj| o.burst.as_ref().is_some_and(|b| b.glow) && self.splats_ok;
        if !self.objs.iter().any(|o| (o.splats.is_some() || glow(o)) && o.visible) {
            return;
        }
        // the camera, or a VR eye (symmetric: its middle is w/2, h/2)
        let (cam, r, u, f, focal, _, _) = self.view_basis(w, h);
        let near = self.near;
        let to_view = |p: V3| -> V3 {
            let d = sub(p, cam);
            [dot(d, r), dot(d, u), dot(d, f)]
        };
        for o in self.objs.iter() {
            // a burst's sparks as glowing sprites (look "glow")
            if let (Some(b), true) = (o.burst.as_ref(), glow(o) && o.visible && o.opacity > 0.0) {
                let discs: Vec<(V3, f64)> = self.planets.iter().map(|p| (to_view(p.pos), p.r)).collect();
                let mut pts: Vec<f32> = Vec::new();
                b.each_u(|lp, _, size, _, u| {
                    let v = to_view(add(o.pos, lp));
                    if v[2] < near || hidden(v, &discs) {
                        return;
                    }
                    let px = (size * 1.6 * focal / v[2]).clamp(0.5, 200.0);
                    let x = w / 2.0 + v[0] / v[2] * focal;
                    let y = h / 2.0 - v[1] / v[2] * focal;
                    if x < -px || y < -px || x > w + px || y > h + px {
                        return;
                    }
                    pts.extend_from_slice(&[x as f32, y as f32, px as f32, u as f32]);
                });
                let pal = b.life_palette(32);
                let key = self.shader_key(&b.shader);
                if let Some(at) = out.splats(w, h, o.opacity * b.bright, 0.5, 0.0, &pal, [0.0, 0.0, 1.0], &pts) {
                    out.splats_glow(at);
                    if !key.is_empty() {
                        out.splats_shader(at, key, &b.uniforms, b.sim_time());
                    }
                }
                continue;
            }
            let sp = match (&o.splats, o.visible) {
                (Some(sp), true) => sp,
                _ => continue,
            };
            let discs: Vec<(V3, f64)> = self.planets.iter().map(|p| (to_view(p.pos), p.r)).collect();
            let mut pts: Vec<f32> = Vec::new();
            let pal = &sp.palette;
            let mut squares: Vec<(u32, V3, Vec<f32>, Vec<f32>)> = Vec::new();
            sp.run.each(|p, r, t, _| {
                let v = to_view(sp.world(o.pos, p));
                if v[2] < near || hidden(v, &discs) {
                    return;
                }
                let px = (r * sp.scale * focal / v[2]).clamp(0.4, sp.max);
                let x = w / 2.0 + v[0] / v[2] * focal;
                let y = h / 2.0 - v[1] / v[2] * focal;
                if x < -px || y < -px || x > w + px || y > h + px {
                    return;
                }
                if self.splats_ok {
                    pts.extend_from_slice(&[x as f32, y as f32, px as f32, t as f32]);
                    return;
                }
                let xq = t * (pal.len() - 1) as f64;
                let k = (xq.floor() as usize).min(pal.len().saturating_sub(2));
                let fr = xq - k as f64;
                let a = pal[k];
                let b = pal[(k + 1).min(pal.len() - 1)];
                let c = [a[0] + (b[0] - a[0]) * fr, a[1] + (b[1] - a[1]) * fr, a[2] + (b[2] - a[2]) * fr];
                let key = burst_key(c);
                let i = match squares.iter().position(|e| e.0 == key) {
                    Some(i) => i,
                    None => {
                        squares.push((key, c, Vec::new(), Vec::new()));
                        squares.len() - 1
                    }
                };
                let e = &mut squares[i];
                let q = (px * 0.7) as f32;
                let (x, y) = (x as f32, y as f32);
                e.2.extend_from_slice(&[x - q, y - q, x + q, y - q, x + q, y + q, x - q, y + q]);
                e.3.push(e.2.len() as f32);
            });
            if self.splats_ok {
                let c = sp.world(o.pos, [0.0; 3]);
                let l = match self.sun {
                    Some(s) => norm(sub(s, c)),
                    None => norm(sub(cam, c)),
                };
                let key = if sp.gas { "" } else { self.shader_key(&sp.shader) };
                let at = out.splats(w, h, o.opacity, sp.res, if sp.gas { sp.density } else { 0.0 }, pal, [dot(l, r), -dot(l, u), -dot(l, f)], &pts);
                if let (Some(at), false) = (at, key.is_empty()) {
                    out.splats_shader(at, key, &sp.uniforms, sp.run.time);
                }
            } else {
                for (_, c, p, e) in squares {
                    out.rings_added(c, (o.opacity * 0.6).min(0.999), &p, &e);
                }
            }
        }
    }

    /// The camera: position, right, up, forward, focal length and the point
    /// straight ahead on the screen. In VR (`eye` set) the eye's.
    /// Each object with forms of detail (lod.rs) in the form its size on the
    /// screen calls for, seen from the game camera (a headset's two eyes see
    /// the same form). Drawn live every frame in that form.
    fn pick_lods(&mut self, w: f64, h: f64) {
        if !self.objs.iter().any(|o| !o.lod_px.is_empty() || o.trees.is_some()) {
            return;
        }
        let (cam, _, _, _) = self.rig();
        let focal = if self.eye.is_some() { crate::xr::K } else { (h.max(1.0) / 2.0) / (self.fov.to_radians() / 2.0).tan() };
        let _ = w;
        for o in self.objs.iter_mut() {
            if o.trees.is_some() {
                let (lin, _) = obj_matrix(o);
                let (pos, k, margin) = (o.pos, o.scale[0].abs().max(o.scale[1].abs()).max(o.scale[2].abs()), o.lod_margin);
                let px = |c: V3, r: f64| {
                    let d = sub(add(mat_apply(&lin, c), pos), cam);
                    crate::lod::screen_size(r * k, dot(d, d).sqrt(), focal)
                };
                o.trees.as_mut().unwrap().pick_levels(&px, margin);
                continue;
            }
            if o.lod_px.is_empty() {
                continue;
            }
            let d = sub(o.pos, cam);
            let k = o.scale[0].abs().max(o.scale[1].abs()).max(o.scale[2].abs());
            let size = crate::lod::screen_size(o.lod_r * k, dot(d, d).sqrt(), focal);
            let step = crate::lod::pick(size, &o.lod_px, o.lod_at, o.lod_margin);
            if step != o.lod_at {
                // the form in use back to its slot, the new one out of its slot
                std::mem::swap(&mut o.mesh, &mut o.forms[o.lod_at]);
                std::mem::swap(&mut o.mesh, &mut o.forms[step]);
                o.lod_at = step;
                o.gen = next_gen();
            }
        }
    }

    /// The step of detail object `id` is drawn in (0: its finest form), if it has forms.
    pub fn lod_step(&self, id: &str) -> Option<usize> {
        self.objs.iter().find(|o| o.id == id && !o.lod_px.is_empty()).map(|o| o.lod_at)
    }

    fn view_basis(&self, w: f64, h: f64) -> (V3, V3, V3, V3, f64, f64, f64) {
        if let Some(e) = self.eye {
            let (cx, cy) = e.centre();
            return (e.pos, e.r, e.u, e.f, crate::xr::K, cx, cy);
        }
        let (cam, r, u, f) = self.rig();
        let focal = (h / 2.0) / (self.fov.to_radians() / 2.0).tan();
        (cam, r, u, f, focal, w / 2.0, h / 2.0)
    }

    /// The first directional light (the sun) on the screen for light shafts:
    /// its place (uv, 0..1 from the bottom left), how much it is in front
    /// (0 at the side, 1 ahead) and its colour; None behind the eye.
    fn sun_screen(&self, w: f64, h: f64) -> Option<([f64; 2], f64, V3)> {
        if self.post.shafts <= 0.0 || w <= 0.0 || h <= 0.0 {
            return None;
        }
        let (way, col) = self.sun_of_light?;
        let (_, r, u, f, focal, cx, cy) = self.view_basis(w, h);
        let z = dot(way, f);
        if z <= 0.02 {
            return None;
        }
        let x = cx + dot(way, r) / z * focal;
        let y = cy - dot(way, u) / z * focal;
        Some(([x / w, 1.0 - y / h], ((z - 0.02) / 0.3).clamp(0.0, 1.0), col))
    }

    /// The game camera (the VR rig): position, right, up, forward.
    pub fn rig(&self) -> (V3, V3, V3, V3) {
        let f = norm(sub(self.look, self.cam));
        let mut r = norm(cross(f, self.up));
        if dot(r, r) < 0.5 {
            r = norm(cross(f, [1.0, 0.0, 0.0]));
            if dot(r, r) < 0.5 {
                r = [1.0, 0.0, 0.0];
            }
        }
        let u = cross(r, f);
        (self.cam, r, u, f)
    }

    /// The scene's triangles for one VR eye (into `tris`, in the eye's units,
    /// `Eye::size`). A scene with planets or stars needs a whole stream
    /// instead (`needs_stream`, `render_eye_stream`).
    pub fn render_eye(&mut self, eye: crate::xr::Eye) {
        self.tris.clear();
        self.btris.clear();
        self.blurs.clear();
        self.cloudv.clear();
        self.mtris.clear();
        self.mgpu.clear();
        self.mbatches.clear();
        self.gdraws.clear();
        if !self.active || self.globe.is_some() || !self.planets.is_empty() || !self.stars.is_empty() {
            return;
        }
        let (w, h) = eye.size();
        self.bake_pictures();
        self.eye = Some(eye);
        self.render_gl(w, h, true);
        self.eye = None;
    }

    /// The light that casts shadows: the strongest directional one among the
    /// GPU's (its index, the way to it).
    fn shadow_light(&self) -> Option<(usize, V3)> {
        self.lights.iter().take(GLIGHTS).enumerate().filter(|(_, l)| l.kind == "directional" && l.intensity > 0.0).max_by(|a, b| a.1.intensity.partial_cmp(&b.1.intensity).unwrap_or(std::cmp::Ordering::Equal)).map(|(i, l)| (i, norm(l.pos)))
    }

    /// The frames' time (seconds): GPU particles whose time the game does not set.
    pub fn advance(&mut self, dt: f64) {
        self.time += dt;
        for o in self.objs.iter_mut() {
            if let Some(p) = o.parts.as_mut() {
                p.advance(dt);
            }
        }
    }

    /// Whether the object is drawn on the GPU (`gdraws`) rather than face by face.
    fn on_gpu(&self, o: &Obj, phong: bool) -> bool {
        self.gpu_ok && o.visible && o.opacity >= 1.0 && o.label.is_none() && o.puffs.is_empty() && o.burst.is_none() && o.splats.is_none()
            && !o.mesh.faces.is_empty() && !(self.blur_ok && o.blur > 0.0)
            // (a flat screen's smooth meshes are lit per pixel: `ptris`; one with a
            // game's hook is lit by it per pixel here too, with the smooth normal)
            && !(phong && o.smooth && self.shader_key(&o.shader).is_empty() && o.mesh.horizon.len() != o.mesh.verts.len())
    }

    /// A "tree" object's trees in view, one draw each (rg_gl draws those alike as one).
    #[allow(clippy::too_many_arguments)]
    fn tree_draws(&self, o: &Obj, t: &crate::tree::Trees, lin: &[V3; 3], nrm: &[V3; 3], cam: V3, unseen: &dyn Fn(V3, f64, bool) -> bool, out: &mut Vec<GDraw>) {
        let k = o.scale[0].abs().max(o.scale[1].abs()).max(o.scale[2].abs());
        let mut uniforms = format!("wind={:.4},{:.4},{:.4},{:.4}", self.wind[0], self.wind[1], self.wind[2] * t.wind, self.time % 7200.0);
        if !o.uniforms.is_empty() {
            uniforms = format!("{};{}", uniforms, o.uniforms);
        }
        for (i, p) in t.places.iter().enumerate() {
            let (c, r) = t.place_ball(p);
            if unseen(add(mat_apply(lin, c), o.pos), r * k, false) {
                continue;
            }
            // the object's matrix times the place's turn and scale
            let (s, cs) = p.turn.sin_cos();
            let turned = |m: &[V3; 3], k: f64| [mul(sub(mul(m[0], cs), mul(m[2], s)), k), mul(m[1], k), mul(add(mul(m[0], s), mul(m[2], cs)), k)];
            let (a, b) = (turned(lin, p.scale), turned(nrm, 1.0));
            let at = sub(add(mat_apply(lin, p.pos), o.pos), cam);
            let mut m = [0f32; 12];
            let mut n = [0f32; 9];
            for q in 0..3 {
                for j in 0..3 {
                    m[q * 3 + j] = a[q][j] as f32;
                    n[q * 3 + j] = b[q][j] as f32;
                }
                m[9 + q] = at[q] as f32;
            }
            out.push(GDraw {
                obj: p.uid,
                mesh: t.grown.levels[p.level].clone(),
                m,
                n,
                mat: [0.0, 0.0, 0.0, 0.0],
                hook: true,
                key: self.shader_key(&o.shader).to_string(),
                uniforms: uniforms.clone(),
                texture: t.leaf.clone(),
                uv: [1.0, 1.0],
                normal_map: t.bark.clone(),
                normal_k: if t.own_bark { 1.0 } else { 0.0 },
                tint: [0, 1, 2].map(|q| (o.tint[q] * p.tint[q]) as f32),
                // (each in its own time, moved by its height)
                uvo: [((o.pos[0] + p.pos[0]) * 0.37 + (o.pos[2] + p.pos[2]) * 0.23 + i as f64 * 0.7).rem_euclid(6.2831853) as f32, (t.grown.height * p.scale * k) as f32, 0.0],
                parts: None,
                tree: true,
            });
        }
    }

    /// Why `on_gpu` is false (the first rule broken), for `paths`.
    fn why_not_gpu(&self, o: &Obj, phong: bool, gpu_lights: bool) -> &'static str {
        if !self.gpu_ok {
            "the host draws no GPU meshes"
        } else if self.lights.len() > GLIGHTS {
            "more lights than the GPU path takes"
        } else if o.opacity < 1.0 {
            "see-through (opacity below 1)"
        } else if o.label.is_some() {
            "a label"
        } else if !o.puffs.is_empty() || o.burst.is_some() || o.splats.is_some() {
            "puffs, a burst or splats"
        } else if self.blur_ok && o.blur > 0.0 {
            "out of focus (blur)"
        } else if phong && o.smooth && self.shader_key(&o.shader).is_empty() && o.mesh.horizon.len() != o.mesh.verts.len() {
            "smooth, lit per pixel on a flat screen"
        } else if !gpu_lights {
            "lights"
        } else {
            "?"
        }
    }

    /// What of the object's look is not drawn ("" all of it), for `paths`.
    fn lost_look(o: &Obj, blurred: bool) -> &'static str {
        if o.trees.is_some() {
            "a tree's leaves, bark, wind and places (the coarsest level is drawn plain, once)"
        } else if !o.texture.is_empty() && !o.uv_world && o.mesh.uvs.len() != o.mesh.verts.len() {
            "its picture: the mesh has no uvs (give uvs, or uvWorld)"
        } else if blurred && (Self::textured(o) || Self::bumped(o) || !o.shader.is_empty()) {
            "its picture, normal map and hook (drawn plain)"
        } else if o.opacity < 1.0 && (Self::textured(o) || Self::bumped(o) || !o.shader.is_empty()) {
            "its picture, normal map and hook (see-through faces are drawn plain)"
        } else {
            ""
        }
    }

    /// Why a hooked mesh is not kept on the GPU (`mgpu`; the rules of `render_gl`).
    fn why_not_mesh_gpu(&self, o: &Obj, blurred: bool) -> &'static str {
        if !self.mesh_gpu {
            "the host keeps no hooked meshes on the GPU"
        } else if !o.smooth {
            "not smooth"
        } else if o.double {
            "double-sided"
        } else if o.opacity < 1.0 || o.wsurf {
            "see-through or the water's surface"
        } else if !o.mesh.glow.is_empty() {
            "glowing faces"
        } else if o.shiny > 0.0 || o.env > 0.0 {
            "shiny or env"
        } else if self.fog.is_some() || self.water.is_some() {
            "fog or water in the scene"
        } else if blurred {
            "out of focus (blur)"
        } else if o.uv_world {
            "pictures by the world's places (uvWorld)"
        } else if !self.plain_light() {
            "lights other than ambient + up to 4 directional"
        } else {
            "?"
        }
    }

    /// The ball round the object's mesh in its own units (kept while the mesh is).
    fn obj_ball(o: &Obj) -> (V3, f64) {
        let b = o.gball.get();
        if b.0 == o.gen {
            return (b.1, b.2);
        }
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for p in o.mesh.verts.iter() {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        let c = if o.mesh.verts.is_empty() { [0.0; 3] } else { mul(add(lo, hi), 0.5) };
        let r = o.mesh.verts.iter().map(|p| { let d = sub(*p, c); dot(d, d) }).fold(0.0, f64::max).sqrt();
        o.gball.set((o.gen, c, r));
        (c, r)
    }

    /// The object's corners as the GPU takes them (gpu.rs `GSTRIDE`), three a
    /// triangle, the back faces of a double mesh as triangles of their own;
    /// kept while what they come from stays.
    fn gpu_mesh(&self, o: &Obj, hook: bool, lin: &[V3; 3]) -> Rc<GMesh> {
        let smooth = o.smooth;
        let sunl = self.lights.iter().filter(|l| l.kind == "directional").max_by(|a, b| a.intensity.partial_cmp(&b.intensity).unwrap_or(std::cmp::Ordering::Equal)).map(|l| norm(l.pos));
        // a smooth baked mesh's own shadow depends on its turn and the sun's way
        let shadow = smooth && sunl.is_some() && o.mesh.horizon.len() == o.mesh.verts.len();
        let mut key = vec![o.gen as f64, o.color[0], o.color[1], o.color[2], o.emissive as u8 as f64, smooth as u8 as f64, o.double as u8 as f64, hook as u8 as f64,
            o.mesh.tint.iter().fold(o.mesh.tint.len() as f64, |a, t| a + t[0] + 2.0 * t[1] + 3.0 * t[2]), o.mesh.cols.len() as f64, o.mesh.glow.len() as f64, o.mesh.uvs.len() as f64];
        if shadow {
            let l = sunl.unwrap();
            key.extend_from_slice(&[o.rot[0], o.rot[1], o.rot[2], o.wy, o.scale[0], o.scale[1], o.scale[2], l[0], l[1], l[2]]);
        }
        let mut kept = o.gmeshes.borrow_mut();
        if let Some(i) = kept.iter().position(|k| k.0 == key) {
            let m = kept.remove(i);
            let r = m.1.clone();
            kept.insert(0, m);
            return r;
        }
        let v = &o.mesh.verts;
        let nv = v.len();
        // smooth: a normal (area-weighted, in the object's units: the cofactors
        // turn it as the world's would be) and a colour a corner
        let (mut vn, mut vc) = (Vec::new(), Vec::new());
        if smooth {
            vn = vec![[0.0; 3]; nv];
            vc = vec![[0.0; 3]; nv];
            let mut cnt = vec![0.0f64; nv];
            for (fi, face) in o.mesh.faces.iter().enumerate() {
                let a = v[face[0]];
                let n = cross(sub(v[face[1]], a), sub(v[face[face.len() - 1]], a));
                let (fc, _) = o.mesh.face_paint(fi, o.color, o.emissive);
                for &i in face.iter() {
                    vn[i] = add(vn[i], n);
                    vc[i] = add(vc[i], fc);
                    cnt[i] += 1.0;
                }
            }
            for i in 0..nv {
                if cnt[i] > 0.0 {
                    vc[i] = mul(vc[i], 1.0 / cnt[i]);
                }
            }
        }
        let vsun: Vec<f64> = if shadow {
            let l = sunl.unwrap();
            let (yv, xv) = (norm(lin[1]), norm(lin[0]));
            v.iter().zip(o.mesh.horizon.iter()).map(|(p, h)| horizon_light(h, norm(mat_apply(lin, *p)), yv, xv, l)).collect()
        } else {
            Vec::new()
        };
        let mut data: Vec<f32> = Vec::with_capacity(o.mesh.faces.len() * 3 * GSTRIDE * if o.double { 2 } else { 1 });
        for back in [false, true] {
            if back && !o.double {
                break;
            }
            let flip = if back { -1.0 } else { 1.0 };
            for (fi, face) in o.mesh.faces.iter().enumerate() {
                if face.len() < 3 {
                    continue;
                }
                let a = v[face[0]];
                let fnrm = cross(sub(v[face[1]], a), sub(v[face[face.len() - 1]], a));
                let centre = mul(face.iter().fold([0.0; 3], |c, &i| add(c, v[i])), 1.0 / face.len() as f64);
                let (fc, unlit) = o.mesh.face_paint(fi, o.color, o.emissive);
                let corner = |i: usize| -> [f32; GSTRIDE] {
                    // (as render_gl: a smooth corner lit where it is; a flat face lit
                    // at its middle, one colour, unless a hook lights it per pixel)
                    let (n, lp, col) = if smooth && (!unlit || hook) {
                        (vn[i], v[i], vc[i])
                    } else if hook {
                        (fnrm, v[i], fc)
                    } else {
                        (fnrm, centre, fc)
                    };
                    let n = mul(n, flip);
                    let uv = o.mesh.uvs.get(i).copied().unwrap_or([0.0, 0.0]);
                    let sun = if smooth { vsun.get(i).copied().unwrap_or(1.0) } else { 1.0 };
                    let p = v[i];
                    [p[0] as f32, p[1] as f32, p[2] as f32, n[0] as f32, n[1] as f32, n[2] as f32, lp[0] as f32, lp[1] as f32, lp[2] as f32,
                     col[0] as f32, col[1] as f32, col[2] as f32, uv[0], uv[1], sun as f32, if unlit { 1.0 } else { 0.0 }]
                };
                for k in 1..face.len() - 1 {
                    let tri = if back { [face[0], face[k + 1], face[k]] } else { [face[0], face[k], face[k + 1]] };
                    for i in tri {
                        data.extend_from_slice(&corner(i));
                    }
                }
            }
        }
        let m = self.shared_gmesh(data);
        kept.insert(0, (key, m.clone()));
        // (the levels of detail it swaps between, and a little more)
        kept.truncate(o.forms.len().max(1) + 1);
        m
    }

    /// A GPU mesh of these corners: the one another object already has, else new.
    fn shared_gmesh(&self, data: Vec<f32>) -> Rc<GMesh> {
        use std::hash::{Hash, Hasher};
        if data.len() > SHARE_MAX {
            return Rc::new(GMesh { id: next_gen(), data });
        }
        let mut h = std::collections::hash_map::DefaultHasher::new();
        data.len().hash(&mut h);
        for x in data.iter() {
            x.to_bits().hash(&mut h);
        }
        let h = h.finish();
        let mut share = self.gshare.borrow_mut();
        if let Some(m) = share.get(&h).and_then(|w| w.upgrade()) {
            if m.data == data {
                return m;
            }
        }
        let m = Rc::new(GMesh { id: next_gen(), data });
        share.insert(h, Rc::downgrade(&m));
        if share.len() > 4096 {
            share.retain(|_, w| w.strong_count() > 0);
        }
        m
    }

    /// What the frame's GPU draws share (`genv`).
    fn gpu_env(&self, cam: V3, r: V3, u: V3, f: V3, focal: f64, cx: f64, cy: f64, dn: f64, df: f64) -> Vec<f32> {
        let mut v: Vec<f64> = Vec::with_capacity(GENV);
        v.extend_from_slice(&r);
        v.extend_from_slice(&u);
        v.extend_from_slice(&f);
        v.extend_from_slice(&[focal, cx, cy, dn, df]);
        let fog = self.fog.map(|f| f.uniform()).unwrap_or([0.0; 4]);
        v.extend_from_slice(&fog[..3]);
        v.extend_from_slice(&self.fog_color);
        let nl = self.lights.len().min(GLIGHTS);
        v.push(nl as f64);
        // [21] particles (set later), [22] the fog's thinning upwards (rg_fog.w)
        v.push(0.0);
        v.push(fog[3]);
        // [21] where particles go (set later); [24..36] the shadow map: res, half
        // size, half depth, middle (from the eye), the way to the sun, its number,
        // bias, the light's index
        v.resize(24, 0.0);
        if let (Some(sh), Some((i, l))) = (self.shadow, self.shadow_light()) {
            let c = sub(self.shadow_at.1, cam);
            v.extend_from_slice(&[sh[1], sh[0] * 0.5, sh[2] * 0.5, c[0], c[1], c[2], l[0], l[1], l[2], (self.shadow_at.0 % (1 << 24)) as f64, sh[3], i as f64]);
        }
        v.resize(GHEAD, 0.0);
        for l in self.lights.iter().take(nl) {
            let (kind, pos) = match l.kind.as_str() {
                "ambient" => (0.0, [0.0; 3]),
                "directional" => (1.0, norm(l.pos)),
                "env" => (3.0, norm(l.pos)),
                // a lamp: its place from the eye (exact far from the origin too)
                _ => (2.0, sub(l.pos, cam)),
            };
            let (cone, dir, cos) = match l.cone {
                Some((d, c)) => (1.0, d, c),
                None => (0.0, [0.0; 3], 0.0),
            };
            v.extend_from_slice(&pos);
            v.push(kind);
            v.extend_from_slice(&l.color);
            v.push(l.intensity);
            v.extend_from_slice(&[l.range, cos, cone, 0.0]);
            v.extend_from_slice(&dir);
            v.push(0.0);
            v.extend_from_slice(&l.sky);
            v.push(0.0);
        }
        v.resize(GENV, 0.0);
        v.iter().map(|x| *x as f32).collect()
    }

    /// The scene as depth-tested triangles into `self.tris` (see `tris`).
    /// The sky and the floor are the background (depth 1, drawn in order); the
    /// shapes get their real depth, as 1/z so that it is right everywhere on a
    /// face. A higher `layer` is pulled a hair nearer, so that a thing lying on a
    /// face (a window on a wall) wins over the face rather than flickering.
    fn render_gl(&mut self, w: f64, h: f64, with_sky: bool) {
        let mut tris: Vec<f32> = Vec::new();
        let mut ptris: Vec<f32> = Vec::new();
        let mut mtris: Vec<f32> = Vec::new();
        let mut mbatches: Vec<(String, String, usize, usize, String)> = Vec::new();
        // (a VR eye takes only triangles: its smooth meshes are lit at the corners)
        let phong = self.unified && self.eye.is_none() && self.water.is_none();
        let mut plights: Vec<f32> = Vec::new();
        if phong {
            for l in self.lights.iter().filter(|l| l.kind == "directional").take(4) {
                let d = norm(l.pos);
                let c = l.color;
                plights.extend_from_slice(&[d[0] as f32, d[1] as f32, d[2] as f32, l.intensity as f32, c[0] as f32, c[1] as f32, c[2] as f32, l.intensity.min(1.5) as f32]);
            }
            let f = self.fog_color;
            plights.extend_from_slice(&[f[0] as f32, f[1] as f32, f[2] as f32, 0.0]);
        }
        let push = |tris: &mut Vec<f32>, x: f64, y: f64, d: f64, c: V3| {
            tris.extend_from_slice(&[x as f32, y as f32, d as f32, c[0] as f32, c[1] as f32, c[2] as f32]);
        };
        let (cam, r, u, f, focal, cx, cy) = self.view_basis(w, h);
        // the shadow map's middle: a little ahead of the camera, on the map's
        // pixels (no shimmer as the camera moves); the same for the second eye
        if let (Some(sh), true) = (self.shadow, self.eye.is_none() || self.eye_no == 0) {
            let c = add(self.cam, mul(f, sh[0] * 0.3));
            let c = match self.shadow_light() {
                Some((_, l)) => {
                    let (x, y) = shadow_basis(l);
                    let px = sh[0] / sh[1];
                    let (a, b, z) = (dot(c, x), dot(c, y), dot(c, l));
                    let (a, b) = ((a / px).round() * px, (b / px).round() * px);
                    add(add(mul(x, a), mul(y, b)), mul(l, z))
                }
                None => c,
            };
            self.shadow_at = (self.shadow_at.0 + 1, c);
        }
        self.fog_eye.set(cam);
        if let (Some(wt), true) = (self.water, with_sky) {
            // under water the background is the water itself, by the way each
            // point of the screen looks (up bright, down dark): a grid of cells
            let (nx, ny) = (12usize, 12usize);
            let dir = |x: f64, y: f64| norm(add(add(f, mul(r, (x - cx) / focal)), mul(u, (cy - y) / focal)));
            let mut grid: Vec<V3> = Vec::with_capacity((nx + 1) * (ny + 1));
            for j in 0..=ny {
                for i in 0..=nx {
                    grid.push(wt.backdrop(cam[1], dir(w * i as f64 / nx as f64, h * j as f64 / ny as f64)));
                }
            }
            for j in 0..ny {
                for i in 0..nx {
                    let k = |ii: usize, jj: usize| (w * ii as f64 / nx as f64, h * jj as f64 / ny as f64, grid[jj * (nx + 1) + ii]);
                    for &(ii, jj) in [(i, j), (i + 1, j), (i + 1, j + 1), (i, j), (i + 1, j + 1), (i, j + 1)].iter() {
                        let (x, y, c) = k(ii, jj);
                        push(&mut tris, x, y, 1.0, c);
                    }
                }
            }
        } else if let Some((top, bottom)) = self.sky.filter(|_| with_sky) {
            // in VR the gradient goes by how high each corner looks, not by the screen
            let sky_at = |x: f64, y: f64, c: V3| -> V3 {
                match self.eye {
                    Some(e) => {
                        let (ex, ey) = e.centre();
                        let d = norm(add(add(e.f, mul(e.r, (x - ex) / crate::xr::K)), mul(e.u, (ey - y) / crate::xr::K)));
                        let k = (d[1] * 0.5 + 0.5).clamp(0.0, 1.0);
                        add(mul(bottom, 1.0 - k), mul(top, k))
                    }
                    None => c,
                }
            };
            for &(x, y, c) in [(0.0, 0.0, top), (w, 0.0, top), (w, h, bottom), (0.0, 0.0, top), (w, h, bottom), (0.0, h, bottom)].iter() {
                push(&mut tris, x, y, 1.0, sky_at(x, y, c));
            }
        }
        let near = self.near;
        let to_view = |p: V3| -> V3 {
            let d = sub(p, cam);
            [dot(d, r), dot(d, u), dot(d, f)]
        };
        // the objects drawn on the GPU (`gdraws`): their matrices and balls in the world
        let gpu_lights = self.gpu_ok && self.lights.len() <= GLIGHTS;
        let gobj: Vec<Option<([V3; 3], [V3; 3], V3, f64)>> = self.objs.iter().map(|o| {
            if !(gpu_lights && self.on_gpu(o, phong)) {
                return None;
            }
            let (lin, nrm) = obj_matrix(o);
            let (c, rad) = o.trees.as_ref().map_or_else(|| Self::obj_ball(o), |t| t.ball());
            let k = o.scale[0].abs().max(o.scale[1].abs()).max(o.scale[2].abs());
            Some((lin, nrm, add(mat_apply(&lin, c), o.pos), rad * k))
        }).collect();
        // the other objects' corners in the world: kept from the last time unless the object moved or changed
        for (o, g) in self.objs.iter_mut().zip(gobj.iter()) {
            if g.is_none() {
                o.refresh_cache();
            }
        }
        let empty: Vec<V3> = Vec::new();
        // how fast the clearest colour fades in the water (1/m), for leaving out what is too far to see
        let water_k = self.water.as_ref().map(|w| (0..3).map(|i| w.absorb[i] + w.scatter).fold(f64::MAX, f64::min)).filter(|k| *k > 1e-3);
        let worlds: Vec<&Vec<V3>> = self.objs.iter().zip(gobj.iter()).map(|(o, g)| {
            if !o.visible || o.opacity <= 0.0 || g.is_some() {
                return &empty;
            }
            o.cache.as_ref().map_or(&empty, |c| &c.world)
        }).collect();
        // depth: 1/z between DN and DF, fitted to the shapes in view so that
        // the whole depth buffer goes to them: a small ship close to the eye
        // (Solar Pilot: 0.04 units at 0.1-0.3) was all closer than a fixed
        // 0.2 = all depth 0, and its parts drew in painter order
        let (mut zmin, mut zmax) = (f64::MAX, 0.0f64);
        for wv in worlds.iter() {
            for p in wv.iter() {
                let z = to_view(*p)[2];
                if z >= near {
                    zmin = zmin.min(z);
                    zmax = zmax.max(z);
                }
            }
        }
        for (o, g) in self.objs.iter().zip(gobj.iter()) {
            let Some((lin, _, c, rad)) = g else { continue };
            let cz = to_view(*c)[2];
            if cz - rad >= near {
                zmin = zmin.min(cz - rad);
                zmax = zmax.max(cz + rad);
            } else if cz + rad >= near {
                // round the eye or the near plane (a wall, the sea floor): its corners' own depths
                let a = [dot(lin[0], f), dot(lin[1], f), dot(lin[2], f)];
                let b = dot(sub(o.pos, cam), f);
                if let Some(t) = o.trees.as_ref() {
                    let k = o.scale[0].abs().max(o.scale[1].abs()).max(o.scale[2].abs());
                    for p in t.places.iter() {
                        let (c, r) = t.place_ball(p);
                        let z = c[0] * a[0] + c[1] * a[1] + c[2] * a[2] + b;
                        if z + r * k >= near {
                            // (among a tree's branches: from a hundredth of its size on)
                            zmin = zmin.min((z - r * k).max(near).max(r * k * 0.01));
                            zmax = zmax.max(z + r * k);
                        }
                    }
                    continue;
                }
                for v in o.mesh.verts.iter() {
                    let z = v[0] * a[0] + v[1] * a[1] + v[2] * a[2] + b;
                    if z >= near {
                        zmin = zmin.min(z);
                        zmax = zmax.max(z);
                    }
                }
            }
        }
        let (dn, df) = if zmin <= zmax { let dn = (zmin * 0.9).max(near); (dn, (zmax * 1.1).max(dn * 1.01)) } else { (0.2, 2000.0) };
        // kept steady from frame to frame and between the eyes, so that the
        // depth of a surface does not round differently each frame
        let (dn, df) = steady_range(self.depth_range, dn, df);
        self.depth_range = (dn, df);
        let depth = |z: f64| ((1.0 / dn - 1.0 / z.max(dn)) / (1.0 / dn - 1.0 / df)).clamp(0.0, 1.0);
        // clip against the near plane, project; corners as (x, y, view z)
        let project = |v: &[V3]| -> Vec<V3> {
            let mut clipped: Vec<V3> = Vec::with_capacity(v.len() + 2);
            for i in 0..v.len() {
                let a = v[i];
                let b = v[(i + 1) % v.len()];
                if a[2] >= near {
                    clipped.push(a);
                }
                if (a[2] >= near) != (b[2] >= near) {
                    let t = (near - a[2]) / (b[2] - a[2]);
                    clipped.push(add(a, mul(sub(b, a), t)));
                }
            }
            clipped.iter().map(|p| [cx + p[0] / p[2] * focal, cy - p[1] / p[2] * focal, p[2]]).collect()
        };
        let fan = |tris: &mut Vec<f32>, pts: &[V3], d: &dyn Fn(f64) -> f64, c: V3| {
            for k in 1..pts.len().saturating_sub(1) {
                for p in [pts[0], pts[k], pts[k + 1]].iter() {
                    tris.extend_from_slice(&[p[0] as f32, p[1] as f32, d(p[2]) as f32, c[0] as f32, c[1] as f32, c[2] as f32]);
                }
            }
        };
        if let Some((gy, gc)) = self.ground {
            let reach = self.fog.map(|f| f.reach()).unwrap_or(200.0).max(20.0);
            let bands = if self.fog.is_some() { 6 } else { 1 };
            let (cx, cz) = (cam[0], cam[2]);
            for b in (0..bands).rev() {
                let r0 = reach * (b as f64) / bands as f64;
                let r1 = reach * (b + 1) as f64 / bands as f64 * if b + 1 == bands { 3.0 } else { 1.0 };
                let shade = self.shade([0.0, 1.0, 0.0], [cx, gy, cz], gc);
                let c = self.fogged_at(shade, [cx + (r0 + r1) / 2.0, gy, cz]);
                let quad = [[cx - r1, gy, cz - r1], [cx + r1, gy, cz - r1], [cx + r1, gy, cz + r1], [cx - r1, gy, cz + r1]];
                let v: Vec<V3> = quad.iter().map(|p| to_view(*p)).collect();
                fan(&mut tris, &project(&v), &|_| 1.0, c);
            }
        }
        // the planets are drawn before the shapes (by the stream, without
        // depth): their balls' fronts go into the depth buffer here as
        // invisible faces (depth + 4: they write only their depth, rg_gl
        // TRIS_VS; the GL host draws them before its GPU meshes too), so that a
        // shape behind a planet is hidden and one in front is not
        {
            for p in self.planets.iter() {
                let c = to_view(p.pos);
                let l = dot(c, c).sqrt();
                if l <= p.r * 1.02 || c[2] + p.r < near {
                    continue;
                }
                // the cap of the ball seen from the eye: rings round the point
                // nearest it, out to the silhouette
                let w = mul(c, -1.0 / l);
                let a = norm(cross(w, if w[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] }));
                let b = cross(w, a);
                let edge = (p.r / l).clamp(-1.0, 1.0).acos();
                let (nr, ns) = (5usize, 28usize);
                let at = |i: usize, j: usize| -> V3 {
                    let th = edge * i as f64 / nr as f64;
                    let ph = std::f64::consts::TAU * j as f64 / ns as f64;
                    let s = add(mul(a, ph.cos()), mul(b, ph.sin()));
                    add(c, mul(add(mul(w, th.cos()), mul(s, th.sin())), p.r))
                };
                if (0..ns).any(|j| at(nr, j)[2] < near) {
                    continue;
                }
                let put = |tris: &mut Vec<f32>, v: V3| {
                    let x = cx + v[0] / v[2] * focal;
                    let y = cy - v[1] / v[2] * focal;
                    tris.extend_from_slice(&[x as f32, y as f32, (depth(v[2]) + 4.0) as f32, 0.0, 0.0, 0.0]);
                };
                for i in 0..nr {
                    for j in 0..ns {
                        let (p00, p01, p10, p11) = (at(i, j), at(i, j + 1), at(i + 1, j), at(i + 1, j + 1));
                        for v in [p00, p10, p11, p00, p11, p01] {
                            put(&mut tris, v);
                        }
                    }
                }
            }
        }
        let mut drawn = 0;
        // the out-of-focus objects' triangles, each with its blur (sigma in units)
        let mut soft: Vec<(f64, Vec<f32>)> = Vec::new();
        let scene_phong = phong;
        // (far ones first; `true`: a soft puff, its corners the rim round its middle, see `soft_disc`)
        let mut glow: Vec<(f64, Vec<V3>, V3, bool)> = Vec::new();
        // burst sparks: added triangles, a colour a corner (no order needed)
        let mut sparks: Vec<f32> = Vec::new();
        let mut gdraws: Vec<GDraw> = Vec::new();
        let mut notes: Vec<PathNote> = Vec::new();
        // a ball wholly outside the view (behind the eye or past an edge of the
        // picture), or under water so far off that the water has taken all of its
        // light (under a thousandth left in every colour, the water's own glow in its place)
        let unseen = |centre: V3, radius: f64, wsurf: bool| -> bool {
            let c = to_view(centre);
            let rad = radius * 1.01 + 1e-6;
            let out = |a: f64, b: f64| a / (1.0 + b * b).sqrt() > rad;
            let (l, rr, t, bt) = (cx / focal, (w - cx) / focal, cy / focal, (h - cy) / focal);
            if c[2] + rad < near || out(c[0] - rr * c[2], rr) || out(-c[0] - l * c[2], l) || out(c[1] - t * c[2], t) || out(-c[1] - bt * c[2], bt) {
                return true;
            }
            if let (Some(k), false) = (water_k, wsurf) {
                if (dot(c, c).sqrt() - rad) * k > 7.0 {
                    return true;
                }
            }
            false
        };
        for ((o, world), g) in self.objs.iter().zip(worlds.iter()).zip(gobj.iter()) {
            if !o.visible {
                continue;
            }
            // GPU particles: one instanced draw, their places worked out there
            if let (Some(p), true) = (o.parts.as_ref(), self.gpu_ok) {
                if p.count() > 0 && o.opacity > 0.0 {
                    let t = sub(o.pos, cam);
                    let mut u = p.uniforms(o.pos);
                    u[32] *= o.opacity as f32;
                    let mut m = [0f32; 12];
                    m[9..12].copy_from_slice(&[t[0] as f32, t[1] as f32, t[2] as f32]);
                    gdraws.push(GDraw {
                        obj: o.uid,
                        mesh: p.randoms(),
                        m,
                        n: [0.0; 9],
                        mat: [0.0; 4],
                        hook: false,
                        key: String::new(),
                        uniforms: String::new(),
                        texture: String::new(),
                        uv: [1.0, 1.0],
                        normal_map: String::new(),
                        normal_k: 1.0,
                        tint: [1.0; 3],
                        uvo: [0.0; 3],
                        parts: Some(Rc::new(u)),
                        tree: false,
                    });
                }
                continue;
            }
            if let Some((lin, nrm, c, rad)) = g {
                if *rad > 0.0 && unseen(*c, *rad, o.wsurf) {
                    continue;
                }
                if let Some(t) = o.trees.as_ref() {
                    self.tree_draws(o, t, lin, nrm, cam, &unseen, &mut gdraws);
                    continue;
                }
                let hook = self.hooked(o);
                let key = if self.mesh_ok && !o.shader.is_empty() { self.shader_key(&o.shader) } else { "" };
                let t = sub(o.pos, cam);
                let mut m = [0f32; 12];
                let mut n = [0f32; 9];
                for k in 0..3 {
                    for j in 0..3 {
                        m[k * 3 + j] = lin[k][j] as f32;
                        n[k * 3 + j] = nrm[k][j] as f32;
                    }
                    m[9 + k] = t[k] as f32;
                }
                if self.diag {
                    let lost = Self::lost_look(o, false);
                    if !lost.is_empty() {
                        notes.push(PathNote { id: o.id.clone(), path: "gpu", why: "", why_hook: "", lost });
                    }
                }
                gdraws.push(GDraw {
                    obj: o.uid,
                    mesh: self.gpu_mesh(o, hook, lin),
                    m,
                    n,
                    // (the water's surface seen from below: `Water::surface_color` at its corners)
                    mat: [o.shiny as f32, o.env as f32, (o.layer.max(0) as f64 * 1.2e-5) as f32, if o.wsurf && o.smooth && self.water.is_some() { 1.0 } else { 0.0 }],
                    hook,
                    key: key.to_string(),
                    uniforms: if hook { o.uniforms.clone() } else { String::new() },
                    // (a game's hook has its picture without places too: it samples it by its own)
                    texture: if hook { self.hook_picture(o).to_string() } else { String::new() },
                    uv: [o.uv_scale[0] as f32, o.uv_scale[1] as f32],
                    normal_map: if hook && (Self::bumped(o) || (o.uv_world && o.normal_k > 0.0)) { o.normal_map.clone() } else { String::new() },
                    normal_k: o.normal_k as f32,
                    tint: [o.tint[0] as f32, o.tint[1] as f32, o.tint[2] as f32],
                    uvo: [o.uv_off[0] as f32, o.uv_off[1] as f32, if o.uv_world { 1.0 } else { 0.0 }],
                    parts: None,
                    tree: false,
                });
                drawn += o.mesh.faces.len();
                continue;
            }
            // (about one step of a 16-bit depth buffer a layer, so that a
            // decoration stays in front of its wall there too)
            let bias = o.layer.max(0) as f64 * 1.2e-5;
            let d = |z: f64| (depth(z) - bias).max(0.0);
            if o.opacity <= 0.0 {
                continue;
            }
            // out of focus (a blur under a third of a unit would not show): its solid
            // faces are lit at the corners and kept apart (`btris`)
            let sigma = o.blur * 0.001 * focal;
            let blurred = self.blur_ok && sigma >= 0.3 && o.opacity >= 1.0;
            let phong = scene_phong && !blurred;
            let soft_from = tris.len();
            // puffs: see-through rings, added like the other see-through faces
            // (particles where meshes are not drawn on the GPU: as puffs)
            let ppuffs = o.parts.as_ref().map(|p| p.puffs(o.pos));
            for pf in ppuffs.as_deref().unwrap_or(&o.puffs).chunks_exact(if o.dust { 8 } else { 6 }) {
                let c = add(o.pos, [pf[0], pf[1], pf[2]]);
                let v = to_view(c);
                let rgb = self.fogged_at(mul(o.color, pf[5]), c);
                let dz = d(v[2]) + 2.0;
                if !o.dust {
                    // one disc whose light fades from the middle to the rim: each pixel
                    // painted once where the painter's four rings paint it two times
                    // over on the average (smoke filling a VR eye at lift-off)
                    if let Some(pts) = puff_disc(v, pf[3], focal, cx * 2.0, cy * 2.0, near) {
                        let a = (pf[4] * o.opacity).clamp(0.0, 1.0);
                        let corners: Vec<V3> = pts.chunks_exact(2).map(|p| [p[0], p[1], dz]).collect();
                        glow.push((v[2], corners, mul(rgb, a), true));
                        continue;
                    }
                }
                if o.dust {
                    // each lump a soft disc: the rings' steps and corners showed on a
                    // veil thousands of km wide (Tero, Chicxulub from far in VR)
                    for (c, lr, fade) in dust_lumps(v, pf) {
                        // laid at its near side: a flat disc at its middle's depth, half
                        // of it under the ground, was cut by the globe along the facets
                        // of its depth, in steps that turned with the head (Quest v101)
                        let dz = d((c[2] - lr).max(near)) + 2.0;
                        if let Some(pts) = puff_disc(c, lr, focal, cx * 2.0, cy * 2.0, near) {
                            let a = (pf[4] * fade * DUST_SOFT * o.opacity).clamp(0.0, 1.0);
                            let corners: Vec<V3> = pts.chunks_exact(2).map(|p| [p[0], p[1], dz]).collect();
                            glow.push((v[2], corners, mul(rgb, a), true));
                        } else {
                            for (pts, k) in puff_rings_of(c, lr, focal, cx * 2.0, cy * 2.0, near, &DUST_RINGS) {
                                let a = (pf[4] * k * fade * o.opacity).clamp(0.0, 1.0);
                                let corners: Vec<V3> = pts.chunks_exact(2).map(|p| [p[0], p[1], dz]).collect();
                                glow.push((v[2], corners, mul(rgb, a), false));
                            }
                        }
                    }
                    continue;
                }
                for (pts, k) in puff_rings(v, pf[3], focal, cx * 2.0, cy * 2.0, near) {
                    let a = (pf[4] * k * o.opacity).clamp(0.0, 1.0);
                    let corners: Vec<V3> = pts.chunks_exact(2).map(|p| [p[0], p[1], dz]).collect();
                    glow.push((v[2], corners, mul(rgb, a), false));
                }
            }
            // burst particles: see-through quads, added like the puffs (glow: render_splats)
            if let Some(b) = o.burst.as_ref().filter(|b| !(b.glow && self.splats_ok)) {
                let discs: Vec<(V3, f64)> = self.planets.iter().map(|p| (to_view(p.pos), p.r)).collect();
                let streak = b.streak;
                let max_px = b.max_px;
                b.each(|lp, lv, size, c| {
                    let wp = add(o.pos, lp);
                    let v = to_view(wp);
                    if v[2] < near || hidden(v, &discs) {
                        return;
                    }
                    let vt = if streak > 0.0 { Some(to_view(sub(wp, mul(lv, streak)))) } else { None };
                    let near_k = streak_near(v, lv, streak);
                    if near_k <= 0.0 {
                        return;
                    }
                    let (pts, wts, k) = match spark_shape(v, vt, size, focal, cx * 2.0, cy * 2.0, near, max_px) {
                        Some(s) => s,
                        None => return,
                    };
                    let dz = (d(v[2]) + 2.0) as f32;
                    let rgb = mul(self.fogged_at(c, wp), o.opacity * k * near_k);
                    for &i in [0usize, 1, 2, 0, 2, 3].iter() {
                        let (p, m) = (pts[i], wts[i]);
                        sparks.extend_from_slice(&[p[0] as f32, p[1] as f32, dz, (rgb[0] * m) as f32, (rgb[1] * m) as f32, (rgb[2] * m) as f32]);
                    }
                });
            }
            // a mesh wholly outside the view (behind the eye or past an edge of
            // the picture): none of its faces would be drawn
            let cache = match o.cache.as_ref() {
                Some(c) => c,
                None => continue,
            };
            if !o.mesh.faces.is_empty() && cache.radius > 0.0 && unseen(cache.centre, cache.radius, o.wsurf) {
                continue;
            }
            // A hooked smooth mesh under plain light (ambient and directional only, or unlit; no
            // glint, mirror, fog or water): its corners are kept on the GPU in the
            // mesh's own frame and the GPU turns, lights and projects them (rg_gl,
            // mesh/mesh_gpu.vs), so a turning rock costs the CPU nothing a frame.
            let on_mgpu = self.mesh_gpu && o.smooth && !o.mesh.faces.is_empty() && !o.double && o.opacity >= 1.0 && !o.wsurf
                && o.mesh.glow.is_empty() && o.shiny <= 0.0 && o.env <= 0.0 && self.fog.is_none() && self.water.is_none()
                && !blurred && !o.uv_world && self.hooked(o) && self.plain_light();
            if self.diag && !o.mesh.faces.is_empty() {
                let hook = self.hooked(o);
                let path = if on_mgpu { "gpu-hook" } else if blurred { "blur" } else if hook { "cpu-hook" } else if o.opacity < 1.0 { "see-through" } else { "cpu" };
                notes.push(PathNote {
                    id: o.id.clone(),
                    path,
                    why: self.why_not_gpu(o, scene_phong, gpu_lights),
                    why_hook: if hook && !on_mgpu && !blurred { self.why_not_mesh_gpu(o, blurred) } else { "" },
                    lost: Self::lost_look(o, blurred),
                });
            }
            if on_mgpu {
                let mkey = self.shader_key(&o.shader);
                let pic = self.hook_picture(o);
                let mut g = o.gpu.borrow_mut();
                if g.id == 0 {
                    g.id = gpu_serial();
                }
                // (what the kept corners come from: size, colour, the mesh)
                let sum = o.mesh.verts.iter().fold(0.0, |a, v| a + v[0] + 2.0 * v[1] + 3.0 * v[2]);
                let key = vec![o.scale[0], o.scale[1], o.scale[2], o.color[0], o.color[1], o.color[2], o.mesh.verts.len() as f64,
                    o.mesh.faces.len() as f64, o.mesh.cols.len() as f64, o.mesh.horizon.len() as f64, sum, o.mesh.uvs.len() as f64, o.uv_scale[0], o.uv_scale[1], o.uv_off[0], o.uv_off[1], o.tint[0], o.tint[1], o.tint[2]];
                if g.key != key {
                    let (verts, idx) = gpu_corners(o);
                    g.verts = std::rc::Rc::new(verts);
                    g.idx = std::rc::Rc::new(idx);
                    g.key = key;
                    g.version = gpu_serial();
                }
                let mut view = [0f32; GPU_VIEW];
                let rot = [sub(turned(o, [1.0, 0.0, 0.0]), turned(o, [0.0; 3])), sub(turned(o, [0.0, 1.0, 0.0]), turned(o, [0.0; 3])), sub(turned(o, [0.0, 0.0, 1.0]), turned(o, [0.0; 3]))];
                // the turn alone (columns: the mesh's own axes in the world, the size taken out)
                let col: [V3; 3] = [0, 1, 2].map(|k| mul(rot[k], 1.0 / o.scale[k].abs().max(1e-30) * o.scale[k].signum()));
                let (span, bias) = (1.0 / dn - 1.0 / df, o.layer.max(0) as f64 * 1.2e-5);
                let (a, b) = ((1.0 / dn) / span, 1.0 / span);
                let mut put = |at: usize, xs: &[f64]| for (k, x) in xs.iter().enumerate() { view[at + k] = *x as f32; };
                // the view's rows times the turn: the mesh's frame into view space
                for (k, w) in [r, u, f].iter().enumerate() {
                    put(k * 3, &[dot(*w, col[0]), dot(*w, col[1]), dot(*w, col[2])]);
                }
                put(9, &to_view(o.pos));
                put(12, &[cx, cy, focal, 2.0 * (a - bias) - 1.0, 2.0 * b]);
                // the turn's rows (the mesh's frame into the world) and the place
                for k in 0..3 {
                    put(17 + k * 3, &[col[0][k], col[1][k], col[2][k]]);
                }
                put(26, &o.pos);
                // the light: ambient, the strongest directional light's way in the mesh's
                // frame (its own shadow, `horizon_light`), whether it has horizons, then
                // up to four directional lights (way, colour times intensity)
                let mut amb = [0.0; 3];
                let mut strongest: Option<&Light> = None;
                let mut nl = 0;
                // (an unlit object: its own colour, as under an ambient light of 1 alone)
                if o.emissive {
                    amb = [1.0; 3];
                }
                for l in self.lights.iter().filter(|_| !o.emissive) {
                    if l.kind == "ambient" {
                        amb = add(amb, mul(l.color, l.intensity));
                    } else if l.kind == "directional" {
                        if strongest.map_or(true, |s| l.intensity > s.intensity) {
                            strongest = Some(l);
                        }
                        let d = norm(l.pos);
                        put(36 + nl * 6, &[d[0], d[1], d[2]]);
                        put(39 + nl * 6, &mul(l.color, l.intensity));
                        nl += 1;
                    }
                }
                put(29, &amb);
                if let Some(l) = strongest.filter(|_| o.mesh.horizon.len() == o.mesh.verts.len()) {
                    let d = norm(l.pos);
                    put(32, &[dot(d, col[0]), dot(d, col[1]), dot(d, col[2]), 1.0]);
                }
                if Self::textured(o) {
                    view[60] = 1.0;
                }
                self.mgpu.push((mkey.to_string(), o.uniforms.clone(), g.id, g.version, g.verts.clone(), g.idx.clone(), view, pic.to_string()));
                drawn += o.mesh.faces.len();
                continue;
            }
            // smooth meshes: a normal and a colour a corner, the area-weighted
            // mean of the faces round it (the colours: plain mean); and a baked
            // mesh's own shadow: how much of the strongest directional light reaches
            // each corner (`horizon_light`; 1 without horizons). None of it depends on
            // the eye or on the object's place, so it is kept while the object's turn,
            // size, colour and mesh and the light's way stay (a rock standing still)
            let smooth = o.smooth && !o.mesh.faces.is_empty();
            let sunl = self.lights.iter().filter(|l| l.kind == "directional").max_by(|a, b| a.intensity.partial_cmp(&b.intensity).unwrap_or(std::cmp::Ordering::Equal)).map(|l| norm(l.pos));
            let mut kept = o.corners.borrow_mut();
            if smooth {
                let sl = sunl.unwrap_or([0.0; 3]);
                let sum = o.mesh.verts.iter().fold(0.0, |a, v| a + v[0] + 2.0 * v[1] + 3.0 * v[2]);
                let key = vec![o.rot[0], o.rot[1], o.rot[2], o.wy, o.scale[0], o.scale[1], o.scale[2], o.color[0], o.color[1], o.color[2],
                    if o.emissive { 1.0 } else { 0.0 }, world.len() as f64, o.mesh.faces.len() as f64, o.mesh.cols.len() as f64, o.mesh.horizon.len() as f64, sum, sl[0], sl[1], sl[2], o.mesh.tint.iter().fold(o.mesh.tint.len() as f64, |a, t| a + t[0] + 2.0 * t[1] + 3.0 * t[2]), o.tint[0], o.tint[1], o.tint[2]];
                if kept.0 != key {
                    let mut vn = vec![[0.0; 3]; world.len()];
                    let mut vc = vec![[0.0; 3]; world.len()];
                    let mut cnt = vec![0.0f64; world.len()];
                    for (fi, face) in o.mesh.faces.iter().enumerate() {
                        let a = world[face[0]];
                        let n = cross(sub(world[face[1]], a), sub(world[face[face.len() - 1]], a));
                        let (fc, _) = o.paint(fi);
                        for &i in face.iter() {
                            vn[i] = add(vn[i], n);
                            vc[i] = add(vc[i], fc);
                            cnt[i] += 1.0;
                        }
                    }
                    for i in 0..world.len() {
                        vn[i] = norm(vn[i]);
                        if cnt[i] > 0.0 {
                            vc[i] = mul(vc[i], 1.0 / cnt[i]);
                        }
                    }
                    let vsun: Vec<f64> = match sunl {
                        Some(l) if o.mesh.horizon.len() == world.len() => {
                            let (yv, xv) = (norm(sub(turned(o, [0.0, 1.0, 0.0]), o.pos)), norm(sub(turned(o, [1.0, 0.0, 0.0]), o.pos)));
                            world.iter().zip(o.mesh.horizon.iter()).map(|(p, h)| horizon_light(h, norm(sub(*p, o.pos)), yv, xv, l)).collect()
                        }
                        _ => Vec::new(),
                    };
                    *kept = (key, vn, vc, vsun);
                }
            } else if !kept.0.is_empty() {
                *kept = Default::default();
            }
            let (vn, vc, vsun): (&Vec<V3>, &Vec<V3>, &Vec<f64>) = (&kept.1, &kept.2, &kept.3);
            let sun_at = |i: usize| vsun.get(i).copied().unwrap_or(1.0);
            // a smooth corner's light is the same for every face round it (shiny
            // glints aside, which use the corner too): worked out once
            let mut vlit: Vec<Option<V3>> = vec![None; vn.len()];
            let mut vhook: Vec<Option<[f32; 23]>> = vec![None; vn.len()];
            // a game's mesh() hook (rg.shader kind "mesh")
            let mkey = if self.mesh_ok && !o.shader.is_empty() && !blurred { self.shader_key(&o.shader) } else { "" };
            // (a picture: the engine's own hook draws it when the game has none)
            let hook = self.hooked(o);
            let tex = Self::textured(o) && hook;
            let mtex = if hook { self.hook_picture(o) } else { "" };
            // a corner's place on the picture and what a unit of the object's colour
            // becomes on the screen there (lit, through the fog): the hook's `dk`
            let extra = |i: usize, nn: V3, p: V3, unlit: bool, sun_k: f64| -> [f32; 5] {
                if !tex {
                    return [0.0; 5];
                }
                let uv = o.mesh.uvs[i];
                let dk = if unlit {
                    sub(self.fogged_at([1.0; 3], p), self.fogged_at([0.0; 3], p))
                } else {
                    sub(self.fogged_at(self.shade_sunlit(nn, p, [1.0; 3], 0.0, cam, o.env, sun_k), p), self.fogged_at(self.shade_sunlit(nn, p, [0.0; 3], 0.0, cam, o.env, sun_k), p))
                };
                [(uv[0] as f64 * o.uv_scale[0] + o.uv_off[0]) as f32, (uv[1] as f64 * o.uv_scale[1] + o.uv_off[1]) as f32, dk[0] as f32, dk[1] as f32, dk[2] as f32]
            };
            // A smooth, solid, lit mesh (a rock of 20 000 triangles): a corner goes to the
            // screen and gets its light once, not once for each triangle round it, and a
            // triangle that faces the eye with all of it in front of the near plane is
            // written straight out. The rest (cut by the near plane, the back of a
            // double mesh) goes the general way below, with the same result.
            let fast = !vn.is_empty() && o.opacity >= 1.0 && !o.wsurf && self.water.is_none() && !o.emissive && o.mesh.glow.is_empty()
                && (hook || !phong || !vsun.is_empty());
            let mut vscr: Vec<Option<V3>> = vec![None; if fast { world.len() } else { 0 }];
            let mut vfin: Vec<Option<[f32; 3]>> = vec![None; if fast { world.len() } else { 0 }];
            for (fi, face) in o.mesh.faces.iter().enumerate() {
                if fast && face.len() == 3 {
                    let (pa, pb, pc) = (world[face[0]], world[face[1]], world[face[2]]);
                    let towards = sub(mul(add(add(pa, pb), pc), 1.0 / 3.0), cam);
                    if dot(cross(sub(pb, pa), sub(pc, pa)), towards) > 0.0 {
                        if !o.double {
                            continue;
                        }
                    } else {
                        let mut q = [[0.0; 3]; 3];
                        let mut whole = true;
                        for (k, &i) in face.iter().enumerate() {
                            let sp = match vscr[i] {
                                Some(sp) => sp,
                                None => {
                                    let v = to_view(world[i]);
                                    let sp = if v[2] >= near { [cx + v[0] / v[2] * focal, cy - v[1] / v[2] * focal, v[2]] } else { [0.0, 0.0, v[2]] };
                                    vscr[i] = Some(sp);
                                    sp
                                }
                            };
                            if sp[2] < near {
                                whole = false;
                                break;
                            }
                            q[k] = sp;
                        }
                        if whole {
                            if q[0][0].max(q[1][0]).max(q[2][0]) < 0.0 || q[0][1].max(q[1][1]).max(q[2][1]) < 0.0
                                || q[0][0].min(q[1][0]).min(q[2][0]) > w || q[0][1].min(q[1][1]).min(q[2][1]) > h {
                                continue;
                            }
                            if hook {
                                let start = mtris.len() / MSTRIDE;
                                for (k, &i) in face.iter().enumerate() {
                                    let corner = match vhook[i] {
                                        Some(v) => v,
                                        None => {
                                            let (p, nn, base) = (world[i], vn[i], vc[i]);
                                            let col = self.fogged_at(self.shade_sunlit(nn, p, base, o.shiny, cam, o.env, sun_at(i)), p);
                                            let (rest, sun, _) = self.light_parts(nn, p, 0.0, cam, o.env);
                                            let mut v = [0f32; 23];
                                            for (j, x) in [p, nn, col, base, rest, mul(sun, sun_at(i))].iter().flatten().enumerate() {
                                                v[j] = *x as f32;
                                            }
                                            v[18..].copy_from_slice(&extra(i, nn, p, false, sun_at(i)));
                                            vhook[i] = Some(v);
                                            v
                                        }
                                    };
                                    mtris.extend_from_slice(&[q[k][0] as f32, q[k][1] as f32, d(q[k][2]) as f32, q[k][2] as f32]);
                                    mtris.extend_from_slice(&corner);
                                }
                                match mbatches.last_mut() {
                                    Some(bt) if bt.0 == mkey && bt.1 == o.uniforms && bt.4 == mtex && bt.2 + bt.3 == start => bt.3 += 3,
                                    _ => mbatches.push((mkey.to_string(), o.uniforms.clone(), start, 3, mtex.to_string())),
                                }
                            } else {
                                for (k, &i) in face.iter().enumerate() {
                                    let cc = match vfin[i] {
                                        Some(cc) => cc,
                                        None => {
                                            let lit = match vlit[i] {
                                                Some(c) => c,
                                                None => {
                                                    let c = self.shade_sunlit(vn[i], world[i], vc[i], o.shiny, cam, o.env, sun_at(i));
                                                    vlit[i] = Some(c);
                                                    c
                                                }
                                            };
                                            let c = self.fogged_at(lit, world[i]);
                                            let cc = [c[0] as f32, c[1] as f32, c[2] as f32];
                                            vfin[i] = Some(cc);
                                            cc
                                        }
                                    };
                                    tris.extend_from_slice(&[q[k][0] as f32, q[k][1] as f32, d(q[k][2]) as f32, cc[0], cc[1], cc[2]]);
                                }
                            }
                            drawn += 1;
                            continue;
                        }
                    }
                }
                let a = world[face[0]];
                let b = world[face[1]];
                let c = world[face[face.len() - 1]];
                let mut n = norm(cross(sub(b, a), sub(c, a)));
                let mut centre = [0.0, 0.0, 0.0];
                for &i in face.iter() {
                    centre = add(centre, world[i]);
                }
                centre = mul(centre, 1.0 / face.len() as f64);
                let towards = sub(centre, cam);
                if dot(n, towards) > 0.0 {
                    if !o.double {
                        continue;
                    }
                    n = mul(n, -1.0);
                }
                let view: Vec<V3> = face.iter().map(|&i| to_view(world[i])).collect();
                if view.iter().all(|p| p[2] < near) {
                    continue;
                }
                let pts = project(&view);
                if pts.len() < 3 {
                    continue;
                }
                let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
                for p in pts.iter() {
                    x0 = x0.min(p[0]); x1 = x1.max(p[0]);
                    y0 = y0.min(p[1]); y1 = y1.max(p[1]);
                }
                if x1 < 0.0 || y1 < 0.0 || x0 > w || y0 > h {
                    continue;
                }
                let (fc, unlit) = o.paint(fi);
                if hook {
                    // per pixel by the hook (see `mtris`); a face cut by the near plane is
                    // cut here with its corners' values, so it keeps the hook (a sheet of
                    // water the eye floats in always has such faces)
                    let flip = if dot(norm(cross(sub(b, a), sub(c, a))), towards) > 0.0 { -1.0 } else { 1.0 };
                    let corner: Vec<[f32; 23]> = face.iter().map(|&i| {
                        // (a smooth corner seen from its front is the same for every face round it)
                        if flip > 0.0 {
                            if let Some(Some(v)) = vhook.get(i) {
                                return *v;
                            }
                        }
                        let p = world[i];
                        let (nn, base) = if vn.is_empty() { (n, fc) } else { (mul(vn[i], flip), vc[i]) };
                        let col = match (&self.water, o.wsurf && !vn.is_empty()) {
                            (Some(wt), true) => self.fogged_at(wt.surface_color(vn[i], p, cam), p),
                            _ => self.fogged_at(if unlit { base } else { self.shade_sunlit(nn, p, base, o.shiny, cam, o.env, sun_at(i)) }, p),
                        };
                        let (rest, sun) = if unlit { ([1.0; 3], [0.0; 3]) } else { let (r, s, _) = self.light_parts(nn, p, 0.0, cam, o.env); (r, mul(s, sun_at(i))) };
                        let mut v = [0f32; 23];
                        for (k, x) in [p, nn, col, base, rest, sun].iter().flatten().enumerate() {
                            v[k] = *x as f32;
                        }
                        v[18..].copy_from_slice(&extra(i, nn, p, unlit, sun_at(i)));
                        if flip > 0.0 && i < vhook.len() {
                            vhook[i] = Some(v);
                        }
                        v
                    }).collect();
                    let (pts, corner) = if view.iter().all(|p| p[2] >= near) {
                        (pts, corner)
                    } else {
                        let mut cp: Vec<V3> = Vec::with_capacity(face.len() + 2);
                        let mut cc: Vec<[f32; 23]> = Vec::with_capacity(face.len() + 2);
                        for i in 0..view.len() {
                            let j = (i + 1) % view.len();
                            let (pa, pb) = (view[i], view[j]);
                            if pa[2] >= near {
                                cp.push(pa);
                                cc.push(corner[i]);
                            }
                            if (pa[2] >= near) != (pb[2] >= near) {
                                let t = (near - pa[2]) / (pb[2] - pa[2]);
                                cp.push(add(pa, mul(sub(pb, pa), t)));
                                let mut v = [0f32; 23];
                                for k in 0..23 {
                                    v[k] = corner[i][k] + (corner[j][k] - corner[i][k]) * t as f32;
                                }
                                cc.push(v);
                            }
                        }
                        (cp.iter().map(|p| [cx + p[0] / p[2] * focal, cy - p[1] / p[2] * focal, p[2]]).collect(), cc)
                    };
                    let start = mtris.len() / MSTRIDE;
                    for k in 1..pts.len() - 1 {
                        for &j in [0, k, k + 1].iter() {
                            let q = pts[j];
                            mtris.extend_from_slice(&[q[0] as f32, q[1] as f32, d(q[2]) as f32, q[2] as f32]);
                            mtris.extend_from_slice(&corner[j]);
                        }
                    }
                    let cnt = (pts.len() - 2) * 3;
                    match mbatches.last_mut() {
                        Some(bt) if bt.0 == mkey && bt.1 == o.uniforms && bt.4 == mtex && bt.2 + bt.3 == start => bt.3 += cnt,
                        _ => mbatches.push((mkey.to_string(), o.uniforms.clone(), start, cnt, mtex.to_string())),
                    }
                    drawn += 1;
                    continue;
                }
                let dist = dot(towards, towards).sqrt();
                if !vn.is_empty() && !unlit && o.opacity >= 1.0 && pts.len() == face.len() && view.iter().all(|p| p[2] >= near) {
                    // a colour a corner; the back of a double mesh turns its normals round
                    let flip = if dot(norm(cross(sub(b, a), sub(c, a))), towards) > 0.0 { -1.0 } else { 1.0 };
                    if phong && vsun.is_empty() {
                        // per-pixel light (see `ptris`): what a corner needs for it
                        // (a mesh with its own shadow is lit at the corners instead)
                        let corner: Vec<[f32; 15]> = face.iter().map(|&i| {
                            let n = mul(vn[i], flip);
                            let e = norm(sub(cam, world[i]));
                            // the mirrored surroundings a corner (polished metal, see `env_light`)
                            let r = if o.env > 0.0 { add(self.rest_light(n, world[i]), mul(self.env_light(n, e), o.env)) } else { self.rest_light(n, world[i]) };
                            let fk = self.fog_k(dot(sub(world[i], cam), sub(world[i], cam)).sqrt());
                            [vc[i][0] as f32, vc[i][1] as f32, vc[i][2] as f32, r[0] as f32, r[1] as f32, r[2] as f32,
                             n[0] as f32, n[1] as f32, n[2] as f32, e[0] as f32, e[1] as f32, e[2] as f32, o.shiny as f32, fk as f32, 0.0]
                        }).collect();
                        for k in 1..pts.len() - 1 {
                            for &j in [0, k, k + 1].iter() {
                                let p = pts[j];
                                ptris.extend_from_slice(&[p[0] as f32, p[1] as f32, d(p[2]) as f32]);
                                ptris.extend_from_slice(&corner[j][..15]);
                            }
                        }
                        drawn += 1;
                        continue;
                    }
                    let cols: Vec<V3> = face.iter().map(|&i| {
                        if o.wsurf {
                            if let Some(wt) = &self.water {
                                if vlit[i].is_none() {
                                    vlit[i] = Some(self.fogged_at(wt.surface_color(vn[i], world[i], cam), world[i]));
                                }
                                return vlit[i].unwrap();
                            }
                        }
                        let lit = if flip > 0.0 {
                            match vlit[i] {
                                Some(c) => c,
                                None => {
                                    let c = self.shade_sunlit(vn[i], world[i], vc[i], o.shiny, cam, o.env, sun_at(i));
                                    vlit[i] = Some(c);
                                    c
                                }
                            }
                        } else {
                            self.shade_sunlit(mul(vn[i], flip), world[i], vc[i], o.shiny, cam, o.env, sun_at(i))
                        };
                        self.fogged_at(lit, world[i])
                    }).collect();
                    for k in 1..pts.len() - 1 {
                        for &j in [0, k, k + 1].iter() {
                            let p = pts[j];
                            let cc = cols[j];
                            tris.extend_from_slice(&[p[0] as f32, p[1] as f32, d(p[2]) as f32, cc[0] as f32, cc[1] as f32, cc[2] as f32]);
                        }
                    }
                    drawn += 1;
                    continue;
                }
                let lit = if unlit { fc } else { self.shade_shiny(n, centre, fc, o.shiny, cam, o.env) };
                let c = self.fogged_at(lit, centre);
                if o.opacity < 1.0 {
                    // see-through: added over what is behind, after the solid
                    // faces and far ones first (see `tris`)
                    let z = pts.iter().map(|p| p[2]).sum::<f64>() / pts.len() as f64;
                    let k = o.opacity;
                    // (layer below 0: a backdrop, at the far end and before the others,
                    // so that everything else, a JSX world too, is drawn over its light)
                    let back = o.layer < 0;
                    let dd: Vec<V3> = pts.iter().map(|p| [p[0], p[1], if back { 2.9999 } else { d(p[2]) + 2.0 }]).collect();
                    glow.push((if back { z + 1e12 } else { z }, dd, [c[0] * k, c[1] * k, c[2] * k], false));
                } else {
                    fan(&mut tris, &pts, &d, c);
                }
                drawn += 1;
            }
            if blurred && tris.len() > soft_from {
                soft.push((sigma, tris.drain(soft_from..).collect()));
            }
        }
        if self.diag {
            self.paths = notes;
        }
        glow.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        let t0 = tris.len();
        let mut back = 0;
        for (z, pts, c, disc) in glow.iter() {
            if *disc {
                soft_disc(&mut tris, pts, *c);
            } else {
                fan(&mut tris, pts, &|z| z, *c);
            }
            if *z >= 1e11 {
                back = tris.len() - t0;
            }
        }
        self.through_back = back;
        tris.extend_from_slice(&sparks);
        // the out-of-focus objects by levels: those about as soft as each other
        // (within a quarter) together, at most four levels, the far ones first
        self.btris.clear();
        self.blurs.clear();
        self.cloudv.clear();
        if !soft.is_empty() {
            soft.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            // (sigma of its first object, the objects' sigmas summed, how many, triangles)
            let mut levels: Vec<(f64, f64, f64, Vec<f32>)> = Vec::new();
            for (sg, t) in soft {
                let full = levels.len() >= 4;
                match levels.last_mut() {
                    Some(l) if sg <= l.0 * 1.25 || full => {
                        l.1 += sg;
                        l.2 += 1.0;
                        l.3.extend_from_slice(&t);
                    }
                    _ => levels.push((sg, sg, 1.0, t)),
                }
            }
            let nearest = |t: &[f32]| t.chunks_exact(6).fold(f32::MAX, |m, c| m.min(c[2]));
            levels.sort_by(|a, b| nearest(&b.3).partial_cmp(&nearest(&a.3)).unwrap_or(std::cmp::Ordering::Equal));
            // laid 7 % nearer than its nearest corner (depth is a - b / z)
            let a = (1.0 / dn) / (1.0 / dn - 1.0 / df);
            self.blurs.extend_from_slice(&[t0 as f32, levels.len() as f32]);
            for (_, sum, n, t) in levels.iter() {
                let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                for c in t.chunks_exact(6) {
                    x0 = x0.min(c[0]); x1 = x1.max(c[0]);
                    y0 = y0.min(c[1]); y1 = y1.max(c[1]);
                }
                let dmin = nearest(t) as f64;
                let lay = (dmin - 0.07 * (a - dmin)).max(0.0);
                let from = self.btris.len();
                self.btris.extend_from_slice(t);
                self.blurs.extend_from_slice(&[from as f32, self.btris.len() as f32, (sum / n) as f32, lay as f32, x0, y0, x1, y1]);
            }
        }
        // the clouds: laid where the see-through triangles start
        self.cloudv = match self.clouds.as_ref() {
            Some(c) if self.blur_ok => {
                let sun = match (self.sun, self.sun_of_light) {
                    (Some(s), _) => sub(s, cam),
                    (None, Some((d, _))) => d,
                    _ => [0.3, 1.0, 0.2],
                };
                c.describe(t0, cam, r, u, f, focal, cx, cy, w, h, dn, df, sun, self.eye.is_some())
            }
            _ => Vec::new(),
        };
        self.drawn = drawn;
        self.tris = tris;
        self.ptris = ptris;
        self.plights = plights;
        self.menv = if mtris.is_empty() && gdraws.is_empty() && self.mgpu.is_empty() { Vec::new() } else { self.mesh_env(cam) };
        self.genv = if gdraws.is_empty() { Vec::new() } else { self.gpu_env(cam, r, u, f, focal, cx, cy, dn, df) };
        // (where GPU particles go in `tris`: after the solid triangles, before the see-through ones)
        if let Some(v) = self.genv.get_mut(21) {
            *v = (t0 / 6) as f32;
        }
        self.gdraws = gdraws;
        self.gcam = cam;
        self.mtris = mtris;
        self.mbatches = mbatches;
    }

    /// What every mesh() hook gets (see `menv`).
    fn mesh_env(&self, eye: V3) -> Vec<f32> {
        let w = self.water.unwrap_or(Water::from(&Json::Null, None));
        let on = if self.water.is_some() { 1.0 } else { 0.0 };
        let mut v: Vec<f64> = Vec::with_capacity(MENV);
        v.extend_from_slice(&eye);
        v.extend_from_slice(&[if self.water.is_some() { w.time } else { 0.0 }, on, w.surface]);
        v.extend_from_slice(&w.color);
        v.extend_from_slice(&w.absorb);
        v.push(w.scatter);
        v.extend_from_slice(&w.sun);
        v.extend_from_slice(&w.sun_color);
        v.extend_from_slice(&w.sky);
        v.extend_from_slice(&[w.caustics, w.scale]);
        v.iter().map(|x| *x as f32).collect()
    }
}

/// The shadow map's x and y ways for the way to the sun `l` (lib/shadow.glsl `rg_shadow_basis`).
fn shadow_basis(l: V3) -> (V3, V3) {
    let a = if l[1].abs() < 0.99 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let x = norm(cross(a, l));
    (x, cross(l, x))
}

/// An object's own point in the world (three.js's XYZ order, then the world
/// turn wy), as the corners of its mesh go.
fn turned(o: &Obj, v: V3) -> V3 {
    let (sx, cx) = o.rot[0].sin_cos();
    let (sy, cy) = o.rot[1].sin_cos();
    let (sz, cz) = o.rot[2].sin_cos();
    let (sw, cw) = o.wy.sin_cos();
    let p = [v[0] * o.scale[0], v[1] * o.scale[1], v[2] * o.scale[2]];
    let p = [p[0] * cz - p[1] * sz, p[0] * sz + p[1] * cz, p[2]];
    let p = [p[0] * cy + p[2] * sy, p[1], -p[0] * sy + p[2] * cy];
    let p = [p[0], p[1] * cx - p[2] * sx, p[1] * sx + p[2] * cx];
    let p = if o.wy != 0.0 { [p[0] * cw + p[2] * sw, p[1], -p[0] * sw + p[2] * cw] } else { p };
    add(p, o.pos)
}

/// An object's turn alone (as `turned`, without its size and place).
fn rotated(o: &Obj, v: V3) -> V3 {
    let (sx, cx) = o.rot[0].sin_cos();
    let (sy, cy) = o.rot[1].sin_cos();
    let (sz, cz) = o.rot[2].sin_cos();
    let (sw, cw) = o.wy.sin_cos();
    let p = [v[0] * cz - v[1] * sz, v[0] * sz + v[1] * cz, v[2]];
    let p = [p[0] * cy + p[2] * sy, p[1], -p[0] * sy + p[2] * cy];
    let p = [p[0], p[1] * cx - p[2] * sx, p[1] * sx + p[2] * cx];
    if o.wy != 0.0 { [p[0] * cw + p[2] * sw, p[1], -p[0] * sw + p[2] * cw] } else { p }
}

/// An object's own units to the world (`turned`) as three columns, and its
/// normals' matrix: the columns' cofactors (det × inverse transposed), so that
/// a face's normal goes as the cross product of its turned edges does, for
/// any size, a mirrored one too.
fn obj_matrix(o: &Obj) -> ([V3; 3], [V3; 3]) {
    let e = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let r = [rotated(o, e[0]), rotated(o, e[1]), rotated(o, e[2])];
    let s = o.scale;
    let cof = [s[1] * s[2], s[0] * s[2], s[0] * s[1]];
    ([mul(r[0], s[0]), mul(r[1], s[1]), mul(r[2], s[2])], [mul(r[0], cof[0]), mul(r[1], cof[1]), mul(r[2], cof[2])])
}

fn mat_apply(m: &[V3; 3], v: V3) -> V3 {
    add(add(mul(m[0], v[0]), mul(m[1], v[1])), mul(m[2], v[2]))
}

/// The colour quantized to 0..255 channels, so that close shades merge.
pub(crate) fn q(c: V3) -> [u8; 3] {
    [(c[0].clamp(0.0, 1.0) * 255.0).round() as u8, (c[1].clamp(0.0, 1.0) * 255.0).round() as u8, (c[2].clamp(0.0, 1.0) * 255.0).round() as u8]
}
pub(crate) fn rgb_f(c: [u8; 3]) -> V3 { [c[0] as f64 / 255.0, c[1] as f64 / 255.0, c[2] as f64 / 255.0] }

/// Pushes a polygon's corners half a pixel out from its centre, so that the
/// anti-aliased edges of two neighbouring faces overlap instead of leaving a
/// hairline of background between them.
pub(crate) fn grow(pts: Vec<f32>) -> Vec<f32> {
    let n = (pts.len() / 2) as f32;
    let (mut cx, mut cy) = (0.0f32, 0.0f32);
    for k in (0..pts.len()).step_by(2) {
        cx += pts[k];
        cy += pts[k + 1];
    }
    cx /= n;
    cy /= n;
    let mut out = pts.clone();
    for k in (0..pts.len()).step_by(2) {
        let dx = pts[k] - cx;
        let dy = pts[k + 1] - cy;
        let l = (dx * dx + dy * dy).sqrt();
        if l > 0.01 {
            out[k] += dx / l * 0.6;
            out[k + 1] += dy / l * 0.6;
        }
    }
    out
}

#[cfg(test)]
mod steady_range_tests {
    use super::steady_range;

    #[test]
    fn the_depth_range_stays_while_the_view_moves_a_little() {
        let r = steady_range((0.0, 0.0), 0.3, 40.0);
        assert_eq!(r, (0.25, 64.0));
        // the nearest corner and the farthest wander a little: the same range
        for (n, f) in [(0.27, 41.0), (0.31, 35.0), (0.9, 60.0), (0.26, 17.0)] {
            assert_eq!(steady_range(r, n, f), r);
        }
        // something comes closer than the range, or the far end grows past it
        assert_eq!(steady_range(r, 0.2, 40.0), (0.125, 64.0));
        assert_eq!(steady_range(r, 0.3, 70.0), (0.25, 128.0));
        // the view opens far beyond: a new range
        assert_eq!(steady_range(r, 2.0, 40.0), (2.0, 64.0));
        // Solar Pilot's ship close by: the range still reaches it
        let (n, _) = steady_range((0.0, 0.0), 0.036, 1e8);
        assert!(n <= 0.036 && n > 0.036 / 2.0);
    }
}

#[cfg(test)]
mod mesh_tests {
    use super::*;

    fn faces_at(sc: &mut Scene, z: f64) -> (usize, usize) {
        sc.command("camera", &rg_core::json::parse(&format!(r#"{{ "x": 0, "y": 0, "z": {z}, "lookAt": [0, 0, 0] }}"#)));
        let mut out = DrawStream::new();
        sc.render(&mut out, 400.0, 400.0);
        let o = sc.objs.iter().find(|o| o.id == "s").unwrap();
        (o.lod_at, o.mesh.faces.len())
    }

    #[test]
    fn an_auto_detail_sphere_has_fewer_segments_far_off() {
        let mut sc = Scene::new();
        sc.command("add", &rg_core::json::parse(r#"{ "id": "s", "shape": "sphere", "size": [1], "detail": "auto" }"#));
        let (s0, f0) = faces_at(&mut sc, 2.0);
        let (s1, f1) = faces_at(&mut sc, 20.0);
        let (s3, f3) = faces_at(&mut sc, 400.0);
        assert_eq!(s0, 0);
        assert!(s1 > s0 && f1 < f0, "{s1} {f1} {f0}");
        assert_eq!(s3, 3);
        assert!(f3 < f1);
        // back close: the finest again, with all its faces
        assert_eq!(faces_at(&mut sc, 2.0), (s0, f0));
    }

    #[test]
    fn lod_entries_replace_the_mesh_by_size_and_hide_it_when_tiny() {
        let mut sc = Scene::new();
        sc.command("add", &rg_core::json::parse(r#"{ "id": "s", "shape": "sphere", "size": [1], "detail": 32,
            "lod": [{ "px": 3, "hide": true }, { "px": 60, "shape": "box", "size": [1] }] }"#));
        assert_eq!(sc.lod_step("s"), Some(0));
        // 1 unit wide at 3 units: big, the sphere
        let (a, fa) = faces_at(&mut sc, 3.0);
        assert_eq!(a, 0);
        assert!(fa > 100);
        // far: the box (6 faces)
        assert_eq!(faces_at(&mut sc, 30.0), (1, 6));
        // very far: nothing
        assert_eq!(faces_at(&mut sc, 2000.0), (2, 0));
    }

    #[test]
    fn a_form_holds_at_its_limit() {
        let mut sc = Scene::new();
        sc.command("add", &rg_core::json::parse(r#"{ "id": "s", "shape": "sphere", "size": [1], "lod": [{ "px": 60, "detail": 6 }] }"#));
        // the distance where it is 60 units across (focal 400 / 2 / tan(fov / 2))
        let mut z = 3.0;
        while { let (st, _) = faces_at(&mut sc, z); st == 0 } { z *= 1.01; }
        let edge = z;
        // just inside the limit again: still the coarse one (the margin)
        assert_eq!(faces_at(&mut sc, edge * 0.95).0, 1);
        assert_eq!(faces_at(&mut sc, edge * 0.7).0, 0);
    }

    #[test]
    fn a_mesh_keeps_a_colour_and_glow_a_face() {
        let a = rg_core::json::parse(r##"{ "shape": "mesh", "color": "#808080",
            "verts": [0,0,0, 1,0,0, 0,1,0, 0,0,1],
            "tris": [0,1,2, 0,2,3, 0,1,9],
            "colors": [16711680, "#00ff00"], "glow": [1] }"##);
        let m = tri_mesh(&a);
        // the third triangle points past the corners
        assert_eq!(m.faces.len(), 2);
        let grey = [0.5, 0.5, 0.5];
        assert_eq!(m.face_paint(0, grey, false), ([1.0, 0.0, 0.0], false));
        assert_eq!(m.face_paint(1, grey, false), ([0.0, 1.0, 0.0], true));
        // plain shapes take the object's paint
        let b = mesh("box", &[1.0], 1);
        assert_eq!(b.face_paint(0, grey, true), (grey, true));
    }

    #[test]
    fn a_mirroring_face_shows_the_ground_below_the_horizon_and_the_sky_above() {
        let mut sc = Scene::new();
        sc.command("light", &rg_core::json::parse(r#"{ "id": "ambient", "type": "ambient", "intensity": 0 }"#));
        sc.command("light", &rg_core::json::parse(r#"{ "id": "sun", "type": "directional", "intensity": 0 }"#));
        sc.command("light", &rg_core::json::parse(r##"{ "id": "e", "type": "env", "x": 0, "y": 1, "z": 0, "color": "#ffffff", "sky": "#000000", "intensity": 1 }"##));
        let grey = [0.5, 0.5, 0.5];
        // a wall facing the camera, tilted down: the eye's ray mirrors to the ground
        let down = norm([0.0, -0.5, 1.0]);
        let g = sc.shade_shiny(down, [0.0; 3], grey, 0.0, [0.0, 0.0, 10.0], 1.0);
        assert!(g[0] > 0.45, "{:?}", g);
        // tilted up: it mirrors the black sky
        let up = norm([0.0, 0.5, 1.0]);
        let s = sc.shade_shiny(up, [0.0; 3], grey, 0.0, [0.0, 0.0, 10.0], 1.0);
        assert!(s[0] < 0.01, "{:?}", s);
        // without env the env light adds nothing (and is no point light)
        let none = sc.shade_shiny(down, [0.0; 3], grey, 0.0, [0.0, 0.0, 10.0], 0.0);
        assert_eq!(none, [0.0, 0.0, 0.0]);
    }

    #[test]
    fn a_shiny_face_glints_where_it_mirrors_the_light_to_the_camera() {
        let mut sc = Scene::new();
        sc.command("light", &rg_core::json::parse(r#"{ "id": "a", "type": "ambient", "intensity": 0 }"#));
        sc.command("light", &rg_core::json::parse(r#"{ "id": "s", "type": "directional", "x": 0, "y": 1, "z": 1, "intensity": 1 }"#));
        let grey = [0.5, 0.5, 0.5];
        let up = [0.0, 1.0, 0.0];
        let dull = sc.shade_shiny(up, [0.0; 3], grey, 0.0, [0.0, 10.0, -10.0], 0.0);
        // the camera opposite the light: the face mirrors the light into it
        let lit = sc.shade_shiny(up, [0.0; 3], grey, 1.0, [0.0, 10.0, -10.0], 0.0);
        // the camera beside the light: no glint
        let off = sc.shade_shiny(up, [0.0; 3], grey, 1.0, [0.0, 10.0, 10.0], 0.0);
        assert!(lit[0] > dull[0] + 0.5, "{:?} {:?}", lit, dull);
        assert!((off[0] - dull[0]).abs() < 0.02, "{:?} {:?}", off, dull);
        assert_eq!(sc.shade(up, [0.0; 3], grey), dull);
    }

    #[test]
    fn a_smooth_mesh_is_lit_a_corner_in_gl() {
        // a ridge of two faces; the light from the right side
        let corners = |smooth: bool| -> Vec<[f32; 3]> {
            let mut sc = Scene::new();
            sc.command("camera", &rg_core::json::parse(r#"{ "x": 0, "y": 0, "z": 10, "lookAt": [0, 0, 0] }"#));
            sc.command("light", &rg_core::json::parse(r#"{ "id": "sun", "type": "directional", "x": 1, "y": 0, "z": 1, "intensity": 1 }"#));
            let m = format!(r##"{{ "id": "ridge", "shape": "mesh", "color": "#ffffff", "smooth": {},
                "verts": [-1,0,0, 0,-1,1, 0,1,1, 1,0,0], "tris": [0,1,2, 2,1,3] }}"##, smooth);
            sc.command("add", &rg_core::json::parse(&m));
            sc.gl = true;
            sc.render(&mut DrawStream::new(), 400.0, 400.0);
            assert!(sc.tris.len() >= 36);
            (0..3).map(|i| [sc.tris[i * 6 + 3], sc.tris[i * 6 + 4], sc.tris[i * 6 + 5]]).collect()
        };
        let flat = corners(false);
        assert!(flat[0] == flat[1] && flat[1] == flat[2], "{:?}", flat);
        let smooth = corners(true);
        assert!(smooth[0] != smooth[1], "{:?}", smooth);
    }

    #[test]
    fn a_mesh_hook_face_cut_by_the_near_plane_keeps_the_hook() {
        // a floor the eye stands on: it runs from in front of the eye to behind it
        let mut sc = Scene::new();
        sc.command("camera", &rg_core::json::parse(r#"{ "x": 0, "y": 1, "z": 0, "lookAt": [0, 0.5, -10] }"#));
        sc.command("add", &rg_core::json::parse(r##"{ "id": "floor", "shape": "mesh", "color": "#ffffff", "double": true,
            "verts": [-5,0,-20, 5,0,-20, 5,0,20, -5,0,20], "tris": [0,1,2, 0,2,3],
            "material": { "shader": "sea" } }"##));
        sc.gl = true;
        sc.mesh_ok = true;
        sc.set_shader("sea", "sea#1");
        let mut out = DrawStream::new();
        sc.render(&mut out, 400.0, 400.0);
        // both faces are cut, both go to the hook and none is left to the engine's look
        assert!(sc.mtris.len() >= 2 * 3 * MSTRIDE, "{}", sc.mtris.len());
        assert!(sc.tris.is_empty(), "{}", sc.tris.len());
        for c in sc.mtris.chunks_exact(MSTRIDE) {
            // every corner is in front of the eye, on the floor, within its edges
            assert!(c[3] > 0.0, "{:?}", c);
            assert!(c[5].abs() < 1e-4 && c[4].abs() <= 5.001 && c[6] < 0.5, "{:?}", c);
        }
    }

    #[test]
    fn shadows_put_the_suns_map_in_genv_the_same_for_both_eyes() {
        let mut sc = Scene::new();
        sc.command("camera", &rg_core::json::parse(r#"{ "x": 1e6, "y": 2, "z": 10, "lookAt": [1e6, 0, 0] }"#));
        sc.command("light", &rg_core::json::parse(r#"{ "id": "amb", "type": "ambient", "intensity": 0.4 }"#));
        sc.command("light", &rg_core::json::parse(r#"{ "id": "dim", "type": "directional", "x": 1, "y": 1, "z": 0, "intensity": 0.2 }"#));
        sc.command("light", &rg_core::json::parse(r#"{ "id": "sun", "type": "directional", "x": 0, "y": 3, "z": 4, "intensity": 0.9 }"#));
        sc.command("add", &rg_core::json::parse(r##"{ "id": "b", "shape": "box", "size": [1, 1, 1], "x": 1e6 }"##));
        sc.gl = true;
        sc.mesh_ok = true;
        sc.gpu_ok = true;
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert!(sc.genv[24] == 0.0, "no shadows unless asked");
        sc.command("scene", &rg_core::json::parse(r#"{ "shadows": { "size": 20, "res": 512 } }"#));
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        let g = sc.genv.clone();
        assert_eq!((g[24], g[25], g[26]), (512.0, 10.0, 40.0));
        // the strongest sun, its way; its index among the lights
        assert!((g[30] - 0.0).abs() < 1e-6 && (g[31] - 0.6).abs() < 1e-6 && (g[32] - 0.8).abs() < 1e-6, "{:?}", &g[24..36]);
        assert_eq!(g[35] as usize, sc.lights.iter().position(|l| l.intensity == 0.9).unwrap());
        // the middle a little ahead of the camera, from the eye (small far from the origin)
        assert!(g[27].abs() < 1.0 && g[29] < 0.0 && g[29] > -10.0, "{:?}", &g[27..30]);
        // the next frame is another map; the second VR eye shares the first's
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert_eq!(sc.genv[33], g[33] + 1.0);
        let stamp = sc.shadow_at.0;
        sc.eye_no = 1;
        sc.render_eye(crate::xr::Eye { pos: [1e6, 2.0, 10.0], r: [1.0, 0.0, 0.0], u: [0.0, 1.0, 0.0], f: [0.0, 0.0, -1.0], tan: [1.0, 1.0, 1.0, 1.0] });
        assert_eq!(sc.shadow_at.0, stamp);
        sc.command("scene", &rg_core::json::parse(r#"{ "shadows": false }"#));
        sc.eye_no = 0;
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert_eq!(sc.genv[24], 0.0);
    }

    #[test]
    fn tinted_boxes_share_one_gpu_mesh_and_world_places_need_none() {
        let mut sc = Scene::new();
        sc.command("camera", &rg_core::json::parse(r#"{ "x": 0, "y": 2, "z": 10, "lookAt": [0, 0, 0] }"#));
        sc.command("light", &rg_core::json::parse(r#"{ "id": "amb", "type": "ambient", "intensity": 0.4 }"#));
        sc.command("add", &rg_core::json::parse(r##"{ "id": "a", "shape": "box", "x": -2, "color": "#ffffff", "tint": "#ff0000" }"##));
        sc.command("add", &rg_core::json::parse(r##"{ "id": "b", "shape": "box", "x": 2, "color": "#ffffff", "tint": [0, 0.5, 1], "uvOffset": [0.25, 0.5] }"##));
        sc.gl = true;
        sc.mesh_ok = true;
        sc.gpu_ok = true;
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert_eq!(sc.gdraws.len(), 2);
        assert!(Rc::ptr_eq(&sc.gdraws[0].mesh, &sc.gdraws[1].mesh), "one mesh for both");
        let b = sc.gdraws.iter().find(|d| d.uvo[0] == 0.25).unwrap();
        assert_eq!(b.tint, [0.0, 0.5, 1.0]);
        assert_eq!(b.uvo, [0.25, 0.5, 0.0]);
        // a box has no places: a picture by the world's goes through the hook all the same
        sc.command("set", &rg_core::json::parse(r#"{ "id": "a", "texture": "img/wall.png", "uvMode": "world", "textureRepeat": [0.5, 0.5] }"#));
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        let a = sc.gdraws.iter().find(|d| d.hook).unwrap();
        assert_eq!((a.uvo[2], a.uv, a.texture.as_str()), (1.0, [0.5, 0.5], "/img/wall.png"));
        // on the CPU the tint is in the face colours
        let mut cpu = Scene::new();
        cpu.command("camera", &rg_core::json::parse(r#"{ "x": 0, "y": 0, "z": 10, "lookAt": [0, 0, 0] }"#));
        cpu.command("light", &rg_core::json::parse(r#"{ "id": "amb", "type": "ambient", "intensity": 1 }"#));
        cpu.command("add", &rg_core::json::parse(r##"{ "id": "a", "shape": "box", "color": "#ffffff", "tint": [1, 0, 0] }"##));
        cpu.gl = true;
        cpu.render(&mut DrawStream::new(), 400.0, 400.0);
        assert!(!cpu.tris.is_empty());
        assert!(cpu.tris.chunks_exact(6).all(|c| c[4] == 0.0 && c[5] == 0.0 && c[3] > 0.0), "red only");
    }

    #[test]
    fn trees_are_grown_once_and_drawn_by_their_distance() {
        let mut sc = Scene::new();
        sc.command("camera", &rg_core::json::parse(r#"{ "x": 0, "y": 5, "z": 12, "lookAt": [0, 5, 0], "far": 5000 }"#));
        sc.command("light", &rg_core::json::parse(r#"{ "id": "sun", "type": "directional", "x": 0, "y": 1, "z": 1, "intensity": 0.9 }"#));
        sc.command("scene", &rg_core::json::parse(r#"{ "wind": { "x": 0, "z": 2, "strength": 0.5 } }"#));
        // two in view, near and far; one behind the camera
        sc.command("add", &rg_core::json::parse(r##"{ "id": "f", "shape": "tree", "preset": "birch", "height": 10,
            "places": [[0, 0, 0, 1.2, 1], [20, 0, -900, 0, 0.5, "#ff0000"], [0, 0, 80]] }"##));
        sc.command("add", &rg_core::json::parse(r#"{ "id": "g", "shape": "tree", "preset": "birch", "height": 10, "x": 3 }"#));
        sc.gl = true;
        sc.mesh_ok = true;
        sc.gpu_ok = true;
        sc.render(&mut DrawStream::new(), 800.0, 800.0);
        assert_eq!(sc.gdraws.len(), 3, "the one behind is left out");
        assert!(sc.gdraws.iter().all(|d| d.tree && d.hook && d.texture == "rg:tree/leaf/birch" && d.normal_map == "rg:tree/bark/birch"));
        let (near, far, other) = (&sc.gdraws[0], &sc.gdraws[1], &sc.gdraws[2]);
        assert!(Rc::ptr_eq(&near.mesh, &other.mesh), "alike trees of two objects share their corners");
        assert!(far.mesh.data.len() * 8 < near.mesh.data.len(), "{} {}", far.mesh.data.len(), near.mesh.data.len());
        assert_eq!(far.tint, [1.0, 0.0, 0.0]);
        assert!((near.uvo[1] - 10.0).abs() < 1e-3 && (far.uvo[1] - 5.0).abs() < 1e-3, "their heights for the wind");
        assert!(near.uniforms.starts_with("wind=0.0000,1.0000,0.5000,"), "{}", near.uniforms);
        // as high as asked, its foot at the ground
        let ys = near.mesh.data.chunks(GSTRIDE).map(|c| c[1]);
        let (lo, hi) = ys.fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(y), b.max(y)));
        assert!((hi - 10.0).abs() < 0.3 && lo > -0.5 && lo < 0.5, "{lo} {hi}");
        // moved nearer: another level; no leaves: bark only
        sc.command("set", &rg_core::json::parse(r#"{ "id": "f", "places": [[0, 0, 0]] }"#));
        sc.command("add", &rg_core::json::parse(r#"{ "id": "g", "shape": "tree", "preset": "birch", "height": 10, "leaves": false }"#));
        sc.render(&mut DrawStream::new(), 800.0, 800.0);
        assert_eq!(sc.gdraws.len(), 2);
        assert!(sc.gdraws[1].mesh.data.chunks(GSTRIDE).all(|c| c[12] <= 0.0), "bark only");
        // a host without GPU meshes: plain faces
        sc.gpu_ok = false;
        sc.render(&mut DrawStream::new(), 800.0, 800.0);
        assert!(sc.gdraws.is_empty() && !sc.tris.is_empty());
    }

    #[test]
    fn solid_meshes_go_to_the_gpu_placed_from_the_eye() {
        let mut sc = Scene::new();
        // far from the origin (Solar Pilot's real scale): the matrix is from the eye
        sc.command("camera", &rg_core::json::parse(r#"{ "x": 1e7, "y": 0, "z": 10, "lookAt": [1e7, 0, 0] }"#));
        sc.command("light", &rg_core::json::parse(r#"{ "id": "amb", "type": "ambient", "intensity": 0.4 }"#));
        sc.command("add", &rg_core::json::parse(r##"{ "id": "b", "shape": "box", "size": [1, 1, 1], "x": 10000001, "y": 0.5, "z": 0, "sx": 2, "color": "#ff0000" }"##));
        sc.command("add", &rg_core::json::parse(r##"{ "id": "leaf", "shape": "mesh", "double": true, "verts": [0,0,0, 1,0,0, 0,1,0], "tris": [0,1,2], "x": 1e7 }"##));
        sc.command("add", &rg_core::json::parse(r##"{ "id": "glass", "shape": "box", "size": [1, 1, 1], "x": 1e7, "z": 2, "opacity": 0.5 }"##));
        sc.gl = true;
        sc.mesh_ok = true;
        sc.gpu_ok = true;
        let mut out = DrawStream::new();
        sc.render(&mut out, 400.0, 400.0);
        assert_eq!(sc.gdraws.len(), 2, "the box and the leaf; the see-through box stays on the CPU");
        assert!(!sc.tris.is_empty());
        let b = &sc.gdraws[0];
        // 6 faces of 2 triangles; the place from the eye exact; x doubled by sx
        assert_eq!(b.mesh.data.len(), 12 * 3 * GSTRIDE);
        assert_eq!(&b.m[9..12], &[1.0, 0.5, -10.0]);
        assert_eq!(b.m[0], 2.0);
        assert_eq!(&b.n[0..3], &[1.0, 0.0, 0.0]);
        assert_eq!(&b.n[3..6], &[0.0, 2.0, 0.0]);
        // a double face brings its back as a triangle of its own, the normal turned round
        let l = &sc.gdraws[1].mesh.data;
        assert_eq!(l.len(), 2 * 3 * GSTRIDE);
        assert!(l[5] > 0.0 && l[3 * GSTRIDE + 5] < 0.0);
        assert_eq!(sc.genv.len(), GENV);
        assert_eq!(sc.genv[20], sc.lights.len() as f32);
        // the next frame: the same corners on the GPU, not made again
        let id = b.mesh.id;
        sc.command("set", &rg_core::json::parse(r#"{ "id": "b", "ry": 0.5 }"#));
        sc.render(&mut out, 400.0, 400.0);
        assert_eq!(sc.gdraws[0].mesh.id, id);
        // a look away from it: left out
        sc.command("camera", &rg_core::json::parse(r#"{ "x": 1e7, "y": 0, "z": 10, "lookAt": [1e7, 0, 20] }"#));
        sc.render(&mut out, 400.0, 400.0);
        assert!(sc.gdraws.is_empty());
    }

    #[test]
    fn a_mesh_hook_gets_world_corners_and_its_uniforms() {
        let mut sc = Scene::new();
        sc.command("scene", &rg_core::json::parse(r##"{ "water": { "surface": 2, "color": "#0d4050", "time": 1.5 } }"##));
        sc.command("camera", &rg_core::json::parse(r#"{ "x": 0, "y": 0, "z": 10, "lookAt": [0, 0, 0] }"#));
        sc.command("light", &rg_core::json::parse(r#"{ "id": "amb", "type": "ambient", "intensity": 0.2 }"#));
        sc.command("light", &rg_core::json::parse(r#"{ "id": "sun", "type": "directional", "x": 0, "y": 1, "z": 1, "intensity": 0.9 }"#));
        sc.command("add", &rg_core::json::parse(r##"{ "id": "floor", "shape": "mesh", "color": "#ffffff",
            "verts": [-1,-1,0, 1,-1,0, 1,1,0, -1,1,0], "tris": [0,1,2, 0,2,3],
            "material": { "shader": "sea", "u": { "glow": 2, "tint": [1, 0.5, 0] } } }"##));
        sc.gl = true;
        let mut out = DrawStream::new();
        // no host for it, or the shader not registered: plain triangles
        sc.render(&mut out, 400.0, 400.0);
        let plain = sc.tris.len();
        assert!(sc.mtris.is_empty());
        sc.mesh_ok = true;
        sc.render(&mut out, 400.0, 400.0);
        assert!(sc.mtris.is_empty() && sc.tris.len() == plain);
        sc.set_shader("sea", "sea#1");
        sc.render(&mut out, 400.0, 400.0);
        assert_eq!(sc.mtris.len(), 2 * 3 * MSTRIDE);
        assert_eq!(sc.tris.len(), plain - 2 * 3 * 6);
        assert_eq!(sc.mbatches, vec![("sea#1".to_string(), "glow=2;tint=1,0.5,0".to_string(), 0, 6, String::new())]);
        assert_eq!(sc.menv.len(), MENV);
        // eye, the water's time, water on, its surface
        assert_eq!(&sc.menv[..6], &[0.0, 0.0, 10.0, 1.5, 1.0, 2.0]);
        for c in sc.mtris.chunks_exact(MSTRIDE) {
            // the view depth is the eye's distance along its way; the corner is one of the floor's
            assert!((c[3] - 10.0).abs() < 1e-4, "{:?}", c);
            assert!((c[4].abs() - 1.0).abs() < 1e-6 && (c[5].abs() - 1.0).abs() < 1e-6 && c[6] == 0.0, "{:?}", c);
            // the normal towards the eye, white as its own colour, the sun apart from the rest
            assert_eq!(&c[7..10], &[0.0, 0.0, 1.0]);
            assert_eq!(&c[13..16], &[1.0, 1.0, 1.0]);
            // under water both lights have lost more red than blue
            assert!(c[19] > 0.0 && c[21] > c[19] * 1.2, "{:?}", c);
            assert!(c[16] > 0.0 && c[18] > c[16] * 1.2, "{:?}", c);
        }
    }

    /// A square facing the camera, its left half of the picture's left (u 0..0.5).
    fn textured_square(extra: &str) -> Scene {
        let mut sc = Scene::new();
        sc.dir = "/games/t".into();
        sc.command("camera", &rg_core::json::parse(r#"{ "x": 0, "y": 0, "z": 10, "lookAt": [0, 0, 0] }"#));
        sc.command("light", &rg_core::json::parse(r#"{ "id": "amb", "type": "ambient", "intensity": 1 }"#));
        sc.command("add", &rg_core::json::parse(&format!(r##"{{ "id": "sq", "shape": "mesh", "color": "#ffffff",
            "verts": [-1,-1,0, 1,-1,0, 1,1,0, -1,1,0], "tris": [0,1,2, 0,2,3], "uvs": [0,1, 0.5,1, 0.5,0, 0,0],
            "texture": "img/pic.png" {} }}"##, extra)));
        sc.gl = true;
        sc
    }

    #[test]
    fn a_streak_close_to_the_eye_is_not_drawn() {
        // 10 long: whole from 40 away, gone within 20
        assert_eq!(streak_near([0.0, 0.0, 100.0], [10.0, 0.0, 0.0], 1.0), 1.0);
        assert_eq!(streak_near([0.0, 0.0, 40.0], [10.0, 0.0, 0.0], 1.0), 1.0);
        assert!((streak_near([0.0, 0.0, 30.0], [10.0, 0.0, 0.0], 1.0) - 2.0 / 3.0).abs() < 1e-9);
        assert_eq!(streak_near([0.0, 0.0, 20.0], [10.0, 0.0, 0.0], 1.0), 0.0);
        assert_eq!(streak_near([0.0, 0.0, 1.0], [10.0, 0.0, 0.0], 0.0), 1.0);
    }

    #[test]
    fn diag_notes_why_a_mesh_left_the_gpu_path() {
        // shiny: not kept on the GPU as a hooked mesh, lit on the CPU (ends VR multiview)
        let mut sc = textured_square(r#", "smooth": true, "shiny": 0.5"#);
        sc.mesh_ok = true;
        sc.mesh_gpu = true;
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert!(sc.paths.is_empty(), "nothing noted without diag");
        sc.diag = true;
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert_eq!(sc.paths.len(), 1);
        let n = &sc.paths[0];
        assert_eq!((n.id.as_str(), n.path, n.why_hook), ("sq", "cpu-hook", "shiny or env"));
        assert_eq!((n.why, n.lost), ("the host draws no GPU meshes", ""));
        assert!(n.ends_multiview());
        // on the GPU (gdraws): nothing noted
        sc.gpu_ok = true;
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert!(sc.paths.is_empty(), "{:?}", sc.paths);
        // a picture on a mesh without uvs: left out on every path, which the note says
        let mut sc = Scene::new();
        sc.command("add", &rg_core::json::parse(r##"{ "id": "b", "shape": "box", "texture": "img/p.png" }"##));
        sc.gl = true;
        sc.gpu_ok = true;
        sc.diag = true;
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert_eq!((sc.paths.len(), sc.paths[0].path, sc.paths[0].lost), (1, "gpu", "its picture: the mesh has no uvs (give uvs, or uvWorld)"));
        // see-through: on the CPU, not ending multiview
        let mut sc = textured_square(r#", "opacity": 0.5"#);
        sc.gpu_ok = true;
        sc.diag = true;
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert_eq!(sc.paths.len(), 1);
        assert_eq!((sc.paths[0].path, sc.paths[0].why), ("see-through", "see-through (opacity below 1)"));
        assert_eq!(sc.paths[0].lost, "its picture, normal map and hook (see-through faces are drawn plain)");
        assert!(!sc.paths[0].ends_multiview());
        // out of focus: drawn without its picture, which the note says
        let mut sc = textured_square(r#", "blur": 30"#);
        sc.gpu_ok = true;
        sc.blur_ok = true;
        sc.diag = true;
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert_eq!((sc.paths[0].path, sc.paths[0].lost), ("blur", "its picture, normal map and hook (drawn plain)"));
    }

    #[test]
    fn a_smooth_mesh_with_a_games_hook_stays_on_the_gpu_on_a_flat_screen() {
        // without a hook a flat screen lights a smooth mesh per pixel itself
        // (`ptris`); a hook does that on its own, from the GPU's corners
        let mut sc = Scene::new();
        sc.command("camera", &rg_core::json::parse(r#"{ "x": 0, "y": 0, "z": 10, "lookAt": [0, 0, 0] }"#));
        let m = r#""shape": "mesh", "smooth": true, "verts": [0,0,0, 1,0,0, 1,1,0, 0,1,0.2], "tris": [0,1,2, 0,2,3]"#;
        sc.command("add", &rg_core::json::parse(&format!(r#"{{ "id": "plain", {} }}"#, m)));
        sc.command("add", &rg_core::json::parse(&format!(r#"{{ "id": "painted", {}, "material": {{ "shader": "paint" }} }}"#, m)));
        sc.shaders.push(("paint".to_string(), "game:paint".to_string()));
        sc.gl = true;
        sc.unified = true;
        sc.gpu_ok = true;
        sc.mesh_ok = true;
        let mut out = DrawStream::new();
        sc.render(&mut out, 400.0, 400.0);
        assert_eq!(sc.gdraws.len(), 1);
        assert!(sc.mtris.is_empty());
    }

    #[test]
    fn a_kept_mesh_takes_its_picture_and_places_to_the_gpu() {
        // smooth, solid, plain light: kept on the GPU, by the engine's own hook, with its places
        let mut sc = textured_square(r#", "smooth": true, "textureRepeat": [2, 3]"#);
        sc.mesh_ok = true;
        sc.mesh_gpu = true;
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert!(sc.mtris.is_empty() && sc.mgpu.len() == 1, "{} {}", sc.mtris.len(), sc.mgpu.len());
        let g = &sc.mgpu[0];
        assert_eq!((g.0.as_str(), g.7.as_str(), g.6[60]), ("", "/games/t/img/pic.png", 1.0));
        let uv: Vec<(f32, f32)> = g.4.chunks_exact(GPU_STRIDE).map(|c| (c[13], c[14])).collect();
        assert_eq!(uv, vec![(0.0, 3.0), (1.0, 3.0), (1.0, 0.0), (0.0, 0.0)]);
        // a game's hook and a picture without places (a rock: the hook finds its own):
        // the picture is bound, the hook's `tex` and `dk` stay off
        let mut sc = Scene::new();
        sc.dir = "/games/t".into();
        sc.command("light", &rg_core::json::parse(r#"{ "id": "amb", "type": "ambient", "intensity": 1 }"#));
        sc.command("add", &rg_core::json::parse(r##"{ "id": "r", "shape": "mesh", "smooth": true, "texture": "img/rock.png",
            "verts": [-1,-1,0, 1,-1,0, 1,1,0, -1,1,0], "tris": [0,1,2, 0,2,3], "material": { "shader": "rock" } }"##));
        sc.command("camera", &rg_core::json::parse(r#"{ "x": 0, "y": 0, "z": 10, "lookAt": [0, 0, 0] }"#));
        sc.gl = true;
        sc.mesh_ok = true;
        sc.set_shader("rock", "rock#1");
        for gpu in [true, false] {
            sc.mesh_gpu = gpu;
            sc.render(&mut DrawStream::new(), 400.0, 400.0);
            if gpu {
                assert_eq!((sc.mgpu[0].0.as_str(), sc.mgpu[0].7.as_str(), sc.mgpu[0].6[60]), ("rock#1", "/games/t/img/rock.png", 0.0));
            } else {
                assert_eq!(sc.mbatches[0].4, "/games/t/img/rock.png");
                assert!(sc.mtris.chunks_exact(MSTRIDE).all(|c| c[22..27] == [0.0; 5]));
            }
        }
        // an unlit mesh is kept too: its own colour, no light
        let mut sc = textured_square(r#", "smooth": true, "emissive": true"#);
        sc.command("light", &rg_core::json::parse(r#"{ "id": "sun", "type": "directional", "x": 0, "y": 0, "z": 1, "intensity": 2 }"#));
        sc.mesh_ok = true;
        sc.mesh_gpu = true;
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert_eq!(sc.mgpu.len(), 1);
        let v = &sc.mgpu[0].6;
        assert_eq!((&v[29..32], &v[36..60]), (&[1.0f32; 3][..], &[0.0f32; 24][..]));
        // without a hook of the game's a picture without places is not drawn
        let mut sc = Scene::new();
        sc.command("add", &rg_core::json::parse(r##"{ "id": "r", "shape": "mesh", "smooth": true, "texture": "img/rock.png",
            "verts": [-1,-1,0, 1,-1,0, 1,1,0, -1,1,0], "tris": [0,1,2, 0,2,3] }"##));
        sc.gl = true;
        sc.mesh_ok = true;
        sc.mesh_gpu = true;
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert!(sc.mgpu.is_empty() && sc.mbatches.is_empty());
    }

    #[test]
    fn a_textured_mesh_goes_to_the_engines_hook_with_its_places_on_the_picture() {
        let mut sc = textured_square(r#", "textureRepeat": [2, 3]"#);
        sc.mesh_ok = true;
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert!(sc.tris.is_empty());
        assert_eq!(sc.mbatches, vec![(String::new(), String::new(), 0, 6, "/games/t/img/pic.png".to_string())]);
        // drawn per pixel: nothing to read on the CPU
        assert!(sc.pictures_wanted().is_empty());
        let mut seen = Vec::new();
        for c in sc.mtris.chunks_exact(MSTRIDE) {
            seen.push((c[22], c[23]));
            // a white object: its colour on the screen is what a unit of colour becomes
            for k in 0..3 {
                assert!(c[24 + k] > 0.1 && (c[24 + k] - c[10 + k]).abs() < 1e-4, "{:?}", c);
            }
        }
        // the corners' places times textureRepeat
        assert!(seen.contains(&(1.0, 0.0)) && seen.contains(&(0.0, 3.0)), "{:?}", seen);
        // the same with a game's hook: its batch has the picture too
        let mut sc = textured_square(r#", "material": { "shader": "sea" }"#);
        sc.mesh_ok = true;
        sc.set_shader("sea", "sea#1");
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert_eq!(sc.mbatches[0].0, "sea#1");
        assert_eq!(sc.mbatches[0].4, "/games/t/img/pic.png");
        // a mesh without uvs has no picture
        let mut sc = Scene::new();
        sc.command("add", &rg_core::json::parse(r#"{ "id": "a", "shape": "box", "texture": "x.png" }"#));
        sc.gl = true;
        sc.mesh_ok = true;
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert!(sc.mtris.is_empty());
    }

    #[test]
    fn a_normal_map_goes_with_the_gpu_draw_and_set_takes_it_off() {
        let mut sc = textured_square(r#", "normalMap": "img/n.png", "normalScale": 2"#);
        sc.command("set", &rg_core::json::parse(r#"{ "id": "sq", "texture": "" }"#));
        sc.mesh_ok = true;
        sc.gpu_ok = true;
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert_eq!(sc.gdraws.len(), 1);
        let d = &sc.gdraws[0];
        // a normal map alone makes it go through the engine's hook
        assert!(d.hook && d.key.is_empty() && d.texture.is_empty());
        assert_eq!((d.normal_map.as_str(), d.normal_k), ("/games/t/img/n.png", 2.0));
        sc.command("set", &rg_core::json::parse(r#"{ "id": "sq", "normalMap": "" }"#));
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert!(!sc.gdraws[0].hook && sc.gdraws[0].normal_map.is_empty());
    }

    #[test]
    fn without_the_hook_a_picture_colours_the_faces() {
        let mut sc = textured_square("");
        assert_eq!(sc.pictures_wanted(), vec!["/games/t/img/pic.png".to_string()]);
        // the picture: red where the square's places are (u 0..0.5, and past its left edge), blue elsewhere
        let png = crate::picture::tests::png_rgb(16, 4, |x, _| if (9..15).contains(&x) { [0, 0, 255] } else { [255, 0, 0] });
        sc.add_picture("/games/t/img/pic.png", crate::picture::decode(&png));
        assert!(sc.pictures_wanted().is_empty());
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert!(sc.mtris.is_empty());
        assert_eq!(sc.tris.len(), 2 * 3 * 6);
        for c in sc.tris.chunks_exact(6) {
            assert!(c[3] > 0.5 && c[4] < 0.05 && c[5] < 0.05, "{:?}", c);
        }
        // a picture that cannot be read leaves the colours as they were
        let mut sc = textured_square("");
        sc.add_picture("/games/t/img/pic.png", None);
        assert!(sc.pictures_wanted().is_empty());
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert!(sc.tris.chunks_exact(6).all(|c| c[3] > 0.9 && c[5] > 0.9));
        // the painter too
        let mut sc = textured_square("");
        sc.gl = false;
        sc.add_picture("/games/t/img/pic.png", crate::picture::decode(&png));
        let mut out = DrawStream::new();
        sc.render(&mut out, 400.0, 400.0);
        assert_eq!(sc.objs[0].mesh.tint.len(), 2);
        assert!(sc.objs[0].mesh.tint.iter().all(|t| t[0] > 0.99 && t[2] < 0.01), "{:?}", sc.objs[0].mesh.tint);
        // a host that draws it per pixel: the tint goes
        sc.gl = true;
        sc.mesh_ok = true;
        sc.render(&mut out, 400.0, 400.0);
        assert!(sc.objs[0].mesh.tint.is_empty());
    }

    #[test]
    fn a_mesh_file_with_places_on_a_picture() {
        // RGM3, flag 2: one triangle with uvs
        let mut f = b"RGM3".to_vec();
        f.extend_from_slice(&1u32.to_le_bytes());
        f.extend_from_slice(&2u32.to_le_bytes());
        f.extend_from_slice(&3u32.to_le_bytes());
        f.extend_from_slice(&1u32.to_le_bytes());
        for v in [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0] {
            f.extend_from_slice(&v.to_le_bytes());
        }
        for i in [0u16, 1, 2] {
            f.extend_from_slice(&i.to_le_bytes());
        }
        f.extend_from_slice(&[255, 128, 0]);
        let ms = mesh_file(&f);
        assert_eq!(ms.len(), 1);
        assert_eq!(ms[0].verts.len(), 3);
        assert_eq!(ms[0].uvs, vec![[0.0, 1.0], [1.0, 1.0], [0.0, 0.0]]);
        assert_eq!(ms[0].faces, vec![vec![0, 1, 2]]);
        // cut short: nothing
        assert!(mesh_file(&f[..f.len() - 4]).is_empty());
        // a heightfield's places run 0..1 across it
        let hf = heightfield(&[2.0, 2.0, 2.0, 2.0], &[1.0; 9]);
        assert_eq!(hf.uvs.len(), 9);
        assert_eq!((hf.uvs[0], hf.uvs[8]), ([0.0, 0.0], [1.0, 1.0]));
    }

    #[test]
    fn a_gltf_model_becomes_parts_by_picture() {
        // two triangles with a picture (embedded), one without
        let mut bin: Vec<u8> = Vec::new();
        for v in [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0] {
            bin.extend_from_slice(&v.to_le_bytes());
        }
        for v in [0.0f32, 1.0, 1.0, 1.0, 0.0, 0.0] {
            bin.extend_from_slice(&v.to_le_bytes());
        }
        let png = crate::picture::tests::png_rgb(2, 2, |_, _| [0, 255, 0]);
        let img_at = bin.len();
        bin.extend_from_slice(&png);
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        let json = format!(r#"{{ "asset": {{ "version": "2.0" }}, "scene": 0, "scenes": [{{ "nodes": [0, 1] }}],
            "nodes": [{{ "mesh": 0 }}, {{ "mesh": 1, "translation": [5, 0, 0] }}],
            "meshes": [{{ "primitives": [{{ "attributes": {{ "POSITION": 0, "TEXCOORD_0": 1 }}, "material": 0 }}] }},
                       {{ "primitives": [{{ "attributes": {{ "POSITION": 0 }}, "material": 1 }}] }}],
            "materials": [{{ "pbrMetallicRoughness": {{ "baseColorTexture": {{ "index": 0 }} }}, "normalTexture": {{ "index": 0, "scale": 0.5 }} }},
                          {{ "pbrMetallicRoughness": {{ "baseColorFactor": [1, 0, 0, 1] }} }}],
            "textures": [{{ "source": 0 }}], "images": [{{ "bufferView": 2, "mimeType": "image/png" }}],
            "buffers": [{{ "byteLength": {} }}],
            "bufferViews": [{{ "buffer": 0, "byteOffset": 0, "byteLength": 36 }}, {{ "buffer": 0, "byteOffset": 36, "byteLength": 24 }},
                            {{ "buffer": 0, "byteOffset": {}, "byteLength": {} }}],
            "accessors": [{{ "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3" }},
                          {{ "bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC2" }}] }}"#, bin.len(), img_at, png.len());
        let mut js = json.into_bytes();
        while js.len() % 4 != 0 {
            js.push(b' ');
        }
        let mut glb = b"glTF".to_vec();
        glb.extend_from_slice(&2u32.to_le_bytes());
        glb.extend_from_slice(&((12 + 8 + js.len() + 8 + bin.len()) as u32).to_le_bytes());
        glb.extend_from_slice(&(js.len() as u32).to_le_bytes());
        glb.extend_from_slice(&0x4E4F534Au32.to_le_bytes());
        glb.extend_from_slice(&js);
        glb.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        glb.extend_from_slice(&0x004E4942u32.to_le_bytes());
        glb.extend_from_slice(&bin);
        let asset = crate::gltf::parse(&glb, &|_| None).unwrap();
        assert_eq!(asset.images.len(), 1);
        assert_eq!(asset.images[0].bytes, png);
        assert_eq!(asset.images[0].ext(), "png");
        assert_eq!(asset.meshes[0][0].uv.len(), 3);
        assert_eq!(asset.meshes[0][0].image, Some(0));
        assert_eq!(asset.meshes[0][0].normal, Some((0, 0.5)));
        assert_eq!(asset.meshes[1][0].normal, None);
        assert!(asset.meshes[1][0].uv.is_empty());
        let mut sc = Scene::new();
        sc.set_gltf(&asset, &["/g/m.glb#0.png".to_string()]);
        sc.command("add", &rg_core::json::parse(r#"{ "id": "m", "shape": "mesh", "src": "m.glb" }"#));
        assert_eq!(sc.objs[0].texture, "/g/m.glb#0.png");
        assert_eq!((sc.objs[0].normal_map.as_str(), sc.objs[0].normal_k), ("/g/m.glb#0.png", 0.5));
        assert_eq!(sc.objs[0].mesh.uvs, vec![[0.0, 1.0], [1.0, 1.0], [0.0, 0.0]]);
        // part 1: the untextured one, red (linear 1 is sRGB 1), moved by its node
        sc.set_gltf(&asset, &["/g/m.glb#0.png".to_string()]);
        sc.command("add", &rg_core::json::parse(r#"{ "id": "n", "shape": "mesh", "src": "m.glb", "part": 1 }"#));
        let o = &sc.objs[1];
        assert!(o.texture.is_empty() && o.normal_map.is_empty() && o.mesh.uvs.is_empty());
        assert_eq!(o.mesh.verts[1], [6.0, 0.0, 0.0]);
        assert!((o.mesh.cols[0][0] - 1.0).abs() < 1e-6 && o.mesh.cols[0][1].abs() < 1e-6);
        // the 3D world colours the corners by the picture instead
        let mut a = crate::gltf::parse(&glb, &|_| None).unwrap();
        crate::gltf::bake_textures(&mut a, &|_| None);
        let c = a.meshes[0][0].col[0];
        assert!(c[1] > 0.9 && c[0] < 0.05 && c[2] < 0.05, "{:?}", c);
    }

    #[test]
    fn a_planet_hides_the_shapes_behind_it_through_the_depth_buffer() {
        // the planets are drawn before the shapes, without depth: the ball's
        // front goes into the triangles as invisible faces (depth + 4, black)
        // nearer than a box behind the ball, farther than one in front of it
        let mut sc = Scene::new();
        sc.command("camera", &rg_core::json::parse(r#"{ "x": 0, "y": 0, "z": 10, "lookAt": [0, 0, 0] }"#));
        sc.command("planet", &rg_core::json::parse(r#"{ "id": "p", "r": 1, "x": 0, "y": 0, "z": 0 }"#));
        sc.command("add", &rg_core::json::parse(r#"{ "id": "far", "shape": "box", "size": [0.3, 0.3, 0.3], "z": -4 }"#));
        sc.command("add", &rg_core::json::parse(r#"{ "id": "near", "shape": "box", "size": [0.3, 0.3, 0.3], "z": 4 }"#));
        sc.gl = true;
        sc.unified = true;
        let mut out = DrawStream::new();
        sc.render(&mut out, 400.0, 400.0);
        let corners: Vec<&[f32]> = sc.tris.chunks(6).collect();
        let cap: Vec<f32> = corners.iter().filter(|c| c[2] >= 3.5 && c[3] == 0.0 && c[4] == 0.0 && c[5] == 0.0).map(|c| c[2] - 4.0).collect();
        let solid: Vec<f32> = corners.iter().filter(|c| c[2] < 1.5).map(|c| c[2]).collect();
        assert!(cap.len() >= 3 * 5 * 28 * 2, "{}", cap.len());
        let cap_max = cap.iter().cloned().fold(0.0f32, f32::max);
        let cap_min = cap.iter().cloned().fold(1.0f32, f32::min);
        // the boxes' corners: the near one's all in front of the ball, the far one's all behind
        let (near_max, far_min) = (solid.iter().cloned().fold(0.0f32, f32::max), solid.iter().cloned().fold(1.0f32, f32::min));
        assert!(solid.iter().any(|d| *d < cap_min) && solid.iter().any(|d| *d > cap_max), "{} {} {} {}", near_max, far_min, cap_min, cap_max);
        // the caps come before the shapes, so the depth test hides what is behind them
        let first_solid = corners.iter().position(|c| c[2] < 1.5).unwrap();
        let last_cap = corners.iter().rposition(|c| c[2] >= 3.5 && c[3] == 0.0).unwrap();
        // and the see-through ones start after the shapes, not at the caps
        assert!(sc.through_from() / 6 > first_solid, "{} {}", sc.through_from(), first_solid);
        assert!(last_cap < first_solid);
    }

    #[test]
    fn out_of_focus_objects_go_to_levels_of_their_own() {
        let mut sc = Scene::new();
        sc.command("camera", &rg_core::json::parse(r#"{ "x": 0, "y": 0, "z": 10, "lookAt": [0, 0, 0] }"#));
        sc.command("add", &rg_core::json::parse(r##"{ "id": "near", "shape": "box", "size": [1], "color": "#ff0000" }"##));
        sc.command("add", &rg_core::json::parse(r##"{ "id": "mid", "shape": "box", "size": [1], "x": 2, "z": -20, "color": "#00ff00", "blur": 3 }"##));
        sc.command("add", &rg_core::json::parse(r##"{ "id": "mid2", "shape": "box", "size": [1], "x": -2, "z": -22, "color": "#00ff00", "blur": 3.3 }"##));
        sc.command("add", &rg_core::json::parse(r##"{ "id": "far", "shape": "box", "size": [1], "z": -60, "color": "#0000ff", "blur": 8 }"##));
        sc.command("add", &rg_core::json::parse(r##"{ "id": "flame", "shape": "box", "size": [1], "x": 3, "color": "#ffff00", "emissive": true, "opacity": 0.5 }"##));
        sc.gl = true;
        sc.unified = true;
        // a host that cannot blur: everything in the plain triangles, sharp
        let mut out = DrawStream::new();
        sc.render(&mut out, 400.0, 400.0);
        let all = sc.tris.len();
        assert!(sc.btris.is_empty() && sc.blurs.is_empty());
        sc.blur_ok = true;
        let mut out = DrawStream::new();
        sc.render(&mut out, 400.0, 400.0);
        assert_eq!(sc.tris.len() + sc.btris.len(), all);
        // two levels (3 and 3.3 together), the far one first; laid before the flame's triangles
        assert_eq!(sc.blurs.len(), 2 + 2 * 8, "{:?}", sc.blurs);
        assert_eq!(sc.blurs[1], 2.0);
        let at = sc.blurs[0] as usize;
        assert!(at < sc.tris.len() && sc.tris[at + 2] >= 1.5 && sc.tris[..at].chunks(6).all(|c| c[2] <= 1.0));
        let (far, mid) = (&sc.blurs[2..10], &sc.blurs[10..18]);
        assert_eq!((far[0], far[1], mid[0], mid[1]), (0.0, mid[0], far[1], sc.btris.len() as f32));
        // sigma in units: thousandths of a radian times the focal length
        let focal = 200.0 / (sc.fov.to_radians() / 2.0).tan();
        assert!((far[2] as f64 - 0.008 * focal).abs() < 1e-3 && (mid[2] as f64 - 0.00315 * focal).abs() < 1e-3, "{:?}", sc.blurs);
        // laid nearer than its own nearest corner, farther than the sharp box
        let nearest = |t: &[f32]| t.chunks(6).fold(f32::MAX, |m, c| m.min(c[2]));
        assert!(mid[3] < nearest(&sc.btris[mid[0] as usize..]) && far[3] < nearest(&sc.btris[..far[1] as usize]) && mid[3] < far[3]);
        let sharp = sc.tris[..at].chunks(6).filter(|c| c[3] > 0.5 && c[4] < 0.2).fold(0.0f32, |m, c| m.max(c[2]));
        assert!(sharp > 0.0 && sharp < mid[3], "{} {}", sharp, mid[3]);
        // the box on the screen holds the level's corners
        assert!(mid[4] < 200.0 && mid[6] > 200.0 && mid[4] < mid[6] && mid[5] < mid[7]);
        // the layer says so (h 1)
        assert!(out.nums.chunks(23).any(|h| h[0] == 9.0 && h[4] == 1.0));
        // a blur too small to show stays sharp
        sc.command("set", &rg_core::json::parse(r#"{ "id": "far", "blur": 0.05 }"#));
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert_eq!(sc.blurs[1], 1.0);
    }

    #[test]
    fn a_smooth_mesh_goes_to_the_per_pixel_light_on_an_all_gl_host() {
        let mut sc = Scene::new();
        sc.command("camera", &rg_core::json::parse(r#"{ "x": 0, "y": 0, "z": 10, "lookAt": [0, 0, 0] }"#));
        sc.command("light", &rg_core::json::parse(r#"{ "id": "amb", "type": "ambient", "intensity": 0.2 }"#));
        sc.command("light", &rg_core::json::parse(r#"{ "id": "sun", "type": "directional", "x": 1, "y": 0, "z": 1, "intensity": 0.9 }"#));
        sc.command("add", &rg_core::json::parse(r##"{ "id": "ridge", "shape": "mesh", "color": "#ff8000", "smooth": true, "shiny": 0.5,
            "verts": [-1,0,0, 0,-1,1, 0,1,1, 1,0,0], "tris": [0,1,2, 2,1,3] }"##));
        sc.gl = true;
        sc.unified = true;
        let mut out = DrawStream::new();
        sc.render(&mut out, 400.0, 400.0);
        // two triangles, 18 floats a corner, none in the plain triangles
        assert_eq!(sc.ptris.len(), 2 * 3 * 18);
        assert!(sc.tris.is_empty());
        let c = &sc.ptris[..18];
        // the face's own colour, the ambient as the rest, a unit normal and eye, shiny
        assert!((c[3] - 1.0).abs() < 1e-3 && (c[4] - 0.502).abs() < 0.01 && c[5].abs() < 1e-3, "{:?}", c);
        let amb = sc.rest_light([0.0, 0.0, 1.0], [0.0; 3]);
        assert!((c[6] as f64 - amb[0]).abs() < 1e-3 && c[6] == c[7] && c[7] == c[8], "{:?} {:?}", c, amb);
        assert!(((c[9] * c[9] + c[10] * c[10] + c[11] * c[11]) - 1.0).abs() < 1e-3);
        assert!((c[15] - 0.5).abs() < 1e-6);
        // one directional light (way, intensity, colour, glint) and the fog colour
        assert_eq!(sc.plights.len(), 12);
        assert!((sc.plights[3] - 0.9).abs() < 1e-6 && (sc.plights[7] - 0.9).abs() < 1e-6);
        // the layer is there although the plain triangles are empty (w 1)
        assert!(out.nums.chunks(23).any(|h| h[0] == 9.0 && h[3] == 1.0));
        // a host that is not all GL keeps the corners' light
        sc.unified = false;
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert!(sc.ptris.is_empty() && sc.tris.len() == 36);
    }

    /// (cargo test -p rg_engine --release gallery_cost -- --ignored --nocapture,
    /// RG_ROCKS = a folder of baked rocks: Solar Pilot's rocks/) What one VR frame
    /// of hooked, turning rocks costs the CPU: both eyes, and the bytes handed to GL.
    #[test]
    #[ignore]
    fn gallery_cost() {
        let dir = std::env::var("RG_ROCKS").unwrap_or_else(|_| "../../../SolarPilot/rocks".into());
        let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "rgm")).collect();
        files.sort();
        let mut sc = Scene::new();
        sc.gl = true;
        sc.mesh_ok = true;
        sc.mesh_gpu = std::env::var("RG_GPU").is_ok();
        sc.set_shader("rock", "rock#1");
        sc.command("light", &rg_core::json::parse(r#"{ "id": "amb", "type": "ambient", "intensity": 0.1 }"#));
        sc.command("light", &rg_core::json::parse(r#"{ "id": "sun", "type": "directional", "x": 1, "y": 0.3, "z": 0.5, "intensity": 1 }"#));
        let mut n = 0;
        for f in files.iter().take(6) {
            sc.mesh_bytes = Some(std::fs::read(f).unwrap());
            let x = -3.0 + n as f64 * 1.2;
            sc.command("add", &rg_core::json::parse(&format!(r#"{{ "id": "r{}", "shape": "mesh", "src": "x.rgm", "smooth": true, "x": {}, "y": 0, "z": -4, "scale": 0.5, "material": {{ "shader": "rock", "u": {{ "seed": 1 }} }} }}"#, n, x)));
            n += 1;
        }
        let faces: usize = sc.objs.iter().map(|o| o.mesh.faces.len()).sum();
        let eye = |dx: f64| crate::xr::Eye { pos: [dx, 0.0, 0.0], r: [1.0, 0.0, 0.0], u: [0.0, 1.0, 0.0], f: [0.0, 0.0, -1.0], tan: [1.0, 1.0, 1.0, 1.0] };
        let frames = 20;
        let t0 = std::time::Instant::now();
        let mut bytes = 0;
        let mut seen = std::collections::HashSet::new();
        for k in 0..frames {
            for i in 0..n {
                sc.command("set", &rg_core::json::parse(&format!(r#"{{ "id": "r{}", "ry": {} }}"#, i, k as f64 * std::env::var("RG_TURN").map(|v| v.parse().unwrap_or(0.01)).unwrap_or(0.01))));
            }
            for dx in [-0.032, 0.032] {
                sc.render_eye(eye(dx));
                bytes += sc.mtris.len() * 4 + sc.tris.len() * 4;
                // (kept meshes: sent when their version is new)
                for m in sc.mgpu.iter() {
                    if seen.insert((m.2, m.3)) {
                        bytes += m.4.len() * 4;
                    }
                }
            }
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0 / frames as f64;
        println!("gallery: {} rocks, {} faces: {:.2} ms a frame (both eyes), {:.2} MB to GL a frame", n, faces, ms, bytes as f64 / frames as f64 / 1e6);
    }

    #[test]
    fn a_puff_on_gl_is_one_soft_disc_with_the_rings_light() {
        let mut sc = Scene::new();
        sc.command("camera", &rg_core::json::parse(r#"{ "x": 0, "y": 0, "z": 10, "lookAt": [0, 0, 0] }"#));
        sc.command("add", &rg_core::json::parse(r##"{ "id": "smoke", "shape": "puffs", "color": "#ffffff" }"##));
        sc.command("set", &rg_core::json::parse(r#"{ "id": "smoke", "puffs": [0, 0, 0, 2, 0.5, 1] }"#));
        sc.gl = true;
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        let t = &sc.tris;
        // (area and light of a triangle list: light = the colour's red summed over its pixels)
        let sums = |t: &[f32]| {
            let (mut area, mut light) = (0.0f64, 0.0f64);
            for c in t.chunks_exact(18) {
                let a = (((c[6] - c[0]) * (c[13] - c[1]) - (c[12] - c[0]) * (c[7] - c[1])) as f64 / 2.0).abs();
                area += a;
                light += a * (c[3] + c[9] + c[15]) as f64 / 3.0;
            }
            (area, light)
        };
        let (area, light) = sums(t);
        // the rings the painter draws for it: four discs, each its alpha share
        // (its radius on the screen: the rim's farthest corner from the middle of 400 x 400)
        let pr = t.chunks_exact(6).fold(0.0f64, |m, c| m.max((((c[0] - 200.0).powi(2) + (c[1] - 200.0).powi(2)) as f64).sqrt()));
        assert!(pr > 10.0, "{}", pr);
        let rings_area: f64 = PUFF_RINGS.iter().map(|(k, _)| std::f64::consts::PI * (pr * k).powi(2)).sum();
        let rings_light: f64 = PUFF_RINGS.iter().map(|(k, a)| std::f64::consts::PI * (pr * k).powi(2) * a * 0.5).sum();
        let disc = std::f64::consts::PI * pr * pr;
        assert!(area < disc * 1.01 && area > disc * 0.9, "{} {}", area, disc);
        assert!(area < rings_area * 0.55, "{} {}", area, rings_area);
        assert!((light / rings_light - 1.0).abs() < 0.08, "{} {}", light, rings_light);
        // brightest in the middle, nothing at the rim
        let peak = t.chunks_exact(6).fold(0.0f32, |m, c| m.max(c[3]));
        assert!((peak - 0.61).abs() < 0.01, "{}", peak);
        assert!(t.chunks_exact(6).any(|c| c[3] == 0.0));
    }

    #[test]
    fn a_see_through_object_is_added_last_in_gl_and_blended_by_the_painter() {
        let mut sc = Scene::new();
        sc.command("camera", &rg_core::json::parse(r#"{ "x": 0, "y": 0, "z": 10, "lookAt": [0, 0, 0] }"#));
        sc.command("add", &rg_core::json::parse(r##"{ "id": "flame", "shape": "box", "size": [1], "z": 1, "color": "#4060ff", "emissive": true, "opacity": 0.5 }"##));
        sc.command("add", &rg_core::json::parse(r##"{ "id": "hull", "shape": "box", "size": [2], "color": "#ffffff", "emissive": true }"##));
        // (through render: the GL form when the host draws depth-tested triangles)
        sc.gl = true;
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        let t = &sc.tris;
        assert!(t.len() > 36);
        // the solid hull first (depth 0..1), then the flame (2..3) at half its colour
        let first_glow = (0..t.len() / 6).find(|i| t[i * 6 + 2] >= 2.0).unwrap();
        assert!((first_glow..t.len() / 6).all(|i| t[i * 6 + 2] >= 2.0 && t[i * 6 + 2] <= 3.0));
        assert!((0..first_glow).all(|i| t[i * 6 + 2] <= 1.0 && t[i * 6 + 3] > 0.99));
        assert!((t[first_glow * 6 + 5] - 0.5).abs() < 0.01, "{}", t[first_glow * 6 + 5]);
        // the painter: the flame as a path with opacity 0.5
        sc.gl = false;
        let mut out = DrawStream::new();
        sc.render(&mut out, 400.0, 400.0);
        assert!(out.nums.windows(9).any(|w| w[0] == 6.0 && w[8] == 0.5), "no see-through path");
        // opacity 0: not drawn
        sc.command("set", &rg_core::json::parse(r#"{ "id": "flame", "opacity": 0 }"#));
        sc.gl = true;
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert!(sc.tris.chunks(6).all(|c| c[2] <= 1.0));
    }

    #[test]
    fn dust_breaks_up_into_turning_lumps() {
        let mut sc = Scene::new();
        sc.command("add", &rg_core::json::parse(r##"{ "id": "d", "shape": "dust", "color": "#806040" }"##));
        sc.command("camera", &rg_core::json::parse(r#"{ "x": 0, "y": 0, "z": 10, "lookAt": [0, 0, 0] }"#));
        // the lumps' rings in view space, straight from dust_rings
        let centres = |age: f64| -> Vec<(f64, f64)> {
            dust_rings([0.0, 0.0, 10.0], &[0.0, 0.0, 0.0, 1.0, 0.8, 1.0, 0.3, age], 400.0, 400.0, 400.0, 0.1).iter().map(|(pts, _)| {
                let n = (pts.len() / 2) as f64;
                let (mut x, mut y) = (0.0, 0.0);
                for p in pts.chunks_exact(2) { x += p[0]; y += p[1]; }
                (x / n, y / n)
            }).collect()
        };
        let young = centres(0.0);
        let old = centres(1.0);
        // five lumps of two rings each
        assert_eq!(young.len(), 10);
        // older: the lumps lie farther from the centre (it breaks up)
        let spread = |v: &Vec<(f64, f64)>| v.iter().map(|p| ((p.0 - 200.0).powi(2) + (p.1 - 200.0).powi(2)).sqrt()).sum::<f64>();
        assert!(spread(&old) > spread(&young) * 1.5, "{} {}", spread(&old), spread(&young));
        // painted as see-through paths
        sc.command("set", &rg_core::json::parse(r#"{ "id": "d", "puffs": [0, 0, 0, 1, 0.8, 1, 0.3, 0.5] }"#));
        let mut out = DrawStream::new();
        sc.render(&mut out, 400.0, 400.0);
        let n = out.nums.windows(9).filter(|w| w[0] == 6.0 && w[8] > 0.0 && w[8] < 1.0).count();
        assert_eq!(n, 10);
    }

    #[test]
    fn a_mesh_comes_from_a_baked_file_with_its_coarser_parts() {
        // two parts: a tetrahedron (4 corners, 4 triangles) and one triangle
        let mut f: Vec<u8> = b"RGM1".to_vec();
        f.extend_from_slice(&2u32.to_le_bytes());
        let part = |f: &mut Vec<u8>, v: &[[f32; 3]], t: &[[u16; 3]], c: [u8; 3]| {
            f.extend_from_slice(&(v.len() as u32).to_le_bytes());
            f.extend_from_slice(&(t.len() as u32).to_le_bytes());
            for p in v { for x in p { f.extend_from_slice(&x.to_le_bytes()); } }
            for p in t { for x in p { f.extend_from_slice(&x.to_le_bytes()); } }
            for _ in t { f.extend_from_slice(&c); }
        };
        part(&mut f, &[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], &[[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]], [255, 0, 0]);
        part(&mut f, &[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], &[[0, 1, 2]], [0, 255, 0]);
        let ms = mesh_file(&f);
        assert_eq!(ms.len(), 2);
        assert_eq!((ms[0].verts.len(), ms[0].faces.len(), ms[1].faces.len()), (4, 4, 1));
        assert_eq!(ms[0].face_paint(0, [0.5; 3], false).0, [1.0, 0.0, 0.0]);
        // cut short: only the whole first part
        assert_eq!(mesh_file(&f[..f.len() - 2]).len(), 1);
        assert!(mesh_file(b"nope").is_empty());
        // in the scene: part 0 is the object, part 1 its coarser form
        let mut sc = Scene::new();
        sc.mesh_bytes = Some(f);
        sc.command("add", &rg_core::json::parse(r#"{ "id": "r", "shape": "mesh", "src": "r.rgm", "lod": [{ "px": 50, "part": 1 }] }"#));
        let o = sc.objs.iter().find(|o| o.id == "r").unwrap();
        assert_eq!(o.mesh.faces.len(), 4);
        assert_eq!(o.forms.len(), 2);
        assert_eq!(o.forms[1].faces.len(), 1);
        assert!(sc.mesh_bytes.is_none());
    }

    #[test]
    fn a_smooth_mesh_keeps_its_corners_until_it_turns_or_the_light_does() {
        let mut sc = Scene::new();
        sc.command("camera", &rg_core::json::parse(r#"{ "x": 0, "y": 0, "z": 10, "lookAt": [0, 0, 0] }"#));
        sc.command("light", &rg_core::json::parse(r#"{ "id": "sun", "type": "directional", "x": 1, "y": 0, "z": 1, "intensity": 1 }"#));
        sc.command("add", &rg_core::json::parse(r##"{ "id": "ridge", "shape": "mesh", "color": "#ffffff", "smooth": true,
            "verts": [-1,0,0, 0,-1,1, 0,1,1, 1,0,0], "tris": [0,1,2, 2,1,3] }"##));
        sc.gl = true;
        let cols = |sc: &mut Scene| -> Vec<f32> {
            sc.render(&mut DrawStream::new(), 400.0, 400.0);
            let n = sc.tris.len();
            (0..6).map(|i| sc.tris[n - 36 + i * 6 + 3]).collect()
        };
        let first = cols(&mut sc);
        // moved: the same light on the corners
        sc.command("set", &rg_core::json::parse(r#"{ "id": "ridge", "x": 0.5 }"#));
        assert_eq!(cols(&mut sc), first);
        // turned, a new light, a new colour: each changes them
        sc.command("set", &rg_core::json::parse(r#"{ "id": "ridge", "ry": 0.6 }"#));
        let turned = cols(&mut sc);
        assert!(turned != first, "{:?}", turned);
        sc.command("light", &rg_core::json::parse(r#"{ "id": "sun", "type": "directional", "x": -1, "y": 0, "z": 1, "intensity": 1 }"#));
        let relit = cols(&mut sc);
        assert!(relit != turned, "{:?}", relit);
        sc.command("set", &rg_core::json::parse(r##"{ "id": "ridge", "color": "#804020" }"##));
        assert!(cols(&mut sc) != relit);
    }

    #[test]
    fn a_baked_mesh_with_horizons_shadows_itself() {
        // a tetrahedron round the middle; the sun from +x. With every horizon at the
        // top (255) no sun reaches a corner, with every one at the bottom (0) all of it
        let file = |hz: Option<u8>| -> Vec<u8> {
            let mut f: Vec<u8> = if hz.is_some() { b"RGM2".to_vec() } else { b"RGM1".to_vec() };
            f.extend_from_slice(&1u32.to_le_bytes());
            let v: [[f32; 3]; 4] = [[1.0, 1.0, 1.0], [1.0, -1.0, -1.0], [-1.0, 1.0, -1.0], [-1.0, -1.0, 1.0]];
            let t: [[u16; 3]; 4] = [[0, 1, 2], [0, 3, 1], [0, 2, 3], [1, 3, 2]];
            f.extend_from_slice(&4u32.to_le_bytes());
            f.extend_from_slice(&4u32.to_le_bytes());
            for p in v.iter() { for x in p { f.extend_from_slice(&x.to_le_bytes()); } }
            for p in t.iter() { for x in p { f.extend_from_slice(&x.to_le_bytes()); } }
            for _ in t.iter() { f.extend_from_slice(&[255, 255, 255]); }
            if let Some(h) = hz { for _ in 0..4 * 16 { f.push(h); } }
            f
        };
        assert_eq!(mesh_file(&file(Some(9)))[0].horizon.len(), 4);
        assert!(mesh_file(&file(None))[0].horizon.is_empty());
        // cut short inside the horizons: no part
        let whole = file(Some(9));
        assert!(mesh_file(&whole[..whole.len() - 1]).is_empty());
        let light = |hz: Option<u8>, unified: bool| -> f32 {
            let mut sc = Scene::new();
            sc.command("camera", &rg_core::json::parse(r#"{ "x": 6, "y": 0, "z": 6, "lookAt": [0, 0, 0] }"#));
            sc.command("light", &rg_core::json::parse(r#"{ "id": "amb", "type": "ambient", "intensity": 0.2 }"#));
            sc.command("light", &rg_core::json::parse(r#"{ "id": "sun", "type": "directional", "x": 1, "y": 0, "z": 0, "intensity": 1 }"#));
            sc.mesh_bytes = Some(file(hz));
            sc.command("add", &rg_core::json::parse(r##"{ "id": "r", "shape": "mesh", "src": "r.rgm", "smooth": true, "ry": 0.3 }"##));
            sc.gl = true;
            sc.unified = unified;
            sc.render(&mut DrawStream::new(), 400.0, 400.0);
            assert!(unified && hz.is_none() || !sc.tris.is_empty());
            (0..sc.tris.len() / 6).map(|i| sc.tris[i * 6 + 3]).fold(0.0, f32::max)
        };
        let (plain, open, shut) = (light(None, false), light(Some(0), false), light(Some(255), false));
        assert!(plain > 0.5, "{}", plain);
        assert!((open - plain).abs() < 1e-6, "{} {}", open, plain);
        // (what is left is the light that is not the sun)
        assert!(shut < open - 0.3, "{} {}", shut, open);
        // an all-GL host lights it at the corners too (its per-pixel light knows no shadow)
        assert!((light(Some(255), true) - shut).abs() < 1e-6);
        // the horizon's edge: the sun 30° up in direction 0 (east)
        let (up, yv, xv) = ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]);
        let east = norm(cross(yv, up));
        let l = norm(add(mul(east, 30f64.to_radians().cos()), mul(up, 30f64.to_radians().sin())));
        let at = |deg: f64| [((deg / 180.0 + 0.5) * 255.0).round() as u8; 16];
        assert!(horizon_light(&at(10.0), up, yv, xv, l) > 0.99);
        assert!(horizon_light(&at(50.0), up, yv, xv, l) < 0.01);
        let half = horizon_light(&at(30.0), up, yv, xv, l);
        assert!(half > 0.4 && half < 0.6, "{}", half);
    }

    #[test]
    fn splats_play_a_baked_run_as_one_liquid_command() {
        // 50 particles in a row along file x, 0.1 apart (10 i16 steps of 0.01), still
        let f = crate::splats::test_file(50, 2, 1.0, |_, i| ([(i as i16 - 25) * 10, 0, 0], [0; 3], 200));
        let mut sc = Scene::new();
        sc.command("camera", &rg_core::json::parse(r#"{ "x": 0, "y": 0, "z": 10, "lookAt": [0, 0, 0] }"#));
        sc.splat_bytes = Some(f.clone());
        // the file's x along world y
        sc.command("add", &rg_core::json::parse(r#"{ "id": "s", "shape": "splats", "src": "x.rgps", "axes": [[0, 1, 0], [1, 0, 0], [0, 0, 1]], "scale": 1 }"#));
        sc.splats_ok = true;
        let mut out = DrawStream::new();
        sc.render(&mut out, 400.0, 400.0);
        // one kind 10 command: 5 palette colours, light, 50 splats in a column
        let k = out.nums.iter().position(|v| *v == 10.0).expect("kind 10");
        let ex = &out.nums[k + 23..];
        assert_eq!(ex[0], 5.0);
        let at = 1 + 5 * 3;
        assert_eq!(ex[at + 3], 50.0);
        let pts = &ex[at + 4..at + 4 + 200];
        assert!(pts.chunks(4).all(|p| (p[0] - 200.0).abs() < 0.01 && (p[3] - 200.0 / 255.0).abs() < 1e-3));
        let ys: Vec<f32> = pts.chunks(4).map(|p| p[1]).collect();
        assert!(ys[0] > ys[49], "file x runs up the screen");
        assert_eq!(out.nums[k + 10], 0.0, "liquid by default");
        // look "gas": its density in header slot 10, cheaper res in slot 9
        sc.command("set", &rg_core::json::parse(r#"{ "id": "s", "look": "gas", "density": 2, "res": 0.35 }"#));
        let mut out = DrawStream::new();
        sc.render(&mut out, 400.0, 400.0);
        let k = out.nums.iter().position(|v| *v == 10.0).expect("kind 10");
        assert_eq!(out.nums[k + 10], 2.0);
        assert!((out.nums[k + 9] - 0.35).abs() < 1e-6);
        // a host without splats: added squares
        sc.splats_ok = false;
        let mut out = DrawStream::new();
        sc.render(&mut out, 400.0, 400.0);
        assert!(!out.nums.contains(&10.0) || out.nums.windows(23).all(|w| w[0] != 10.0 || w[17] != 0.0));
        assert!(out.count > 0);
    }

    #[test]
    fn splats_with_a_game_shader_name_its_key_uniforms_and_time() {
        let f = crate::splats::test_file(20, 2, 1.0, |_, i| ([(i as i16 - 10) * 10, 0, 0], [0; 3], 200));
        let mut sc = Scene::new();
        sc.command("camera", &rg_core::json::parse(r#"{ "x": 0, "y": 0, "z": 10, "lookAt": [0, 0, 0] }"#));
        sc.splat_bytes = Some(f);
        sc.command("add", &rg_core::json::parse(r#"{ "id": "s", "shape": "splats", "src": "x.rgps", "time": 0.25,
            "material": { "shader": "magma", "u": { "heat": 0.8, "tint": [1, 0.5, 0.25], "bad name": 1, "s": "x" } } }"#));
        sc.splats_ok = true;
        // not registered yet: the engine's own look
        let mut out = DrawStream::new();
        sc.render(&mut out, 400.0, 400.0);
        let k = out.nums.iter().position(|v| *v == 10.0).expect("kind 10");
        assert_eq!(out.nums[k + 18], -1.0);
        sc.set_shader("magma", "magma#abc");
        let mut out = DrawStream::new();
        sc.render(&mut out, 400.0, 400.0);
        let k = out.nums.iter().position(|v| *v == 10.0).expect("kind 10");
        assert_eq!(out.strings[out.nums[k + 18] as usize], "magma#abc");
        assert_eq!(out.strings[out.nums[k + 19] as usize], "heat=0.8;tint=1,0.5,0.25");
        assert!((out.nums[k + 11] - 0.25).abs() < 1e-6);
        // gas keeps the engine's look
        sc.command("set", &rg_core::json::parse(r#"{ "id": "s", "look": "gas" }"#));
        let mut out = DrawStream::new();
        sc.render(&mut out, 400.0, 400.0);
        let k = out.nums.iter().position(|v| *v == 10.0).expect("kind 10");
        assert_eq!(out.nums[k + 18], -1.0);
    }

    #[test]
    fn a_planet_with_a_game_surface_shader_names_it_in_its_sphere_commands() {
        let mut sc = Scene::new();
        sc.textures = true;
        sc.command("camera", &rg_core::json::parse(r#"{ "x": 0, "y": 0, "z": 4, "lookAt": [0, 0, 0] }"#));
        sc.command("planet", &rg_core::json::parse(r#"{ "id": "m", "r": 1, "regions": [], "texture": "img/m.jpg", "flowTime": 4100.5,
            "material": { "shader": "lava", "u": { "glow": 2, "tint": [0.3, 0.2, 0.2] } } }"#));
        let sphere = |out: &DrawStream| {
            let mut i = 0;
            while out.nums[i] != 8.0 {
                i += crate::draw::HEADER + out.nums[i + 22] as usize;
            }
            i
        };
        // not registered: the engine's look (slot 9 is 0)
        let mut out = DrawStream::new();
        sc.render(&mut out, 400.0, 400.0);
        assert_eq!(out.nums[sphere(&out) + 9], 0.0);
        sc.set_shader("lava", "lava#abc");
        let mut out = DrawStream::new();
        sc.render(&mut out, 400.0, 400.0);
        let k = sphere(&out);
        assert_eq!(out.strings[out.nums[k + 9] as usize - 1], "lava#abc");
        assert_eq!(out.strings[out.nums[k + 10] as usize - 1], "glow=2;tint=0.3,0.2,0.2");
        assert!((out.nums[k + 11] - 4.5).abs() < 1e-3, "{}", out.nums[k + 11]);
    }

    #[test]
    fn a_glowing_burst_is_sprites_where_the_host_draws_splats() {
        let mut sc = Scene::new();
        sc.command("camera", &rg_core::json::parse(r#"{ "x": 0, "y": 0, "z": 10, "lookAt": [0, 0, 0] }"#));
        sc.command("add", &rg_core::json::parse(r#"{ "id": "b", "shape": "burst", "count": 200, "speed": 1, "life": [3, 3], "look": "glow",
            "material": { "shader": "spark", "u": { "hot": 2 } } }"#));
        sc.command("set", &rg_core::json::parse(r#"{ "id": "b", "time": 1 }"#));
        sc.set_shader("spark", "spark#abc");
        // no GPU splats: the squares as before
        let mut out = DrawStream::new();
        sc.render(&mut out, 400.0, 400.0);
        assert!(!out.nums.is_empty() && out.nums[0] != 10.0);
        sc.splats_ok = true;
        let mut out = DrawStream::new();
        sc.render(&mut out, 400.0, 400.0);
        assert_eq!(out.count, 1);
        assert_eq!(out.nums[0], 10.0);
        assert_eq!(out.nums[12], 1.0);
        assert_eq!(out.strings[out.nums[18] as usize], "spark#abc");
        assert_eq!(out.strings[out.nums[19] as usize], "hot=2");
        assert!((out.nums[11] - 1.0).abs() < 1e-6);
        // 32 palette colours, the light, then 200 sprites of 4 numbers
        let e = crate::draw::HEADER;
        assert_eq!(out.nums[e], 32.0);
        assert_eq!(out.nums[e + 1 + 32 * 3 + 3], 200.0);
    }

    #[test]
    fn a_burst_draws_a_path_a_colour_and_hides_behind_planets() {
        let mut sc = Scene::new();
        sc.command("camera", &rg_core::json::parse(r#"{ "x": 0, "y": 0, "z": 10, "lookAt": [0, 0, 0] }"#));
        sc.command("add", &rg_core::json::parse(r##"{ "id": "b", "shape": "burst", "count": 3000, "speed": [1, 2], "life": [3, 3],
            "size": 0.02, "palette": ["#ffffff", "#ff8000"] }"##));
        sc.command("set", &rg_core::json::parse(r#"{ "id": "b", "time": 1 }"#));
        let mut out = DrawStream::new();
        sc.render(&mut out, 400.0, 400.0);
        // 3000 squares in a handful of paths (one a colour)
        assert!(out.count > 0 && out.count < 40, "{} commands", out.count);
        let mut gl = Scene::new();
        gl.gl = true;
        gl.command("camera", &rg_core::json::parse(r#"{ "x": 0, "y": 0, "z": 10, "lookAt": [0, 0, 0] }"#));
        gl.command("add", &rg_core::json::parse(r##"{ "id": "b", "shape": "burst", "count": 100, "speed": 1, "life": [3, 3] }"##));
        gl.command("set", &rg_core::json::parse(r#"{ "id": "b", "time": 1 }"#));
        gl.render(&mut DrawStream::new(), 400.0, 400.0);
        // see-through quads (two triangles each), depth 2..3
        assert_eq!(gl.tris.len(), 100 * 6 * 6);
        assert!(gl.tris.chunks(6).all(|c| c[2] >= 2.0 && c[2] <= 3.0));
        // streaks: kites along the motion, the tail corner dark (it fades out there)
        let mut st = Scene::new();
        st.gl = true;
        st.command("camera", &rg_core::json::parse(r#"{ "x": 0, "y": 0, "z": 10, "lookAt": [0, 0, 0] }"#));
        st.command("add", &rg_core::json::parse(r##"{ "id": "b", "shape": "burst", "count": 50, "speed": 2, "dir": [1, 0, 0], "spread": 0.1,
            "life": [3, 3], "streak": 0.5, "palette": ["#ffffff"] }"##));
        st.command("set", &rg_core::json::parse(r#"{ "id": "b", "time": 1 }"#));
        st.render(&mut DrawStream::new(), 400.0, 400.0);
        assert_eq!(st.tris.len(), 50 * 6 * 6);
        let dark = st.tris.chunks(6).filter(|c| c[3] == 0.0 && c[4] == 0.0 && c[5] == 0.0).count();
        assert_eq!(dark, 50 * 2, "each streak's tail corner twice (two triangles)");
        // a planet between the eye and the burst hides it
        assert!(hidden([0.0, 0.0, 10.0], &[([0.0, 0.0, 5.0], 1.0)]));
        assert!(!hidden([3.0, 0.0, 10.0], &[([0.0, 0.0, 5.0], 1.0)]));
        assert!(!hidden([0.0, 0.0, 3.0], &[([0.0, 0.0, 5.0], 1.0)]));
    }

    #[test]
    fn puffs_are_soft_rings_facing_the_eye_set_in_one_call() {
        let mut sc = Scene::new();
        sc.command("camera", &rg_core::json::parse(r#"{ "x": 0, "y": 0, "z": 10, "lookAt": [0, 0, 0] }"#));
        sc.command("add", &rg_core::json::parse(r##"{ "id": "smoke", "shape": "puffs", "color": "#ffffff" }"##));
        // two puffs: a big one in the middle, a tiny far one; one behind the eye
        sc.command("set", &rg_core::json::parse(r#"{ "id": "smoke", "puffs": [0, 0, 0, 1, 0.8, 1, 0, 0, -400, 0.5, 0.8, 1, 0, 0, 20, 1, 0.8, 1] }"#));
        let mut out = DrawStream::new();
        sc.render(&mut out, 400.0, 400.0);
        // the painter: see-through paths, the big puff as four rings of
        // different alpha (never merged), the tiny one as one ring
        let alphas: Vec<f32> = out.nums.windows(9).filter(|w| w[0] == 6.0 && w[8] > 0.0 && w[8] < 1.0).map(|w| w[8]).collect();
        assert_eq!(alphas.len(), 5, "{:?}", alphas);
        // GL: see-through triangles only (depth 2..3)
        sc.gl = true;
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert!(!sc.tris.is_empty() && sc.tris.chunks(6).all(|c| c[2] >= 2.0 && c[2] <= 3.0));
        // an empty list hides them
        sc.command("set", &rg_core::json::parse(r#"{ "id": "smoke", "puffs": [] }"#));
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert!(sc.tris.is_empty());
    }

    #[test]
    fn a_small_ship_close_to_the_eye_gets_the_whole_depth_range() {
        // Solar Pilot: parts 0.04 units big at 0.1-0.3 from the eye were all
        // closer than the old fixed near depth (0.2), so all at depth 0
        let mut sc = Scene::new();
        sc.command("camera", &rg_core::json::parse(r#"{ "x": 0, "y": 0, "z": 0.15, "lookAt": [0, 0, 0] }"#));
        sc.command("add", &rg_core::json::parse(r##"{ "id": "front", "shape": "box", "size": [0.01], "z": 0.02, "color": "#ffd040", "emissive": true }"##));
        sc.command("add", &rg_core::json::parse(r##"{ "id": "back", "shape": "box", "size": [0.04], "color": "#ffffff", "emissive": true }"##));
        sc.gl = true;
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        let t = &sc.tris;
        let gold: Vec<f32> = t.chunks(6).filter(|c| c[5] < 0.5).map(|c| c[2]).collect();
        let white: Vec<f32> = t.chunks(6).filter(|c| c[5] > 0.9).map(|c| c[2]).collect();
        assert!(!gold.is_empty() && !white.is_empty());
        let gmax = gold.iter().cloned().fold(0.0f32, f32::max);
        let wmin = white.iter().cloned().fold(1.0f32, f32::min);
        // the front box is nearer than the back box's front face, by many 16-bit steps
        assert!(gmax < wmin, "{} {}", gmax, wmin);
        assert!(wmin - gmax > 50.0 / 65536.0, "{} {}", gmax, wmin);
    }

    #[test]
    fn water_takes_red_first_and_ripples() {
        let mut sc = Scene::new();
        sc.command("scene", &rg_core::json::parse(r##"{ "water": { "surface": 0, "color": "#0d4050", "caustics": 0.8, "time": 1.3 } }"##));
        sc.command("light", &rg_core::json::parse(r##"{ "id": "sun", "type": "directional", "y": 1, "intensity": 1 }"##));
        let w = sc.water.unwrap();
        // far away a white wall is the water's colour; near it is still white-ish
        let far = sc.fogged([1.0; 3], 200.0);
        let near = sc.fogged([1.0; 3], 0.5);
        let level = w.backdrop(0.0, [0.0, 0.0, -1.0]);
        for i in 0..3 { assert!((far[i] - level[i]).abs() < 0.01, "{:?} {:?}", far, level); }
        // the water looks bright up, dark down, and darker and bluer deeper
        let up = w.backdrop(-5.0, [0.0, 1.0, 0.0]);
        let dn = w.backdrop(-5.0, [0.0, -1.0, 0.0]);
        let deep = w.backdrop(-40.0, [0.0, 0.0, -1.0]);
        assert!(up[1] > dn[1] * 2.0, "{:?} {:?}", up, dn);
        // straight down it is well under a third of the level look at the same depth
        let side = w.backdrop(-5.0, [0.0, 0.0, -1.0]);
        assert!(dn[2] < side[2] * 0.3 && dn[2] > side[2] * 0.05, "{:?} {:?}", dn, side);
        assert!(deep[1] < level[1] * 0.2 && deep[2] / deep[1] > level[2] / level[1], "{:?} {:?}", deep, level);
        // the surface from below: straight up through Snell's window it is bright
        // (the sky), at a slant beyond ~49° it mirrors the dark water below
        let through = w.surface_color([0.0, 1.0, 0.0], [0.0, 0.0, -1.0], [0.0, -5.0, 0.0]);
        let mirror = w.surface_color([0.0, 1.0, 0.0], [10.0, 0.0, 0.0], [0.0, -5.0, 0.0]);
        assert!(through[1] > mirror[1] * 3.0, "{:?} {:?}", through, mirror);
        assert!(near[0] > 0.7 && near[2] > 0.9, "{:?}", near);
        // 10 m down a white floor has lost far more red than blue
        let deep = sc.shade([0.0, 1.0, 0.0], [0.3, -10.0, 0.7], [1.0; 3]);
        assert!(deep[0] < deep[2] * 0.15, "{:?}", deep);
        // the caustics vary over the floor, averaging about the plain light
        let (mut lo, mut hi, mut sum) = (f64::MAX, 0.0f64, 0.0);
        let n = 4000;
        for i in 0..n {
            let x = (i % 63) as f64 * 0.137;
            let z = (i / 63) as f64 * 0.211;
            let c = w.caustic(x, -2.0, z);
            lo = lo.min(c); hi = hi.max(c); sum += c;
        }
        assert!(hi > 1.8 && lo < 0.8, "{} {}", lo, hi);
        let mean = sum / n as f64;
        assert!(mean > 0.7 && mean < 1.4, "{}", mean);
        // water: false ends it
        sc.command("scene", &rg_core::json::parse(r##"{ "water": false }"##));
        assert!(sc.water.is_none());
    }
}

#[cfg(test)]
mod fog_tests {
    use super::*;
    use rg_core::json::parse;

    #[test]
    fn the_old_forms_stay_linear() {
        assert_eq!(Fog::from_json(&parse("[10, 50]")), Some(Fog { mode: 1, a: 10.0, b: 50.0, falloff: 0.0 }));
        assert_eq!(Fog::from_json(&parse("100")), Some(Fog { mode: 1, a: 30.0, b: 100.0, falloff: 0.0 }));
        assert_eq!(Fog::from_json(&parse("0")), None);
        let f = Fog::from_json(&parse("[10, 50]")).unwrap();
        assert_eq!(f.amount(30.0, 0.0, 0.0), 0.5);
    }

    #[test]
    fn exp_fog_grows_with_distance_and_exp2_starts_softer() {
        let e = Fog::from_json(&parse(r#"{"type":"exp","density":0.01}"#)).unwrap();
        let e2 = Fog::from_json(&parse(r#"{"type":"exp2","density":0.01}"#)).unwrap();
        assert!((e.amount(100.0, 0.0, 0.0) - (1.0 - (-1.0f64).exp())).abs() < 1e-12);
        assert!(e.amount(50.0, 0.0, 0.0) < e.amount(100.0, 0.0, 0.0));
        assert!(e2.amount(20.0, 0.0, 0.0) < e.amount(20.0, 0.0, 0.0), "exp2 keeps the near clear");
        assert!(e.amount(e.reach(), 0.0, 0.0) > 0.98 && e2.amount(e2.reach(), 0.0, 0.0) > 0.98);
    }

    #[test]
    fn height_fog_thins_upwards() {
        let f = Fog::from_json(&parse(r#"{"type":"exp","density":0.02,"height":0,"falloff":0.05}"#)).unwrap();
        // the same distance along the street and up to a roof
        let low = f.amount(100.0, 2.0, 2.0);
        let high = f.amount(100.0, 2.0, 100.0);
        assert!(high < low * 0.6, "{} {}", low, high);
        // level at the base height: as plain exp
        let plain = Fog { falloff: 0.0, ..f };
        assert!((f.amount(100.0, 0.0, 0.0) - plain.amount(100.0, 0.0, 0.0)).abs() < 1e-9);
    }

    #[test]
    fn the_gpu_gets_the_mode_and_the_thinning() {
        let mut sc = Scene::new();
        sc.command("scene", &parse(r##"{ "fog": { "type": "exp2", "density": 0.03, "height": 5, "falloff": 0.1 }, "fogColor": "#ff0000" }"##));
        sc.command("camera", &parse(r#"{ "x": 0, "y": 0, "z": 10, "lookAt": [0, 0, 0] }"#));
        sc.command("add", &parse(r##"{ "id": "b", "shape": "box", "color": "#ffffff" }"##));
        sc.gl = true;
        sc.mesh_ok = true;
        sc.gpu_ok = true;
        sc.render(&mut DrawStream::new(), 400.0, 400.0);
        assert!(sc.genv.len() > 22, "genv {}", sc.genv.len());
        assert_eq!(&sc.genv[14..17], &[3.0, 0.03, 5.0]);
        assert!((sc.genv[22] - 0.1).abs() < 1e-6);
    }
}

#[cfg(test)]
mod post_tests {
    use super::*;
    use rg_core::json::parse;

    #[test]
    fn no_passes_unless_asked() {
        assert!(Post::default().off());
        assert!(Post::from_json(&parse("false")).off());
        assert!(Post::from_json(&parse("{}")).off());
        assert!(Post::default().extras((0.5, 100.0), None).is_empty());
    }

    #[test]
    fn light_shafts_carry_the_suns_place_on_the_screen() {
        let mut sc = Scene::new();
        sc.command("scene", &parse(r#"{ "post": { "shafts": { "intensity": 0.8, "decay": 0.9 } } }"#));
        sc.command("camera", &parse(r#"{ "x": 0, "y": 0, "z": 0, "lookAt": [0, 0, -1] }"#));
        sc.command("light", &parse(r##"{ "id": "sun", "type": "directional", "x": 0, "y": 0, "z": -1, "color": "#ffffff" }"##));
        let (uv, k, c) = sc.sun_screen(400.0, 200.0).unwrap();
        assert!((uv[0] - 0.5).abs() < 1e-9 && (uv[1] - 0.5).abs() < 1e-9 && k == 1.0 && c == [1.0; 3]);
        let x = sc.post.extras((0.0, 0.0), Some((uv, k, c)));
        assert_eq!(x.len(), 21);
        assert_eq!(x[9], 0.0, "no depth of field");
        assert_eq!(&x[14..17], &[0.8, 0.5, 0.5]);
        // the sun behind the eye: no shafts
        sc.command("light", &parse(r##"{ "id": "sun", "type": "directional", "x": 0, "y": 0, "z": 1 }"##));
        assert!(sc.sun_screen(400.0, 200.0).is_none());
    }

    #[test]
    fn depth_of_field_carries_the_depth_range() {
        let p = Post::from_json(&parse(r#"{ "dof": { "focus": 40, "range": 5, "blur": 10 } }"#));
        assert!(!p.off());
        let x = p.extras((0.5, 900.0), None);
        assert_eq!(x.len(), 14);
        assert_eq!(&x[9..], &[10.0, 40.0, 5.0, 0.5, 900.0]);
        // no depth range yet: the passes without it
        assert_eq!(p.extras((0.0, 0.0), None).len(), 9);
    }

    #[test]
    fn bloom_tonemap_and_vignette_go_to_the_layer_command() {
        let p = Post::from_json(&parse(r#"{ "bloom": { "intensity": 1.2, "threshold": 0.7 }, "tonemap": "aces", "exposure": 1.1, "vignette": 0.45 }"#));
        let x = p.extras((0.5, 100.0), None);
        assert_eq!(x.len(), 9);
        assert_eq!(x[0], 1.0);
        assert!((x[1] - 1.2).abs() < 1e-6 && (x[2] - 0.7).abs() < 1e-6 && x[5] == 1.0 && (x[7] - 0.45).abs() < 1e-6);
        let mut sc = Scene::new();
        sc.command("scene", &parse(r#"{ "post": { "bloom": true } }"#));
        sc.command("camera", &parse(r#"{ "x": 0, "y": 0, "z": 10, "lookAt": [0, 0, 0] }"#));
        sc.command("add", &parse(r##"{ "id": "b", "shape": "box", "color": "#ffffff" }"##));
        sc.gl = true;
        sc.unified = true;
        let mut out = DrawStream::new();
        sc.render(&mut out, 400.0, 400.0);
        // the 3D layer command carries the passes as its extra numbers
        let mut i = 0;
        let mut found = false;
        while i + crate::draw::HEADER <= out.nums.len() {
            let n = out.nums[i + 22] as usize;
            if out.nums[i] == 9.0 && n == 9 && out.nums[i + crate::draw::HEADER] == 1.0 {
                found = true;
            }
            i += crate::draw::HEADER + n;
        }
        assert!(found);
    }
}
