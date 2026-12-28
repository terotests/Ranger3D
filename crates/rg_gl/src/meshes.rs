// SPDX-License-Identifier: AGPL-3.0-or-later
//! Meshes drawn through a game's mesh() hook (rg.shader kind "mesh"): the
//! engine projects and lights the corners (rg_engine scene3d.rs `mtris`),
//! this compiles `shaders/mesh/mesh.vs` with the hook's `mesh/mesh.fs` (from
//! rg_shader, the game's file in it) and draws each batch with its uniforms,
//! depth-tested with the scene's other triangles. A hook that does not
//! compile is told in the game's log, and its faces take the engine's own
//! `mesh/mesh.glsl` (the colour worked out at the corners). A batch with a
//! picture (rg.three `texture`) has it bound as `rg_tex`, repeating, with
//! mipmaps; a GPU mesh's normal map (`normalMap`) as `rg_ntex`, its scale in
//! `rg_bump` (0: none).
//!
//! Smooth solid meshes come instead with their corners for the GPU
//! (scene3d.rs `mgpu`): kept here in buffers of their own, sent again only
//! when the engine gives a new version, and turned into each eye's view by
//! `mesh/mesh_gpu.vs` (the back faces culled by GL). A batch or a kept mesh with a
//! picture (rg.three `texture`) has it bound as `rg_tex`, repeating, with
//! mipmaps.
//!
//! Meshes drawn on the GPU (rg_shader gpu.rs, scene3d.rs `gdraws`): each
//! mesh's corners go into a buffer once (let go when the engine lets the
//! mesh go, or no frame has used it for a while), and each object is one
//! draw with its matrix; `shaders/mesh/gmesh.vs` lights and projects the
//! corners, with the hook's mesh.fs or plain.fs after it. Back faces are
//! culled (a double mesh brings its back faces as triangles of their own).
//! GPU particles (scene3d.rs "particles", `GDraw::parts`) are drawn apart
//! (`draw_late`), after the scene's solid triangles and before its see-through
//! ones (`late_at`): their random numbers are the buffer, one instanced quad
//! each through `shaders/particles/particles.vs`, depth tested without
//! writing depth.

use crate::gl;
use rg_shader::gpu::{GDraw, GHEAD, GLIGHT, GLIGHTS, GSTRIDE, PSTRIDE};
use std::collections::HashMap;

/// Floats a corner (scene3d.rs `MSTRIDE`).
pub const STRIDE: usize = 27;

/// Floats a corner kept on the GPU (scene3d.rs `GPU_STRIDE`): place, normal,
/// colour, 16 horizon bytes in four floats' bits, then the place on the picture.
pub const GPU_STRIDE: usize = 15;

/// Floats of a kept mesh's view (scene3d.rs `GPU_VIEW`).
pub const GPU_VIEW: usize = 61;

/// mesh_gpu.vs's uniforms, each 3 floats of the view (the last 4: g_p, g_d, g_sun
/// are set apart), in the view's order.
const GPU_U: [(&str, usize); 18] = [
    ("g_m0", 0), ("g_m1", 3), ("g_m2", 6), ("g_t", 9), ("g_r0", 17), ("g_r1", 20), ("g_r2", 23), ("g_pos", 26), ("g_amb", 29),
    ("g_l0", 36), ("g_c0", 39), ("g_l1", 42), ("g_c1", 45), ("g_l2", 48), ("g_c2", 51), ("g_l3", 54), ("g_c3", 57), ("", 0),
];

/// A mesh with its corners kept on the GPU: scene3d.rs `GpuMesh` (hook key,
/// uniforms, the object's number, the corners' version, corners, triangles, view,
/// the picture's path, "" none).
pub type GpuMesh = (String, String, u64, u64, std::rc::Rc<Vec<f32>>, std::rc::Rc<Vec<u32>>, [f32; GPU_VIEW], String);

/// One kept mesh's buffers.
struct Kept {
    vao: u32,
    vbo: u32,
    ibo: u32,
    version: u64,
    /// the triangles sent: their list (by address) and length
    idx: (usize, usize),
    /// the draw it was last used in
    used: u64,
}

/// Draws a kept mesh is kept unused before its buffers are let go (an object gone).
const KEEP_UNUSED: u64 = 240;

/// The shared uniforms in the order of scene3d.rs `menv`, with their sizes.
const ENV: [(&str, usize); 12] = [
    ("rg_eye", 3), ("rg_time", 1), ("rg_water", 1), ("rg_surface", 1), ("rg_wcolor", 3), ("rg_absorb", 3),
    ("rg_scatter", 1), ("rg_sun", 3), ("rg_suncol", 3), ("rg_sky", 3), ("rg_caustics", 1), ("rg_cscale", 1),
];

struct Prog {
    id: u32,
    xf: i32,
    tex: i32,
    textured: i32,
    env: Vec<i32>,
    u: HashMap<String, i32>,
    /// mesh_gpu.vs's view: GPU_U's, then g_p, g_d, g_sun, g_uvk
    g: Vec<i32>,
}

/// A program for meshes on the GPU: gmesh.vs with a hook's mesh.fs or plain.fs.
struct GProg {
    id: u32,
    xf: i32,
    tex: i32,
    textured: i32,
    env: Vec<i32>,
    u: HashMap<String, i32>,
    /// rg_mat rg_uvk (the object's place and normals are per instance: `INST`)
    obj: [i32; 2],
    /// rg_vr rg_vu rg_vf rg_proj rg_depth rg_fog rg_fogc rg_l rg_nl
    frame: [i32; 9],
    /// multiview: each view's `MV_U` (empty for one view)
    mv: Vec<i32>,
    /// rg_ntex rg_bump: the normal map and its scale
    bump: [i32; 2],
    /// particles.vs: rg_pu rg_at
    parts: [i32; 2],
    /// the sun's shadow (lib/shadow.glsl): rg_shadow rg_shc rg_shl rg_shd
    shadow: [i32; 4],
}

/// A multiview program's uniforms for view v (`name[v]`; the lights `rg_ls[v * 40]`).
const MV_U: [&str; 12] = ["xfs", "rg_vrs", "rg_vus", "rg_vfs", "rg_projs", "rg_depths", "rg_fogs", "rg_fogcs", "rg_ls", "rg_nls", "rg_eyes", "rg_offs"];

/// One eye for [`Meshes::draw_multiview`]: its frame's GPU meshes (scene3d.rs
/// `gdraws`, `genv`, `menv`, placed from `cam`) and its units' transform.
pub struct MvEye<'a> {
    pub gdraws: &'a [GDraw],
    pub genv: &'a [f32],
    pub env: &'a [f32],
    pub cam: [f64; 3],
    pub xf: [f32; 4],
}

/// A mesh's corners on the GPU.
struct GBuf {
    vao: u32,
    vbo: u32,
    count: i32,
    /// the last `draw` that used it
    used: u64,
    /// the engine's mesh: once the engine has let it go (an object removed, a
    /// mesh made anew each frame), so does the GPU
    mesh: std::rc::Weak<rg_shader::gpu::GMesh>,
}

/// Draws a buffer may go unused before it is let go (two a frame in VR: ~5 s).
const KEEP: u64 = 720;

