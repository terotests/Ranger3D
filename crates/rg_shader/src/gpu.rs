// SPDX-License-Identifier: AGPL-3.0-or-later
//! Meshes drawn on the GPU (`shaders/mesh/gmesh.vs`): what the engine hands a
//! GL host instead of corners it has lit and projected itself (rg_engine
//! scene3d.rs `gdraws`, `genv`; rg_gl meshes.rs). Here because both crates
//! use rg_shader and nothing else in common.
//!
//! A mesh's corners go to the GPU once and stay there while it does not
//! change ([`GMesh`], kept by `id`); each frame (each eye) an object is one
//! [`GDraw`]: where it is, as a matrix from its own units to the world
//! *minus the eye*, worked out in f64 on the CPU, so that a ship millions of
//! units from the origin (Solar Pilot's real scale) is drawn as exactly as
//! one at the origin. The vertex shader lights each corner as scene3d.rs
//! does on the CPU and hands mesh/mesh.fs (a mesh() hook) or mesh/plain.fs
//! the same values the CPU path gives.

use std::rc::Rc;

/// Floats a corner of [`GMesh::data`]: place (3), normal (3), the point the
/// light is worked out at (3: the corner, or a flat face's middle, so that
/// the face is one colour as on the CPU), colour (3), place on the picture
/// (2), the sun reaching it (1: a baked mesh's own shadow), unlit (1: 1 or 0).
/// All in the object's own units.
pub const GSTRIDE: usize = 16;

/// Floats of [`GDraw::env`]-like frame data (`genv`), see `gmesh.vs`; [21]
/// is where GPU particles go in the scene's triangles (a corner); [24..36]
/// the shadow map (scene3d.rs `gpu_env`, 0s without one).
pub const GHEAD: usize = 36;
/// Floats a light in `genv` after the head.
pub const GLIGHT: usize = 20;
/// The lights the vertex shader takes (a scene with more is drawn on the CPU).
pub const GLIGHTS: usize = 8;
/// Floats of `genv`.
pub const GENV: usize = GHEAD + GLIGHT * GLIGHTS;

/// A mesh's corners, three a triangle, kept on the GPU by `id`.
pub struct GMesh {
    pub id: u64,
    pub data: Vec<f32>,
}

/// One object drawn from a [`GMesh`].
#[derive(Clone)]
pub struct GDraw {
    /// the object's own number (the same in both eyes)
    pub obj: u64,
    pub mesh: Rc<GMesh>,
    /// the object's own units to the world minus the eye: three columns, then the place
    pub m: [f32; 12],
    /// normals the same way (three columns, the cofactors of `m`'s 3 × 3: right
    /// for any scale, mirrored too)
    pub n: [f32; 9],
    /// shiny, env, depth bias (the layer's), the water's surface (1: its corners
    /// take the surface seen from below instead of being lit)
    pub mat: [f32; 4],
    /// through a mesh() hook (the game's `key`, "" the engine's own), else plain
    pub hook: bool,
    pub key: String,
    pub uniforms: String,
    /// the picture (`texture`, "" none) and `textureRepeat`
    pub texture: String,
    pub uv: [f32; 2],
    /// the normal map (`normalMap`, "" none) by the same places, and `normalScale`
    pub normal_map: String,
    pub normal_k: f32,
    /// per instance: the colours times `tint`, and the places plus `uvo`'s
    /// u, v; `uvo[2]` 1: the picture by the world's places (`uvMode: "world"`)
    pub tint: [f32; 3],
    pub uvo: [f32; 3],
    /// per instance, `bend` (shaders/lib/bend.glsl): the tail's swing in
    /// lengths, the phase, the waves the body holds, a steady bow; 0s: stiff
    pub bend: [f32; 4],
    /// the mesh along its own x for `bend`: its front and one over its length
    /// (the same for every object of the mesh; 0s when not bent)
    pub span: [f32; 2],
    /// GPU particles (scene3d.rs "particles"): `mesh` is then their random
    /// numbers (`PSTRIDE` each), `m`'s place the object's, and these the
    /// numbers of shaders/particles/particles.vs's `rg_pu`
    pub parts: Option<Rc<[f32; PU]>>,
}

/// Random numbers a GPU particle (particles.vs a_r0, a_r1).
pub const PSTRIDE: usize = 8;
/// Numbers of a particle system's draw (particles.vs `rg_pu`, 10 vec4).
pub const PU: usize = 40;
