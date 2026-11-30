// SPDX-License-Identifier: AGPL-3.0-or-later
//! A layer of clouds with thickness (rg.three "clouds", rg_engine scene3d.rs
//! `cloudv`): cumulus clouds seen from below, from inside and from above.
//!
//! `shaders/clouds/march.fs` casts one ray a pixel of a small picture (a part
//! of the frame's pixels a side, `res`) through the layer and lights what it
//! meets; `lay` then spreads the picture over the frame after the scene's
//! solid triangles and before its see-through ones. Three pictures come out
//! of one pass: the clouds beyond `split`, how far they are (three bytes, so
//! the depth test puts a mesh in front of a cloud or behind it) with the
//! shadows they throw on the ground in the fourth byte, and the mist nearer
//! than `split`, which goes over everything (the rocket in a cloud fades into
//! it). The shadows are laid at the ground's depth worked out for every pixel
//! of the frame (lay.fs): at the small picture's own depth they fought the
//! ground's depth and flickered.
//!
//! As the blur's pictures, the clouds' are painted before the frame's own
//! framebuffer is taken into use (`prepare`). The two noise pictures
//! (cloudnoise.rs) are worked out when the first layer is drawn.

use crate::{cloudnoise, gl};

/// Floats of scene3d.rs `cloudv` (see `Scene::cloudv` for what each is).
pub const DESC: usize = 69;

const UNIFORMS: [(&str, usize, usize); 18] = [
    ("u_r", 3, 3), ("u_u", 6, 3), ("u_f", 9, 3), ("u_view", 12, 4), ("u_focal", 16, 1), ("u_eye", 17, 3), ("u_off", 20, 3),
    ("u_slab", 23, 4), ("u_sun", 27, 3), ("u_suncol", 30, 3), ("u_sky", 33, 3), ("u_ground", 36, 3), ("u_haze", 39, 3),
    ("u_par", 42, 4), ("u_spot[0]", 53, 4), ("u_spot[1]", 57, 4), ("u_spot[2]", 61, 4), ("u_spot[3]", 65, 4),
];

/// How many of `UNIFORMS` lay.fs has too: the camera, for the ground's depth under a shadow.
const LAY_UNIFORMS: usize = 7;

#[derive(Default)]
pub struct Clouds {
    desc: Vec<f32>,
    march: u32,
    locs: Vec<i32>,
    par2: i32,
    par3: i32,
    lay: u32,
    lay_mode: i32,
    /// lay.fs's camera (the first seven of `UNIFORMS`) and the depth's near and far
    lay_locs: Vec<i32>,
    lay_par3: i32,
    noise: u32,
    map: u32,
    fbo: u32,
    tex: [u32; 3],
    w: i32,
    h: i32,
    vao: u32,
    vbo: u32,
    failed: bool,
    /// the pictures are painted: the box to lay them into (clip space) and whether there is a near part
    laid: Option<([f32; 4], bool)>,
    /// pixels of the last frame's cloud picture
    pub pixels: u32,
}