/// One frame's hooked meshes and the programs compiled for them.
#[derive(Default)]
pub struct Meshes {
    tris: Vec<f32>,
    batches: Vec<(String, String, usize, usize, String)>,
    env: Vec<f32>,
    /// by rg_shader key ("" the engine's own hook); None: it did not compile
    progs: HashMap<String, Option<Prog>>,
    vao: u32,
    vbo: u32,
    gpu: Vec<GpuMesh>,
    kept: HashMap<u64, Kept>,
    draws: u64,
    /// floats sent for kept meshes in the last draw (corners that changed)
    pub sent: usize,
    /// pictures set up for meshes (repeat, mipmaps): path and texture
    prepared: HashMap<String, u32>,
    /// the frame's (the eye's) meshes on the GPU and what they share (gpu.rs `GENV`)
    gdraws: Vec<GDraw>,
    genv: Vec<f32>,
    /// by "plain" or "hook:" + rg_shader key; None: it did not compile
    gprogs: HashMap<String, Option<GProg>>,
    gbufs: HashMap<u64, GBuf>,
    /// the frame's instances (`INST` numbers each), one buffer for all draws
    ginst: u32,
    calls_made: u64,
    /// the sun's shadow map: its depth texture, framebuffer, pixels and the
    /// frame it was drawn for (scene3d.rs genv[33])
    shadow_tex: u32,
    shadow_fbo: u32,
    shadow_res: i32,
    shadow_stamp: f32,
}

/// An instance: its place (`GDraw::m`, 12) and normals' matrix (`GDraw::n`, 9),
/// gmesh.vs attributes 6…12.
const INST: usize = 27;

fn compile(vs_path: &str, fs_path: &str) -> Result<u32, String> {
    compile_with(vs_path, fs_path, "")
}

/// The vertex stage of a multiview program: OVR_multiview2 and two views,
/// right after `#version` (`RG_MV` defined in both stages).
pub fn multiview_vs(src: &str) -> String {
    match src.split_once('\n') {
        Some((v, rest)) => format!("{}\n#extension GL_OVR_multiview2 : require\nlayout(num_views = 2) in;\n{}", v, rest),
        None => src.to_string(),
    }
}

/// `defs`: rg_shader defines ("RG_MV;RG_SHADOW"); RG_MV makes it multiview.
fn compile_with(vs_path: &str, fs_path: &str, defs: &str) -> Result<u32, String> {
    let mv = defs.split(';').any(|d| d == "RG_MV");
    let mut vs = rg_shader::stage(vs_path, defs)?;
    let fs = rg_shader::stage(fs_path, defs)?;
    if mv {
        vs.src = multiview_vs(&vs.src);
    }
    let p = gl::create_program();
    for (kind, src, path) in [(gl::VERTEX_SHADER, &vs.src, vs_path), (gl::FRAGMENT_SHADER, &fs.src, fs_path)] {
        let s = gl::create_shader(kind);
        gl::shader_source(s, src);
        gl::compile_shader(s);
        if !gl::shader_ok(s) {
            let log = gl::shader_log(s);
            return Err(if log.is_empty() { format!("{}: does not compile", path) } else { rg_shader::explain(path, "", &log) });
        }
        gl::attach_shader(p, s);
    }
    gl::link_program(p);
    if !gl::program_ok(p) {
        return Err(format!("{}: {}", fs_path, gl::program_log(p)));
    }
    Ok(p)
}

/// The draws alike (one mesh, program, picture, uniforms, material) as one
/// instanced draw each: a school of fish is one call, not seventy.
fn group_draws(draws: &[GDraw]) -> Vec<Vec<usize>> {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    // (particles: each a draw of its own, after the solid meshes)
    let parts: Vec<Vec<usize>> = draws.iter().enumerate().filter(|(_, d)| d.parts.is_some()).map(|(i, _)| vec![i]).collect();
    let mut at: HashMap<(u64, (bool, bool), &str, &str, (&str, &str), [u32; 7]), usize> = HashMap::new();
    for (i, d) in draws.iter().enumerate().filter(|(_, d)| d.parts.is_none()) {
        let m = [d.mat[0].to_bits(), d.mat[1].to_bits(), d.mat[2].to_bits(), d.mat[3].to_bits(), d.uv[0].to_bits(), d.uv[1].to_bits(), d.normal_k.to_bits()];
        let pics = if d.hook { (d.texture.as_str(), d.normal_map.as_str()) } else { ("", "") };
        let k = (d.mesh.id, (d.hook, d.tree), d.key.as_str(), if d.hook { d.uniforms.as_str() } else { "" }, pics, m);
        match at.get(&k) {
            Some(&g) => groups[g].push(i),
            None => {
                at.insert(k, groups.len());
                groups.push(vec![i]);
            }
        }
    }
    groups.extend(parts);
    groups
}

/// The sun's shadow map of an eye's frame (scene3d.rs genv[24..36]): res,
/// half size, half depth, middle (3), way to the sun (3), frame, bias, light.
fn shadow_of(genv: &[f32]) -> Option<[f32; 12]> {
    if genv.len() >= 36 && genv[24] > 0.0 {
        let mut v = [0f32; 12];
        v.copy_from_slice(&genv[24..36]);
        Some(v)
    } else {
        None
    }
}

/// A shadowed program's uniforms (`GProg::shadow`) and the map on unit 2.
fn set_shadow(l: [i32; 4], v: &[f32; 12], tex: u32) {
    gl::active_texture(gl::TEXTURE2);
    gl::bind_texture(gl::TEXTURE_2D, tex);
    gl::active_texture(gl::TEXTURE0);
    gl::uniform1i(l[0], 2);
    gl::uniform4f(l[1], v[3], v[4], v[5], v[0]);
    gl::uniform4f(l[2], v[6], v[7], v[8], v[1]);
    gl::uniform4f(l[3], v[2], v[10], v[11], 0.0);
}

/// Where an eye's GPU particles go in its triangles (`Meshes::late_at`).
pub fn late_at(gdraws: &[GDraw], genv: &[f32]) -> Option<usize> {
    if genv.len() >= GHEAD && gdraws.iter().any(|d| d.parts.is_some()) { Some(genv[21].max(0.0) as usize) } else { None }
}

/// "a=1;b=2,3" into names and numbers.
fn parse_uniforms(text: &str) -> Vec<(&str, Vec<f32>)> {
    text.split(';')
        .filter_map(|kv| {
            let (k, v) = kv.split_once('=')?;
            let nums: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if k.is_empty() || nums.is_empty() || nums.len() > 4 {
                return None;
            }
            Some((k.trim(), nums))
        })
        .collect()
}

impl Meshes {
    /// The frame's (or the eye's) hooked meshes: scene3d.rs `mtris`, `mbatches` and `menv`.
    pub fn set(&mut self, tris: &[f32], batches: &[(String, String, usize, usize, String)], env: &[f32]) {
        self.tris.clear();
        self.tris.extend_from_slice(tris);
        self.batches.clear();
        self.batches.extend_from_slice(batches);
        self.env.clear();
        self.env.extend_from_slice(env);
    }

    /// The frame's (or the eye's) meshes with corners kept on the GPU: scene3d.rs `mgpu`.
    pub fn set_gpu(&mut self, meshes: &[GpuMesh]) {
        self.gpu.clear();
        self.gpu.extend_from_slice(meshes);
    }

    /// The frame's (or the eye's) meshes on the GPU: scene3d.rs `gdraws` and `genv`.
    pub fn set_gdraws(&mut self, draws: &[GDraw], genv: &[f32]) {
        self.gdraws.clear();
        self.gdraws.extend_from_slice(draws);
        self.genv.clear();
        self.genv.extend_from_slice(genv);
    }

