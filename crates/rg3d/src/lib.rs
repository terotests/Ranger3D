// SPDX-License-Identifier: AGPL-3.0-or-later
//! rg3d: the 3D core of RangerGames without the game engine.
//!
//! The modules are the ones the RangerGames engine (rg_engine) drew its 3D
//! layer with, moved here unchanged so that the engine and other hosts
//! (Sliqtly's presentations) share them. Nothing here knows about CErXes,
//! EVG or a game: a host gives JSON commands (`scene3d::Scene3D::command`,
//! `fiber`'s `<scene3d>` tree) and a VFS for files, and gets a
//! `draw::DrawStream` (and `scene.tris` / GPU draws for rg_gl).
//!
//! ```text
//!  host ──JSON commands──► scene3d / fiber / globe / particles …
//!  host ◄──DrawStream, tris, GPU draws── rg_gl (WebGL2 / GLES 3) paints them
//! ```

pub mod burst;
pub mod clouds;
pub mod draw;
pub mod features;
pub mod fiber;
pub mod fluid;
pub mod globe;
pub mod gltf;
pub mod host;
pub mod heights;
pub mod lod;
pub mod motion;
pub mod particles;
pub mod picture;
pub mod rig;
pub mod scene3d;
pub mod splats;
pub mod tree;
pub mod xr;