fn compile(vs_path: &str, fs_path: &str) -> Result<u32, String> {
    let p = gl::create_program();
    for (kind, path) in [(gl::VERTEX_SHADER, vs_path), (gl::FRAGMENT_SHADER, fs_path)] {
        let src = rg_shader::stage(path, "")?.src;
        let s = gl::create_shader(kind);
        gl::shader_source(s, &src);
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

/// The cloud picture's size for a view of `w` x `h` pixels at `res` of them a side.
pub fn picture(w: f32, h: f32, res: f32) -> (i32, i32) {
    let res = res.clamp(0.1, 1.0);
    (((w * res).ceil() as i32).clamp(1, 4096), ((h * res).ceil() as i32).clamp(1, 4096))
}

impl Clouds {
    /// The frame's (or the eye's) cloud layer: scene3d.rs `cloudv`. Used by the next
    /// `render` or `render_eye` only.
    pub fn set(&mut self, desc: &[f32]) {
        self.desc.clear();
        if desc.len() >= DESC {
            self.desc.extend_from_slice(&desc[..DESC]);
        }
    }

    pub fn clear(&mut self) {
        self.desc.clear();
        self.laid = None;
    }

    /// Where in the scene's triangles (a corner index) the clouds are laid.
    pub fn at(&self) -> usize {
        self.desc.first().map(|x| x.max(0.0) as usize / 6).unwrap_or(0)
    }

    /// Whether `prepare` left pictures to lay.
    pub fn pending(&self) -> bool {
        self.laid.is_some()
    }

    fn init(&mut self, err: &mut String) -> bool {
        if self.march != 0 {
            return true;
        }
        if self.failed {
            return false;
        }
        let made = compile("clouds/quad.vs", "clouds/march.fs").and_then(|m| compile("clouds/quad.vs", "clouds/lay.fs").map(|l| (m, l)));
        let (march, lay) = match made {
            Ok(p) => p,
            Err(e) => {
                rg_shader::report(&e);
                *err = e;
                self.failed = true;
                return false;
            }
        };
        self.march = march;
        self.lay = lay;
        self.locs = UNIFORMS.iter().map(|(name, _, _)| gl::uniform_location(march, name)).collect();
        self.par2 = gl::uniform_location(march, "u_par2");
        self.par3 = gl::uniform_location(march, "u_par3");
        gl::use_program(march);
        gl::uniform1i(gl::uniform_location(march, "u_map"), 0);
        gl::uniform1i(gl::uniform_location(march, "u_noise"), 1);
        gl::use_program(lay);
        gl::uniform1i(gl::uniform_location(lay, "u_near"), 0);
        gl::uniform1i(gl::uniform_location(lay, "u_far"), 1);
        gl::uniform1i(gl::uniform_location(lay, "u_depth"), 2);
        self.lay_mode = gl::uniform_location(lay, "u_mode");
        self.lay_locs = UNIFORMS[..LAY_UNIFORMS].iter().map(|(name, _, _)| gl::uniform_location(lay, name)).collect();
        self.lay_par3 = gl::uniform_location(lay, "u_par3");
        // the noise: where the clouds stand (2D) and their billows (3D), both repeating
        gl::pixel_store(gl::UNPACK_ALIGNMENT, 1);
        gl::active_texture(gl::TEXTURE0);
        self.map = gl::create_texture();
        gl::bind_texture(gl::TEXTURE_2D, self.map);
        gl::tex_image(256, 256, Some(&cloudnoise::map(256)));
        gl::generate_mipmap(gl::TEXTURE_2D);
        gl::tex_parameter(gl::TEXTURE_MIN_FILTER, gl::LINEAR_MIPMAP_LINEAR);
        gl::tex_parameter(gl::TEXTURE_MAG_FILTER, gl::LINEAR);
        gl::tex_parameter(gl::TEXTURE_WRAP_S, gl::REPEAT);
        gl::tex_parameter(gl::TEXTURE_WRAP_T, gl::REPEAT);
        gl::bind_texture(gl::TEXTURE_2D, 0);
        self.noise = gl::create_texture();
        gl::bind_texture(gl::TEXTURE_3D, self.noise);
        gl::tex_image_3d(64, &cloudnoise::volume(64));
        gl::generate_mipmap(gl::TEXTURE_3D);
        gl::tex_parameter_at(gl::TEXTURE_3D, gl::TEXTURE_MIN_FILTER, gl::LINEAR_MIPMAP_NEAREST);
        gl::tex_parameter_at(gl::TEXTURE_3D, gl::TEXTURE_MAG_FILTER, gl::LINEAR);
        for wrap in [gl::TEXTURE_WRAP_S, gl::TEXTURE_WRAP_T, gl::TEXTURE_WRAP_R] {
            gl::tex_parameter_at(gl::TEXTURE_3D, wrap, gl::REPEAT);
        }
        gl::bind_texture(gl::TEXTURE_3D, 0);
        self.vao = gl::create_vertex_array();
        gl::bind_vertex_array(self.vao);
        self.vbo = gl::create_buffer();
        gl::bind_buffer(gl::ARRAY_BUFFER, self.vbo);
        gl::enable_attrib(0);
        gl::attrib_pointer(0, 2, gl::FLOAT, false, 16, 0);
        gl::enable_attrib(1);
        gl::attrib_pointer(1, 2, gl::FLOAT, false, 16, 8);
        gl::bind_vertex_array(0);
        true
    }

    /// The three pictures, `w` x `h`.
    fn target(&mut self, w: i32, h: i32) -> bool {
        if self.fbo != 0 && self.w == w && self.h == h {
            return true;
        }
        if self.fbo != 0 {
            for t in self.tex {
                gl::delete_texture(t);
            }
            gl::delete_framebuffer(self.fbo);
        }
        self.fbo = gl::create_framebuffer();
        gl::bind_framebuffer(self.fbo);
        gl::active_texture(gl::TEXTURE0);
        for i in 0..3 {
            self.tex[i] = gl::create_texture();
            gl::bind_texture(gl::TEXTURE_2D, self.tex[i]);
            gl::tex_image(w, h, None);
            // (the depth is read whole: lay.fs)
            let f = if i == 2 { gl::NEAREST } else { gl::LINEAR };
            gl::tex_parameter(gl::TEXTURE_MIN_FILTER, f);
            gl::tex_parameter(gl::TEXTURE_MAG_FILTER, f);
            gl::tex_parameter(gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE);
            gl::tex_parameter(gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE);
            gl::framebuffer_texture_at(i as u32, self.tex[i]);
        }
        gl::draw_buffers(3);
        gl::bind_texture(gl::TEXTURE_2D, 0);
        self.w = w;
        self.h = h;
        if !gl::framebuffer_ok() {
            gl::delete_framebuffer(self.fbo);
            self.fbo = 0;
            return false;
        }
        true
    }

    fn quad(&self, clip: [f32; 4]) {
        let [x0, y0, x1, y1] = clip;
        let v: [f32; 24] = [x0, y0, 0.0, 0.0, x1, y0, 1.0, 0.0, x1, y1, 1.0, 1.0, x0, y0, 0.0, 0.0, x1, y1, 1.0, 1.0, x0, y1, 0.0, 1.0];
        gl::bind_vertex_array(self.vao);
        gl::bind_buffer(gl::ARRAY_BUFFER, self.vbo);
        let b = unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, 96) };
        gl::buffer_data(gl::ARRAY_BUFFER, b, gl::STREAM_DRAW);
        gl::draw_arrays(gl::TRIANGLES, 0, 6);
    }

    /// Paints the clouds' pictures. `xf`: units to clip space as the frame's;
    /// `w` x `h`: the frame's (the eye's) pixels. Leaves its own framebuffer
    /// bound and the depth test, blending and scissor off: the frame sets its
    /// state after this. Returns the draw calls.
    pub fn prepare(&mut self, xf: [f32; 4], w: i32, h: i32, err: &mut String) -> u32 {
        self.laid = None;
        self.pixels = 0;
        if self.desc.len() < DESC || w < 1 || h < 1 || self.desc[45] <= 0.0 || !self.init(err) {
            return 0;
        }
        let d = std::mem::take(&mut self.desc);
        // the view's box in pixels: its units (0..W, 0..H) through xf
        let (vw, vh) = (d[12] * xf[0].abs() * 0.5 * w as f32, d[13] * xf[1].abs() * 0.5 * h as f32);
        let (tw, th) = picture(vw, vh, d[1]);
        if !self.target(tw, th) {
            if err.is_empty() {
                *err = "clouds: no framebuffer with three pictures".to_string();
            }
            self.failed = true;
            self.march = 0;
            self.desc = d;
            return 0;
        }
        gl::bind_framebuffer(self.fbo);
        gl::viewport(0, 0, tw, th);
        gl::disable(gl::SCISSOR_TEST);
        gl::disable(gl::STENCIL_TEST);
        gl::disable(gl::CULL_FACE);
        gl::disable(gl::BLEND);
        gl::disable(gl::DEPTH_TEST);
        gl::depth_mask(false);
        gl::color_mask(true);
        gl::use_program(self.march);
        for ((_, at, n), l) in UNIFORMS.iter().zip(self.locs.iter()) {
            gl::uniformn(*l, &d[*at..*at + *n]);
        }
        // haze, shadows, steps, split | the depth's near and far, dither, the high layer's amount
        gl::uniformn(self.par2, &[d[46], d[47], d[2], d[48]]);
        gl::uniformn(self.par3, &[d[49], d[50], d[51], d[52]]);
        gl::active_texture(gl::TEXTURE0 + 1);
        gl::bind_texture(gl::TEXTURE_3D, self.noise);
        gl::active_texture(gl::TEXTURE0);
        gl::bind_texture(gl::TEXTURE_2D, self.map);
        self.quad([-1.0, -1.0, 1.0, 1.0]);
        gl::bind_texture(gl::TEXTURE_2D, 0);
        gl::active_texture(gl::TEXTURE0 + 1);
        gl::bind_texture(gl::TEXTURE_3D, 0);
        gl::active_texture(gl::TEXTURE0);
        gl::bind_vertex_array(0);
        gl::depth_mask(true);
        self.pixels = (tw * th) as u32;
        // units (0, H) is the picture's bottom left, (W, 0) its top right
        self.laid = Some(([xf[2], d[13] * xf[1] + xf[3], d[12] * xf[0] + xf[2], xf[3]], d[48] > 0.0));
        self.desc = d;
        1
    }

    /// Lays the prepared pictures into the bound framebuffer (the frame's
    /// viewport and scissor): the far part depth-tested, the near part over
    /// everything; no depth is written. Leaves the program, the vertex array
    /// and textures 0 to 2 changed and the depth mask off. Returns the draw calls.
    pub fn lay(&mut self) -> u32 {
        let Some((clip, near)) = self.laid.take() else { return 0 };
        gl::enable(gl::BLEND);
        gl::blend_func(gl::ONE, gl::ONE_MINUS_SRC_ALPHA);
        gl::enable(gl::DEPTH_TEST);
        gl::depth_func(gl::LEQUAL);
        gl::depth_mask(false);
        gl::use_program(self.lay);
        for i in 0..3u32 {
            gl::active_texture(gl::TEXTURE0 + i);
            gl::bind_texture(gl::TEXTURE_2D, self.tex[i as usize]);
        }
        // the shadows on the ground first (the clouds go over them)
        let d = &self.desc;
        let shadows = d.len() >= DESC && d[47] > 0.0;
        if shadows {
            for ((_, at, n), l) in UNIFORMS[..LAY_UNIFORMS].iter().zip(self.lay_locs.iter()) {
                gl::uniformn(*l, &d[*at..*at + *n]);
            }
            gl::uniformn(self.lay_par3, &[d[49], d[50], 0.0, 0.0]);
            gl::uniform1f(self.lay_mode, 2.0);
            self.quad(clip);
        }
        gl::uniform1f(self.lay_mode, 0.0);
        self.quad(clip);
        if near {
            gl::uniform1f(self.lay_mode, 1.0);
            self.quad(clip);
        }
        for i in (0..3u32).rev() {
            gl::active_texture(gl::TEXTURE0 + i);
            gl::bind_texture(gl::TEXTURE_2D, 0);
        }
        // (used once: the next frame sets its own)
        self.desc.clear();
        1 + near as u32 + shadows as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_uniforms_fill_the_description() {
        // every float from the camera (3) to the spots' end is one uniform's, except
        // the ones `prepare` packs itself (46..53)
        let mut used = vec![false; DESC];
        for (_, at, n) in UNIFORMS.iter() {
            for k in *at..*at + *n {
                assert!(!used[k], "{} twice", k);
                used[k] = true;
            }
        }
        for (k, u) in used.iter().enumerate() {
            assert_eq!(*u, (3..46).contains(&k) || k >= 53, "{}", k);
        }
    }

    #[test]
    fn a_layer_is_painted_once_and_laid_once() {
        let mut c = Clouds::default();
        let mut err = String::new();
        assert_eq!(c.prepare([0.01, -0.01, -1.0, 1.0], 800, 600, &mut err), 0);
        let mut d = vec![0.0f32; DESC];
        d[1] = 0.5;
        d[12] = 200.0;
        d[13] = 120.0;
        d[45] = 1.0;
        d[48] = 150.0;
        c.set(&d);
        assert_eq!(c.prepare([0.01, -0.01, -1.0, 1.0], 800, 600, &mut err), 1);
        assert!(c.pending());
        // 200 x 120 units are 800 x 360 pixels here: half of them a side
        assert_eq!(c.pixels, 400 * 180);
        assert_eq!(c.lay(), 2);
        assert!(!c.pending());
        assert_eq!(c.lay(), 0);
        assert_eq!(picture(1000.0, 500.0, 0.25), (250, 125));
    }
}