    pub fn is_empty(&self) -> bool {
        (self.tris.len() < STRIDE * 3 || self.batches.is_empty()) && self.gpu.is_empty() && self.gdraws.is_empty()
    }

    /// The GL context was lost: forget every handle.
    pub fn reset(&mut self) {
        self.progs.clear();
        self.kept.clear();
        self.prepared.clear();
        self.gprogs.clear();
        self.gbufs.clear();
        self.ginst = 0;
        self.vao = 0;
        self.vbo = 0;
    }

    /// The program for a hook key ("" the engine's own), with mesh_gpu.vs when `gpu`.
    fn prog_key(key: &str, gpu: bool) -> String {
        if gpu { format!("{}|gpu", key) } else { key.to_string() }
    }

    fn prog(&mut self, key: &str, gpu: bool) -> Option<&Prog> {
        let pk = Self::prog_key(key, gpu);
        if !self.progs.contains_key(&pk) {
            let path = if key.is_empty() { "mesh/mesh.fs".to_string() } else { format!("game:{}", key) };
            let made = match compile(if gpu { "mesh/mesh_gpu.vs" } else { "mesh/mesh.vs" }, &path) {
                Ok(id) => {
                    let mut env = Vec::new();
                    for (name, _) in ENV.iter() {
                        env.push(gl::uniform_location(id, name));
                    }
                    let g = GPU_U[..17].iter().map(|(n, _)| *n).chain(["g_p", "g_d", "g_sun", "g_uvk"]).map(|n| gl::uniform_location(id, n)).collect();
                    Some(Prog { id, xf: gl::uniform_location(id, "xf"), tex: gl::uniform_location(id, "rg_tex"), textured: gl::uniform_location(id, "rg_textured"), env, u: HashMap::new(), g })
                }
                Err(e) => {
                    rg_shader::report(&e);
                    None
                }
            };
            self.progs.insert(pk.clone(), made);
        }
        self.progs.get(&pk).and_then(|p| p.as_ref())
    }

    /// Sets a program's shared and own uniforms; returns its id and its view's locations.
    /// `pic`: the mesh's picture (its path and texture), bound as `rg_tex`.
    fn use_prog(&mut self, key: &str, gpu: bool, uniforms: &str, xf: [f32; 4], env: &[f32], pic: Option<(&str, u32)>) -> Option<(u32, Vec<i32>)> {
        // the game's hook, else the engine's own
        let key = if self.prog(key, gpu).is_some() { key } else { "" };
        let p = self.prog(key, gpu)?;
        let (id, xfl, texl, texdl, g) = (p.id, p.xf, p.tex, p.textured, p.g.clone());
        let locs = p.env.clone();
        gl::use_program(id);
        gl::uniform4f(xfl, xf[0], xf[1], xf[2], xf[3]);
        if let Some((path, t)) = pic {
            gl::active_texture(gl::TEXTURE0);
            gl::bind_texture(gl::TEXTURE_2D, t);
            if self.prepared.get(path) != Some(&t) {
                gl::tex_parameter(gl::TEXTURE_WRAP_S, gl::REPEAT);
                gl::tex_parameter(gl::TEXTURE_WRAP_T, gl::REPEAT);
                gl::tex_parameter(gl::TEXTURE_MIN_FILTER, gl::LINEAR_MIPMAP_LINEAR);
                gl::generate_mipmap(gl::TEXTURE_2D);
                self.prepared.insert(path.to_string(), t);
            }
            gl::uniform1i(texl, 0);
        }
        gl::uniform1f(texdl, if pic.is_some() { 1.0 } else { 0.0 });
        let mut at = 0;
        for ((_, size), l) in ENV.iter().zip(locs.iter()) {
            if at + size <= env.len() {
                gl::uniformn(*l, &env[at..at + size]);
            }
            at += size;
        }
        let pk = Self::prog_key(key, gpu);
        for (name, nums) in parse_uniforms(uniforms) {
            let p = self.progs.get_mut(&pk).and_then(|p| p.as_mut()).unwrap();
            let l = *p.u.entry(name.to_string()).or_insert_with(|| gl::uniform_location(id, &format!("u_{}", name)));
            gl::uniformn(l, &nums);
        }
        Some((id, g))
    }

    /// The kept meshes: their buffers sent where the version is new, each drawn
    /// in this view with its back faces culled. Returns the draw calls.
    fn draw_gpu(&mut self, xf: [f32; 4], env: &[f32], pics: &HashMap<String, u32>) -> u32 {
        self.draws += 1;
        self.sent = 0;
        let gpu = std::mem::take(&mut self.gpu);
        let mut calls = 0;
        // front faces turn anticlockwise in the view (the eye's right x up is
        // backwards); the screen's y goes down, then xf: anticlockwise in clip
        // space when xf turns one of the two round
        gl::cull_back(xf[0] * xf[1] < 0.0);
        for (key, uniforms, id, version, verts, idx, view, pic) in gpu.iter() {
            let corners = verts.len() / GPU_STRIDE;
            if corners < 3 || idx.len() < 3 {
                continue;
            }
            let at = (idx.as_ptr() as usize, idx.len());
            // (a new list of triangles is looked over once: none may point past the corners)
            if self.kept.get(id).map_or(true, |k| k.idx != at) && idx.iter().any(|i| *i as usize >= corners) {
                continue;
            }
            let draws = self.draws;
            let k = self.kept.entry(*id).or_insert_with(|| {
                let vao = gl::create_vertex_array();
                gl::bind_vertex_array(vao);
                let vbo = gl::create_buffer();
                gl::bind_buffer(gl::ARRAY_BUFFER, vbo);
                // place | normal | colour | horizon bytes (four of four, 0..1) | place on the picture
                for i in 0..8u32 {
                    gl::enable_attrib(i);
                    if i < 3 {
                        gl::attrib_pointer(i, 3, gl::FLOAT, false, (GPU_STRIDE * 4) as i32, i as usize * 12);
                    } else if i == 7 {
                        gl::attrib_pointer(i, 2, gl::FLOAT, false, (GPU_STRIDE * 4) as i32, 52);
                    } else {
                        gl::attrib_pointer(i, 4, gl::UNSIGNED_BYTE, true, (GPU_STRIDE * 4) as i32, 36 + (i as usize - 3) * 4);
                    }
                }
                let ibo = gl::create_buffer();
                gl::bind_buffer(gl::ELEMENT_ARRAY_BUFFER, ibo);
                Kept { vao, vbo, ibo, version: 0, idx: (0, 0), used: draws }
            });
            k.used = draws;
            gl::bind_vertex_array(k.vao);
            if k.version != *version {
                gl::bind_buffer(gl::ARRAY_BUFFER, k.vbo);
                let b = unsafe { std::slice::from_raw_parts(verts.as_ptr() as *const u8, verts.len() * 4) };
                gl::buffer_data(gl::ARRAY_BUFFER, b, gl::STREAM_DRAW);
                k.version = *version;
                self.sent += verts.len();
            }
            if k.idx != at {
                gl::bind_buffer(gl::ELEMENT_ARRAY_BUFFER, k.ibo);
                let b = unsafe { std::slice::from_raw_parts(idx.as_ptr() as *const u8, idx.len() * 4) };
                gl::buffer_data(gl::ELEMENT_ARRAY_BUFFER, b, gl::STATIC_DRAW);
                k.idx = at;
            }
            let n = idx.len() as i32;
            let tex = if pic.is_empty() { None } else { pics.get(pic).map(|t| (pic.as_str(), *t)) };
            let Some((_, g)) = self.use_prog(key, true, uniforms, xf, env, tex) else { continue };
            for ((_, at), l) in GPU_U[..17].iter().zip(g.iter()) {
                gl::uniformn(*l, &view[*at..*at + 3]);
            }
            gl::uniform4f(g[17], view[12], view[13], view[14], 0.0);
            gl::uniformn(g[18], &view[15..17]);
            gl::uniform4f(g[19], view[32], view[33], view[34], view[35]);
            gl::uniform1f(g[20], view[60]);
            gl::draw_elements(gl::TRIANGLES, n, 0);
            calls += 1;
        }
        gl::disable(gl::CULL_FACE);
        gl::bind_vertex_array(0);
        // objects gone: their buffers let go
        let old: Vec<u64> = self.kept.iter().filter(|(_, k)| draws_since(k.used, self.draws) > KEEP_UNUSED).map(|(id, _)| *id).collect();
        for id in old {
            if let Some(k) = self.kept.remove(&id) {
                gl::delete_buffer(k.vbo);
                gl::delete_buffer(k.ibo);
                gl::delete_vertex_array(k.vao);
            }
        }
        self.gpu = gpu;
        calls
    }

    /// Meshes kept on the GPU (buffers) and their corners, for stats.
    pub fn gpu_kept(&self) -> (usize, usize) {
        (self.gbufs.len(), self.gbufs.values().map(|b| b.count as usize).sum())
    }

    fn gprog(&mut self, key: &str) -> Option<&GProg> {
        if !self.gprogs.contains_key(key) {
            let (mv, k) = match key.strip_prefix("mv:") {
                Some(k) => (true, k),
                None => (false, key),
            };
            let (sh, k) = match k.strip_prefix("sh:") {
                Some(k) => (true, k),
                None => (false, k),
            };
            let (tree, k) = match k.strip_prefix("tree:") {
                Some(k) => (true, k),
                None => (false, k),
            };
            let fs = match k.strip_prefix("hook:") {
                Some("") => "mesh/mesh.fs".to_string(),
                Some(k) => format!("game:{}", k),
                None if k == "parts" => "particles/particles.fs".to_string(),
                None if k == "shadow" => "mesh/shadow.fs".to_string(),
                None => "mesh/plain.fs".to_string(),
            };
            let vs = match k {
                "parts" => "particles/particles.vs",
                "shadow" => "mesh/shadow.vs",
                _ => "mesh/gmesh.vs",
            };
            let defs = [(mv, "RG_MV"), (sh, "RG_SHADOW"), (tree, "RG_TREE")].iter().filter(|d| d.0).map(|d| d.1).collect::<Vec<_>>().join(";");
            let made = match compile_with(vs, &fs, &defs) {
                Ok(id) => {
                    let loc = |n: &str| gl::uniform_location(id, n);
                    let env = ENV.iter().map(|(name, _)| loc(name)).collect();
                    let obj = ["rg_mat", "rg_uvk"].map(loc);
                    let frame = ["rg_vr", "rg_vu", "rg_vf", "rg_proj", "rg_depth", "rg_fog", "rg_fogc", "rg_l", "rg_nl"].map(loc);
                    let mvl = if mv {
                        (0..2).flat_map(|v| MV_U.iter().map(move |n| if *n == "rg_ls" { format!("rg_ls[{}]", v * 40) } else { format!("{}[{}]", n, v) })).map(|n| loc(&n)).collect()
                    } else {
                        Vec::new()
                    };
                    let bump = [loc("rg_ntex"), loc("rg_bump")];
                    let parts = [loc("rg_pu"), loc("rg_at")];
                    let shadow = ["rg_shadow", "rg_shc", "rg_shl", "rg_shd"].map(loc);
                    Some(GProg { id, xf: loc("xf"), tex: loc("rg_tex"), textured: loc("rg_textured"), env, u: HashMap::new(), obj, frame, mv: mvl, bump, parts, shadow })
                }
                Err(e) => {
                    rg_shader::report(&e);
                    None
                }
            };
            self.gprogs.insert(key.to_string(), made);
        }
        self.gprogs.get(key).and_then(|p| p.as_ref())
    }

    /// Binds a batch's picture (set up once: repeat, mipmaps) and tells the
    /// program whether there is one.
    fn bind_picture(&mut self, pic: &str, pics: &HashMap<String, u32>, texl: i32, texdl: i32) {
        let tex = if pic.is_empty() { None } else { pics.get(pic).copied() };
        if let Some(t) = tex {
            gl::active_texture(gl::TEXTURE0);
            gl::bind_texture(gl::TEXTURE_2D, t);
            if self.prepared.get(pic) != Some(&t) {
                gl::tex_parameter(gl::TEXTURE_WRAP_S, gl::REPEAT);
                gl::tex_parameter(gl::TEXTURE_WRAP_T, gl::REPEAT);
                gl::tex_parameter(gl::TEXTURE_MIN_FILTER, gl::LINEAR_MIPMAP_LINEAR);
                gl::generate_mipmap(gl::TEXTURE_2D);
                self.prepared.insert(pic.to_string(), t);
            }
            gl::uniform1i(texl, 0);
        }
        gl::uniform1f(texdl, if tex.is_some() { 1.0 } else { 0.0 });
    }

    /// The meshes on the GPU (see the module's doc); returns the draw calls.
    fn draw_gdraws(&mut self, xf: [f32; 4], pics: &HashMap<String, u32>, late: bool) -> u32 {
        if self.gdraws.is_empty() || self.genv.len() < GHEAD || (late && !self.gdraws.iter().any(|d| d.parts.is_some())) {
            return 0;
        }
        self.calls_made += 1;
        let now = self.calls_made;
        let draws = std::mem::take(&mut self.gdraws);
        let genv = std::mem::take(&mut self.genv);
        let env = std::mem::take(&mut self.env);
        let nl = (genv[20] as usize).min(GLIGHTS).min((genv.len() - GHEAD) / GLIGHT);
        let sh = self.shadow_ready(&genv);
        gl::enable(gl::CULL_FACE);
        let groups = group_draws(&draws);
        self.upload_instances(&draws, &groups);
        let mut calls = 0;
        // (the programs whose frame uniforms are set in this call)
        let mut ready: Vec<String> = Vec::new();
        let mut base = 0usize;
        for g in groups.iter() {
            let first = base;
            base += g.len();
            let d = &draws[g[0]];
            if d.parts.is_some() != late {
                continue;
            }
            let Some((vao, count)) = self.gbuf(d, now) else { continue };
            let sp = format!("{}{}", if sh.is_some() { "sh:" } else { "" }, if d.tree { "tree:" } else { "" });
            let mut key = if d.parts.is_some() { "parts".to_string() } else if d.hook { format!("{}hook:{}", sp, d.key) } else { format!("{}plain", sp) };
            if self.gprog(&key).is_none() && d.hook {
                // the game's hook did not compile: the engine's own
                key = format!("{}hook:", sp);
            }
            let Some(p) = self.gprog(&key) else { continue };
            let (id, xfl, texl, texdl, obj, fr, locs) = (p.id, p.xf, p.tex, p.textured, p.obj, p.frame, p.env.clone());
            gl::use_program(id);
            if !ready.contains(&key) {
                ready.push(key.clone());
                gl::uniform4f(xfl, xf[0], xf[1], xf[2], xf[3]);
                for k in 0..3 {
                    gl::uniformn(fr[k], &genv[k * 3..k * 3 + 3]);
                }
                gl::uniform4f(fr[3], genv[9], genv[10], genv[11], 0.0);
                gl::uniform4f(fr[4], genv[12], genv[13], 0.0, 0.0);
                gl::uniform4f(fr[5], genv[14], genv[15], genv[16], genv[22]);
                gl::uniformn(fr[6], &genv[17..20]);
                if nl > 0 {
                    gl::uniform4fv(fr[7], &genv[GHEAD..GHEAD + nl * GLIGHT]);
                }
                gl::uniform1i(fr[8], nl as i32);
                if let Some(v) = sh {
                    let sl = self.gprogs.get(&key).and_then(|p| p.as_ref()).map_or([-1; 4], |p| p.shadow);
                    set_shadow(sl, &v, self.shadow_tex);
                }
                let mut at = 0;
                for ((_, size), l) in ENV.iter().zip(locs.iter()) {
                    if at + size <= env.len() {
                        gl::uniformn(*l, &env[at..at + size]);
                    }
                    at += size;
                }
            }
            calls += if d.parts.is_some() { self.draw_parts(d, &key, vao, count) } else { self.draw_group(d, &key, id, obj, texl, texdl, pics, vao, count, first, g.len()) };
            if d.tree {
                gl::enable(gl::CULL_FACE);
            }
        }
        gl::disable(gl::CULL_FACE);
        gl::depth_mask(true);
        // (nothing of ours left bound for what is drawn next: the panel, the 2D view)
        gl::bind_vertex_array(0);
        gl::bind_buffer(gl::ARRAY_BUFFER, 0);
        self.gdraws = draws;
        self.evict(now);
        self.genv = genv;
        self.env = env;
        calls
    }

    /// Meshes the engine let go, or no frame has drawn for a while: off the GPU.
    fn evict(&mut self, now: u64) {
        let old: Vec<u64> = self.gbufs.iter().filter(|(_, b)| b.used + KEEP < now || b.mesh.strong_count() == 0).map(|(k, _)| *k).collect();
        for k in old {
            if let Some(b) = self.gbufs.remove(&k) {
                gl::delete_buffer(b.vbo);
                gl::delete_vertex_array(b.vao);
            }
        }
    }

    /// The frame's instances (`INST` numbers each) in the groups' order, into `ginst`.
    fn upload_instances(&mut self, draws: &[GDraw], groups: &[Vec<usize>]) {
        let mut inst: Vec<f32> = Vec::with_capacity(draws.len() * INST);
        for g in groups.iter() {
            for &i in g.iter() {
                inst.extend_from_slice(&draws[i].m);
                inst.extend_from_slice(&draws[i].n);
                inst.extend_from_slice(&draws[i].tint);
                inst.extend_from_slice(&draws[i].uvo);
            }
        }
        if self.ginst == 0 {
            self.ginst = gl::create_buffer();
        }
        gl::bind_buffer(gl::ARRAY_BUFFER, self.ginst);
        let b = unsafe { std::slice::from_raw_parts(inst.as_ptr() as *const u8, inst.len() * 4) };
        gl::buffer_data(gl::ARRAY_BUFFER, b, gl::STREAM_DRAW);
    }

    /// A mesh's buffer and vertex array (made the first time): the VAO and its corners.
    fn gbuf(&mut self, d: &GDraw, now: u64) -> Option<(u32, i32)> {
        let buf = self.gbufs.entry(d.mesh.id).or_insert_with(|| {
            let vao = gl::create_vertex_array();
            gl::bind_vertex_array(vao);
            let vbo = gl::create_buffer();
            gl::bind_buffer(gl::ARRAY_BUFFER, vbo);
            if d.parts.is_some() {
                // particles: their random numbers, two vec4 each, one a quad
                let n = d.mesh.data.len() / PSTRIDE * PSTRIDE;
                let b = unsafe { std::slice::from_raw_parts(d.mesh.data.as_ptr() as *const u8, n * 4) };
                gl::buffer_data(gl::ARRAY_BUFFER, b, gl::STATIC_DRAW);
                for i in 0..2u32 {
                    gl::enable_attrib(i);
                    gl::attrib_pointer(i, 4, gl::FLOAT, false, (PSTRIDE * 4) as i32, i as usize * 16);
                    gl::attrib_divisor(i, 1);
                }
                return GBuf { vao, vbo, count: (n / PSTRIDE) as i32, used: 0, mesh: std::rc::Rc::downgrade(&d.mesh) };
            }
            let n = d.mesh.data.len() / GSTRIDE * GSTRIDE;
            let b = unsafe { std::slice::from_raw_parts(d.mesh.data.as_ptr() as *const u8, n * 4) };
            gl::buffer_data(gl::ARRAY_BUFFER, b, gl::STATIC_DRAW);
            // place | normal | light's point | colour | uv | sun, unlit
            for (i, size, off) in [(0u32, 3, 0usize), (1, 3, 12), (2, 3, 24), (3, 3, 36), (4, 2, 48), (5, 2, 56)] {
                gl::enable_attrib(i);
                gl::attrib_pointer(i, size, gl::FLOAT, false, (GSTRIDE * 4) as i32, off);
            }
            // the instances' place, normals, tint and places' offset, one each
            for i in 6..15u32 {
                gl::enable_attrib(i);
                gl::attrib_divisor(i, 1);
            }
            GBuf { vao, vbo, count: (n / GSTRIDE) as i32, used: 0, mesh: std::rc::Rc::downgrade(&d.mesh) }
        });
        buf.used = now;
        if buf.count == 0 {
            None
        } else {
            Some((buf.vao, buf.count))
        }
    }

    /// One group's draw (its program in use, the frame's uniforms set): the
    /// object's own uniforms and picture, then `n` instances from `first`.
    #[allow(clippy::too_many_arguments)]
    fn draw_group(&mut self, d: &GDraw, key: &str, id: u32, obj: [i32; 2], texl: i32, texdl: i32, pics: &HashMap<String, u32>, vao: u32, count: i32, first: usize, n: usize) -> u32 {
        gl::uniform4f(obj[0], d.mat[0], d.mat[1], d.mat[2], d.mat[3]);
        gl::uniformn(obj[1], &d.uv);
        if d.hook {
            // (the normal map set up first: that binds it on unit 0 the first time)
            let bump = self.gprogs.get(key).and_then(|p| p.as_ref()).map_or([-1, -1], |p| p.bump);
            let nmap = if d.normal_map.is_empty() { None } else { self.picture(&d.normal_map, pics) };
            self.bind_picture(&d.texture, pics, texl, texdl);
            if let Some(t) = nmap {
                gl::active_texture(gl::TEXTURE1);
                gl::bind_texture(gl::TEXTURE_2D, t);
                gl::uniform1i(bump[0], 1);
                gl::active_texture(gl::TEXTURE0);
            }
            gl::uniform1f(bump[1], if nmap.is_some() { d.normal_k } else { 0.0 });
            if d.tree {
                // (the leaves are seen from both sides)
                gl::disable(gl::CULL_FACE);
            }
            self.set_uniforms(key, id, &d.uniforms);
        }
        gl::bind_vertex_array(vao);
        gl::bind_buffer(gl::ARRAY_BUFFER, self.ginst);
        for k in 0..9u32 {
            gl::attrib_pointer(6 + k, 3, gl::FLOAT, false, (INST * 4) as i32, (first * INST + k as usize * 3) * 4);
        }
        gl::draw_arrays_instanced(gl::TRIANGLES, 0, count, n as i32);
        1
    }

    /// A particle system's draw (its program in use, the frame's uniforms
    /// set): a quad a particle, premultiplied over what is there (the caller's
    /// blending: ONE, ONE_MINUS_SRC_ALPHA), depth tested, not writing depth.
    fn draw_parts(&mut self, d: &GDraw, key: &str, vao: u32, count: i32) -> u32 {
        let (Some(u), Some(p)) = (d.parts.as_ref(), self.gprogs.get(key).and_then(|p| p.as_ref())) else { return 0 };
        gl::disable(gl::CULL_FACE);
        gl::depth_mask(false);
        gl::uniform4fv(p.parts[0], &u[..]);
        gl::uniformn(p.parts[1], &d.m[9..12]);
        gl::bind_vertex_array(vao);
        gl::draw_arrays_instanced(gl::TRIANGLES, 0, 6, count);
        1
    }

    /// Both eyes' GPU meshes in one multiview pass (the bound framebuffer has
    /// two views; gmesh.vs with `RG_MV`): the first eye's draws, and the
    /// second's objects that the first does not see, placed from the first
    /// eye; each view takes its own eye's view, lights, fog and depth.
    /// Returns the draw calls.
    pub fn draw_multiview(&mut self, eyes: &[MvEye; 2], pics: &HashMap<String, u32>, late: bool) -> u32 {
        if eyes.iter().all(|e| e.gdraws.is_empty()) || eyes.iter().any(|e| e.genv.len() < GHEAD) {
            return 0;
        }
        if late && !eyes.iter().any(|e| e.gdraws.iter().any(|d| d.parts.is_some())) {
            return 0;
        }
        self.calls_made += 1;
        let now = self.calls_made;
        // the second eye's from the first: its place moved by the eyes' distance (in f64)
        let d = [eyes[1].cam[0] - eyes[0].cam[0], eyes[1].cam[1] - eyes[0].cam[1], eyes[1].cam[2] - eyes[0].cam[2]];
        let mut draws: Vec<GDraw> = eyes[0].gdraws.to_vec();
        {
            let seen: std::collections::HashSet<u64> = draws.iter().map(|g| g.obj).collect();
            for g in eyes[1].gdraws.iter().filter(|g| !seen.contains(&g.obj)) {
                let mut g = g.clone();
                for k in 0..3 {
                    g.m[9 + k] = (g.m[9 + k] as f64 + d[k]) as f32;
                }
                draws.push(g);
            }
        }
        let offs = [[0.0f32; 3], [d[0] as f32, d[1] as f32, d[2] as f32]];
        let sh = self.shadow_ready(eyes[0].genv);
        gl::enable(gl::CULL_FACE);
        let groups = group_draws(&draws);
        self.upload_instances(&draws, &groups);
        let mut calls = 0;
        let mut ready: Vec<String> = Vec::new();
        let mut base = 0usize;
        for g in groups.iter() {
            let first = base;
            base += g.len();
            let d = &draws[g[0]];
            if d.parts.is_some() != late {
                continue;
            }
            let Some((vao, count)) = self.gbuf(d, now) else { continue };
            let sp = format!("{}{}", if sh.is_some() { "mv:sh:" } else { "mv:" }, if d.tree { "tree:" } else { "" });
            let mut key = if d.parts.is_some() { "mv:parts".to_string() } else if d.hook { format!("{}hook:{}", sp, d.key) } else { format!("{}plain", sp) };
            if self.gprog(&key).is_none() && d.hook {
                key = format!("{}hook:", sp);
            }
            let Some(p) = self.gprog(&key) else { continue };
            let (id, texl, texdl, obj, locs, mv) = (p.id, p.tex, p.textured, p.obj, p.env.clone(), p.mv.clone());
            gl::use_program(id);
            if !ready.contains(&key) {
                ready.push(key.clone());
                for (v, e) in eyes.iter().enumerate() {
                    let u = &mv[v * MV_U.len()..(v + 1) * MV_U.len()];
                    let genv = e.genv;
                    let nl = (genv[20] as usize).min(GLIGHTS).min((genv.len() - GHEAD) / GLIGHT);
                    gl::uniform4f(u[0], e.xf[0], e.xf[1], e.xf[2], e.xf[3]);
                    for k in 0..3 {
                        gl::uniformn(u[1 + k], &genv[k * 3..k * 3 + 3]);
                    }
                    gl::uniform4f(u[4], genv[9], genv[10], genv[11], 0.0);
                    gl::uniform4f(u[5], genv[12], genv[13], 0.0, 0.0);
                    gl::uniform4f(u[6], genv[14], genv[15], genv[16], genv[22]);
                    gl::uniformn(u[7], &genv[17..20]);
                    if nl > 0 {
                        gl::uniform4fv(u[8], &genv[GHEAD..GHEAD + nl * GLIGHT]);
                    }
                    gl::uniform1i(u[9], nl as i32);
                    if e.env.len() >= 3 {
                        gl::uniformn(u[10], &e.env[0..3]);
                    }
                    gl::uniformn(u[11], &offs[v]);
                }
                if let Some(v) = sh {
                    let sl = self.gprogs.get(&key).and_then(|p| p.as_ref()).map_or([-1; 4], |p| p.shadow);
                    set_shadow(sl, &v, self.shadow_tex);
                }
                // (what both eyes share: the water, its time; rg_eye is per view above)
                let env = eyes[0].env;
                let mut at = 0;
                for ((_, size), l) in ENV.iter().zip(locs.iter()) {
                    if at + size <= env.len() {
                        gl::uniformn(*l, &env[at..at + size]);
                    }
                    at += size;
                }
            }
            calls += if d.parts.is_some() { self.draw_parts(d, &key, vao, count) } else { self.draw_group(d, &key, id, obj, texl, texdl, pics, vao, count, first, g.len()) };
            if d.tree {
                gl::enable(gl::CULL_FACE);
            }
        }
        gl::disable(gl::CULL_FACE);
        gl::depth_mask(true);
        gl::bind_vertex_array(0);
        gl::bind_buffer(gl::ARRAY_BUFFER, 0);
        self.evict(now);
        calls
    }

    /// The pictures this frame's batches use (each once).
    pub fn pictures(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for pic in self.batches.iter().map(|b| &b.4).chain(self.gpu.iter().map(|g| &g.7)).chain(self.gdraws.iter().filter(|d| d.hook).flat_map(|d| [&d.texture, &d.normal_map])) {
            if !pic.is_empty() && !out.contains(pic) {
                out.push(pic.clone());
            }
        }
        out
    }

    /// A batch's picture as a texture, set up once (repeat, mipmaps); None
    /// without one or while it is not there yet.
    fn picture(&mut self, pic: &str, pics: &HashMap<String, u32>) -> Option<u32> {
        let t = if pic.is_empty() { None } else { pics.get(pic).copied() }?;
        if self.prepared.get(pic) != Some(&t) {
            gl::active_texture(gl::TEXTURE0);
            gl::bind_texture(gl::TEXTURE_2D, t);
            gl::tex_parameter(gl::TEXTURE_WRAP_S, gl::REPEAT);
            gl::tex_parameter(gl::TEXTURE_WRAP_T, gl::REPEAT);
            gl::tex_parameter(gl::TEXTURE_MIN_FILTER, gl::LINEAR_MIPMAP_LINEAR);
            gl::generate_mipmap(gl::TEXTURE_2D);
            self.prepared.insert(pic.to_string(), t);
        }
        Some(t)
    }

    /// The shadow map of this frame (`shadow_of`) when it has been drawn.
    fn shadow_ready(&self, genv: &[f32]) -> Option<[f32; 12]> {
        shadow_of(genv).filter(|v| self.shadow_tex != 0 && self.shadow_stamp == v[9])
    }

    /// The sun's shadow map for the frame's GPU meshes (`set_gdraws`), once a
    /// frame (the second eye's is the first's): call it before the eye's
    /// framebuffer is bound. Returns the draw calls.
    pub fn shadow_pass(&mut self) -> u32 {
        let draws = std::mem::take(&mut self.gdraws);
        let genv = std::mem::take(&mut self.genv);
        let calls = self.shadow_pass_of(&draws, &genv);
        self.gdraws = draws;
        self.genv = genv;
        calls
    }

    /// `shadow_pass` for these draws (an eye's: their places from its eye).
    pub fn shadow_pass_of(&mut self, draws: &[GDraw], genv: &[f32]) -> u32 {
        let Some(v) = shadow_of(genv) else { return 0 };
        if self.shadow_tex != 0 && self.shadow_stamp == v[9] {
            return 0;
        }
        let res = v[0] as i32;
        if self.shadow_res != res {
            if self.shadow_tex != 0 {
                gl::delete_texture(self.shadow_tex);
                gl::delete_framebuffer(self.shadow_fbo);
            }
            self.shadow_tex = gl::create_shadow_map(res);
            self.shadow_fbo = gl::create_framebuffer();
            gl::bind_framebuffer(self.shadow_fbo);
            gl::framebuffer_depth(self.shadow_tex);
            self.shadow_res = res;
        }
        if self.gprog("shadow").is_none() {
            return 0;
        }
        self.calls_made += 1;
        let now = self.calls_made;
        gl::bind_framebuffer(self.shadow_fbo);
        gl::viewport(0, 0, res, res);
        gl::disable(gl::SCISSOR_TEST);
        gl::disable(gl::BLEND);
        gl::disable(gl::CULL_FACE);
        gl::enable(gl::DEPTH_TEST);
        gl::depth_func(gl::LEQUAL);
        gl::depth_mask(true);
        gl::color_mask(false);
        gl::clear_depth(1.0);
        gl::clear(gl::DEPTH_BUFFER_BIT);
        // (casters: the solid meshes; not the water's surface, not particles)
        let casters: Vec<GDraw> = draws.iter().filter(|d| d.parts.is_none() && d.mat[3] < 0.5).cloned().collect();
        let groups = group_draws(&casters);
        self.upload_instances(&casters, &groups);
        let mut calls = 0;
        let mut base = 0usize;
        for g in groups.iter() {
            let first = base;
            base += g.len();
            let d = &casters[g[0]];
            let Some((vao, count)) = self.gbuf(d, now) else { continue };
            if !self.use_shadow(d, &v) {
                continue;
            }
            gl::bind_vertex_array(vao);
            gl::bind_buffer(gl::ARRAY_BUFFER, self.ginst);
            for k in 0..9u32 {
                gl::attrib_pointer(6 + k, 3, gl::FLOAT, false, (INST * 4) as i32, (first * INST + k as usize * 3) * 4);
            }
            gl::draw_arrays_instanced(gl::TRIANGLES, 0, count, g.len() as i32);
            calls += 1;
        }
        gl::color_mask(true);
        gl::enable(gl::BLEND);
        gl::bind_vertex_array(0);
        gl::bind_buffer(gl::ARRAY_BUFFER, 0);
        gl::bind_framebuffer(0);
        self.shadow_stamp = v[9];
        calls
    }

    /// The program that draws `d` into the shadow map: a tree's with its leaves'
    /// picture (once a frame has drawn it) and the wind.
    fn use_shadow(&mut self, d: &GDraw, v: &[f32; 12]) -> bool {
        let key = if d.tree { "tree:shadow" } else { "shadow" };
        let Some(p) = self.gprog(key) else { return false };
        let (id, sl, texl, texdl) = (p.id, p.shadow, p.tex, p.textured);
        gl::use_program(id);
        gl::uniform4f(sl[1], v[3], v[4], v[5], v[0]);
        gl::uniform4f(sl[2], v[6], v[7], v[8], v[1]);
        gl::uniform4f(sl[3], v[2], v[10], v[11], 0.0);
        if d.tree {
            let t = self.prepared.get(&d.texture).copied();
            if let Some(t) = t {
                gl::active_texture(gl::TEXTURE0);
                gl::bind_texture(gl::TEXTURE_2D, t);
                gl::uniform1i(texl, 0);
            }
            gl::uniform1f(texdl, if t.is_some() { 1.0 } else { 0.0 });
            self.set_uniforms(key, id, &d.uniforms);
        }
        true
    }

    /// A program's own uniforms ("name=1;…", `u_` before each name in the GLSL).
    fn set_uniforms(&mut self, key: &str, id: u32, uniforms: &str) {
        let Some(p) = self.gprogs.get_mut(key).and_then(|p| p.as_mut()) else { return };
        for (name, nums) in parse_uniforms(uniforms) {
            let l = *p.u.entry(name.to_string()).or_insert_with(|| gl::uniform_location(id, &format!("u_{}", name)));
            gl::uniformn(l, &nums);
        }
    }

    /// Where the frame's GPU particles go in the scene's triangles (a corner:
    /// after the solid ones, scene3d.rs `genv[21]`), None without particles.
    pub fn late_at(&self) -> Option<usize> {
        late_at(&self.gdraws, &self.genv)
    }

    /// The frame's GPU particles (see `late_at`), depth tested over what is
    /// drawn, the caller's blending (ONE, ONE_MINUS_SRC_ALPHA). Returns the
    /// draw calls.
    pub fn draw_late(&mut self, xf: [f32; 4]) -> u32 {
        self.draw_gdraws(xf, &HashMap::new(), true)
    }

    /// Draws the meshes with depth testing on (the caller's state); `xf` maps
    /// the game's units to clip space (as the triangles'); `pics`: the
    /// batches' pictures as textures (`pictures`; one not there yet is drawn
    /// without). Returns the draw calls.
    pub fn draw(&mut self, xf: [f32; 4], pics: &HashMap<String, u32>) -> u32 {
        if self.is_empty() {
            return 0;
        }
        let mut calls = self.draw_gdraws(xf, pics, false);
        let env = std::mem::take(&mut self.env);
        if self.tris.len() >= STRIDE * 3 && !self.batches.is_empty() {
            if self.vao == 0 {
                self.vao = gl::create_vertex_array();
                gl::bind_vertex_array(self.vao);
                self.vbo = gl::create_buffer();
                gl::bind_buffer(gl::ARRAY_BUFFER, self.vbo);
                // x y depth viewz | world | normal | colour | base | rest | sun
                // | uv | dk
                let at: [(u32, i32, usize); 9] = [(0, 4, 0), (1, 3, 16), (2, 3, 28), (3, 3, 40), (4, 3, 52), (5, 3, 64), (6, 3, 76), (7, 2, 88), (8, 3, 96)];
                for (i, n, off) in at {
                    gl::enable_attrib(i);
                    gl::attrib_pointer(i, n, gl::FLOAT, false, (STRIDE * 4) as i32, off);
                }
            }
            gl::bind_vertex_array(self.vao);
            gl::bind_buffer(gl::ARRAY_BUFFER, self.vbo);
            let n = self.tris.len() / STRIDE * STRIDE;
            let tb = unsafe { std::slice::from_raw_parts(self.tris.as_ptr() as *const u8, n * 4) };
            gl::buffer_data(gl::ARRAY_BUFFER, tb, gl::STREAM_DRAW);
            let corners = n / STRIDE;
            let batches = std::mem::take(&mut self.batches);
            for (key, uniforms, first, count, pic) in batches.iter() {
                let (first, count) = (*first, (*count).min(corners.saturating_sub(*first)));
                if count == 0 {
                    continue;
                }
                let tex = if pic.is_empty() { None } else { pics.get(pic).map(|t| (pic.as_str(), *t)) };
                if self.use_prog(key, false, uniforms, xf, &env, tex).is_none() {
                    continue;
                }
                gl::bind_vertex_array(self.vao);
                gl::draw_arrays(gl::TRIANGLES, first as i32, count as i32);
                calls += 1;
            }
            self.batches = batches;
        }
        if !self.gpu.is_empty() {
            calls += self.draw_gpu(xf, &env, pics);
        }
        self.env = env;
        calls
    }
}

/// Draws between two draw numbers.
fn draws_since(then: u64, now: u64) -> u64 {
    now.saturating_sub(then)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniforms_parse() {
        let u = parse_uniforms("glow=1.5;tint=1,0.5,0.25;bad;=2;x=");
        assert_eq!(u, vec![("glow", vec![1.5]), ("tint", vec![1.0, 0.5, 0.25])]);
    }

    #[test]
    fn draws_a_batch_and_falls_back() {
        let mut m = Meshes::default();
        assert_eq!(m.draw([1.0; 4], &HashMap::new()), 0);
        m.set(&[0.0; STRIDE * 3], &[("nosuch#0".to_string(), "a=1".to_string(), 0, 3, String::new())], &[0.0; 24]);
        // (the test GL compiles nothing; the unknown key takes the engine's own hook)
        assert_eq!(m.draw([1.0; 4], &HashMap::new()), 1);
        // a picture: asked for once, bound when there
        m.set(&[0.0; STRIDE * 6], &[("".to_string(), String::new(), 0, 3, "/g/a.png".to_string()), ("".to_string(), String::new(), 3, 3, "/g/a.png".to_string())], &[0.0; 24]);
        assert_eq!(m.pictures(), vec!["/g/a.png".to_string()]);
        let pics: HashMap<String, u32> = [("/g/a.png".to_string(), 7u32)].into_iter().collect();
        assert_eq!(m.draw([1.0; 4], &pics), 2);
        assert_eq!(m.prepared.get("/g/a.png"), Some(&7));
    }

    #[test]
    fn a_kept_mesh_is_sent_once_and_drawn_each_time() {
        let mut m = Meshes::default();
        let verts = std::rc::Rc::new(vec![0.0f32; GPU_STRIDE * 3]);
        let idx = std::rc::Rc::new(vec![0u32, 1, 2]);
        let mesh = |v: u64| ("".to_string(), "".to_string(), 7u64, v, verts.clone(), idx.clone(), [0f32; GPU_VIEW], String::new());
        m.set_gpu(&[mesh(1)]);
        assert_eq!(m.draw([1.0; 4], &HashMap::new()), 1);
        assert_eq!(m.sent, GPU_STRIDE * 3);
        // the same version again (the other eye): drawn, nothing sent
        m.set_gpu(&[mesh(1)]);
        assert_eq!(m.draw([1.0; 4], &HashMap::new()), 1);
        assert_eq!(m.sent, 0);
        // a new version: sent again
        m.set_gpu(&[mesh(2)]);
        m.draw([1.0; 4], &HashMap::new());
        assert_eq!(m.sent, GPU_STRIDE * 3);
        // a triangle pointing past the corners: left out
        m.set_gpu(&[("".into(), "".into(), 8, 1, verts.clone(), std::rc::Rc::new(vec![0, 1, 3]), [0f32; GPU_VIEW], String::new())]);
        assert_eq!(m.draw([1.0; 4], &HashMap::new()), 0);
        // unused long enough: let go
        for _ in 0..KEEP_UNUSED + 2 {
            m.set_gpu(&[mesh(2)]);
            m.draw([1.0; 4], &HashMap::new());
        }
        assert!(m.kept.contains_key(&7) && !m.kept.contains_key(&8));
    }

    #[test]
    fn gpu_meshes_stay_while_the_engine_keeps_them() {
        use rg_shader::gpu::{GDraw, GMesh, GENV};
        use std::rc::Rc;
        let mut m = Meshes::default();
        let draw = |mesh: &Rc<GMesh>| GDraw { obj: 0, mesh: mesh.clone(), m: [0.0; 12], n: [0.0; 9], mat: [0.0; 4], hook: false, key: String::new(), uniforms: String::new(), texture: String::new(), uv: [1.0, 1.0], normal_map: String::new(), normal_k: 1.0, tint: [1.0; 3], uvo: [0.0; 3], parts: None, tree: false };
        let a = Rc::new(GMesh { id: 1, data: vec![0.0; GSTRIDE * 3] });
        let b = Rc::new(GMesh { id: 2, data: vec![0.0; GSTRIDE * 6] });
        m.set_gdraws(&[draw(&a), draw(&b)], &[0.0; GENV]);
        assert_eq!(m.draw([1.0; 4], &HashMap::new()), 2);
        assert_eq!(m.gpu_kept(), (2, 9));
        // b made anew (an animated mesh): the old one goes as soon as nobody has it
        drop(b);
        let c = Rc::new(GMesh { id: 3, data: vec![0.0; GSTRIDE * 6] });
        m.set_gdraws(&[draw(&a), draw(&c)], &[0.0; GENV]);
        assert_eq!(m.draw([1.0; 4], &HashMap::new()), 2);
        assert_eq!(m.gpu_kept(), (2, 9));
        assert!(m.gbufs.contains_key(&3) && !m.gbufs.contains_key(&2));
    }

    #[test]
    fn objects_of_one_shape_are_one_instanced_draw() {
        use rg_shader::gpu::{GDraw, GMesh, GENV};
        use std::rc::Rc;
        let mut m = Meshes::default();
        let fish = Rc::new(GMesh { id: 1, data: vec![0.0; GSTRIDE * 3] });
        let rock = Rc::new(GMesh { id: 2, data: vec![0.0; GSTRIDE * 3] });
        let draw = |mesh: &Rc<GMesh>, u: &str| GDraw { obj: 0, mesh: mesh.clone(), m: [0.0; 12], n: [0.0; 9], mat: [0.0; 4], hook: true, key: "fish".into(), uniforms: u.into(), texture: String::new(), uv: [1.0, 1.0], normal_map: String::new(), normal_k: 1.0, tint: [1.0; 3], uvo: [0.0; 3], parts: None, tree: false };
        // seventy fish of one kind, a rock among them, and a kind of its own uniforms
        let mut d: Vec<GDraw> = (0..70).map(|_| draw(&fish, "silver:1")).collect();
        d.insert(30, draw(&rock, "silver:1"));
        d.push(draw(&fish, "silver:0"));
        m.set_gdraws(&d, &[0.0; GENV]);
        assert_eq!(m.draw([1.0; 4], &HashMap::new()), 3);
    }
}
