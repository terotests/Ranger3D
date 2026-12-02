// SPDX-License-Identifier: AGPL-3.0-or-later
//! Out-of-focus objects (rg.three `blur`, rg_engine scene3d.rs `btris` and
//! `blurs`). Each level (objects about as soft as each other) is painted
//! into a small picture of its own, only as big as its box on the screen and
//! coarser the softer it is, blurred there (a Gaussian, across then down) and
//! laid over the scene's solid triangles at one depth, so sharp things in
//! front of it stay in front. Nothing else of the frame is touched: the sharp
//! objects keep the frame's own smooth edges, and a blur costs by the pixels
//! its objects cover, not by the screen (a VR eye's two million pixels).
//!
//! The pictures are painted before the frame's own framebuffer is taken
//! into use (`prepare`), since changing framebuffers in the middle of a frame is
//! what a phone's or a headset's GPU does slowest.

use crate::gl;

const BLUR_VS: &str = "#version 300 es
layout(location = 0) in vec2 p;
layout(location = 1) in vec2 uv;
uniform float depth;
out vec2 t;
void main() { t = uv; gl_Position = vec4(p, depth * 2.0 - 1.0, 1.0); }";

/// (highp: a picture's texel is finer than a mediump coordinate can tell on a phone's GPU)
/// One way of the Gaussian (`dir`: a texel that way): the middle texel weighed
/// `w0`, then up to four taps each side at `off` texels weighed `wt`
/// (`taps`: each tap falls between two texels and the texture's own
/// smoothing mixes them in the right shares, so one fetch does two texels'
/// work), kept inside `lim` (the level's part of the picture).
const BLUR_FS: &str = "#version 300 es
precision highp float;
uniform sampler2D tex;
uniform vec2 dir;
uniform float w0;
uniform vec4 off;
uniform vec4 wt;
uniform vec4 lim;
in vec2 t;
out vec4 o;
void main() {
  vec4 a = w0 * texture(tex, t);
  for (int i = 0; i < 4; i++) {
    if (wt[i] <= 0.0) break;
    vec2 d = dir * off[i];
    a += wt[i] * (texture(tex, clamp(t + d, lim.xy, lim.zw)) + texture(tex, clamp(t - d, lim.xy, lim.zw)));
  }
  o = a;
}";

/// The Gaussian of sigma `sg` texels as the blur's taps: the middle weight,
/// then four (offset, weight) each side, weights summing to 1 with both
/// sides. Out to 3 sigma: up to 8 texels each side two texels a tap (exact:
/// a tap between texels i and i+1 at the point that gives each its share);
/// wider ones (only when the picture's coarseness runs out) four taps three
/// quarters of a sigma apart.
pub fn taps(sg: f32) -> (f32, [f32; 4], [f32; 4]) {
    let sg = sg.max(0.05);
    let g = |x: f32| (-0.5 * x * x / (sg * sg)).exp();
    let reach = (3.0 * sg).ceil().max(1.0);
    let (mut off, mut wt) = ([0f32; 4], [0f32; 4]);
    if reach <= 8.0 {
        let r = reach as i32;
        for k in 0..4usize {
            let (a, b) = (2 * k as i32 + 1, 2 * k as i32 + 2);
            if a > r {
                break;
            }
            let (ga, gb) = (g(a as f32), if b <= r { g(b as f32) } else { 0.0 });
            wt[k] = ga + gb;
            off[k] = (a as f32 * ga + b as f32 * gb) / wt[k];
        }
    } else {
        for k in 0..4 {
            off[k] = 0.75 * sg * (k as f32 + 1.0);
            wt[k] = g(off[k]);
        }
    }
    let w0 = 1.0;
    let sum = w0 + 2.0 * wt.iter().sum::<f32>();
    for w in wt.iter_mut() {
        *w /= sum;
    }
    (w0 / sum, off, wt)
}

/// Laying a level's picture: kept half a texel inside its own part (`lim`).
/// The picture is bigger than the part a level uses (grown, never shrunk) and
/// holds the last larger painting past it; the smoothing at the part's top and
/// right edges mixed that in as a sharp line (in a headset each eye paints its
/// own size: Solar Pilot's launch, 2026-12-02, a white L at the blurred pad).
const COPY_FS: &str = "#version 300 es
precision highp float;
uniform sampler2D tex;
uniform vec4 lim;
in vec2 t;
out vec4 o;
void main() { o = texture(tex, clamp(t, lim.xy, lim.zw)); }";

/// A level's two pictures (the blur goes from one to the other and back).
#[derive(Default)]
struct Target {
    tex: [u32; 2],
    fbo: [u32; 2],
    depth: u32,
    w: i32,
    h: i32,
}

/// A level painted and blurred, to lay into the frame: its box in clip space,
/// the part of its picture, its depth.
struct Laid {
    target: usize,
    clip: [f32; 4],
    uv: [f32; 2],
    /// the part's texel centres at its edges (u0, v0, u1, v1)
    lim: [f32; 4],
    depth: f32,
}

#[derive(Default)]
pub struct Blur {
    tris: Vec<f32>,
    desc: Vec<f32>,
    targets: Vec<Target>,
    laid: Vec<Laid>,
    blur: u32,
    blur_loc: [i32; 6],
    copy: u32,
    copy_depth: i32,
    copy_lim: i32,
    vao: u32,
    vbo: u32,
    quad_vao: u32,
    quad_vbo: u32,
    failed: bool,
    /// pixels painted for the last frame's blurs (pictures, both ways of the blur, laying)
    pub pixels: u32,
}

/// The picture is this many times coarser than the screen: the softer, the
/// coarser. Half size already from a sigma of one pixel: a level can be as big
/// as the screen (roads seen from above), and at full size its three passes
/// over a VR eye cost more than the rest of the frame (Quest, 2026-11-29: the
/// launch's climb at 49-56 frames a second while the roads were a little soft).
pub fn coarse(sigma_px: f32) -> i32 {
    if sigma_px < 1.0 {
        1
    } else if sigma_px < 4.0 {
        2
    } else {
        4
    }
}

/// A level's box in pixels (from the bottom left of a view `w` x `h`), grown by the
/// blur's reach, cut to the view and widened to whole texels of `k` pixels:
/// x, y, texels across, texels up. None: nothing of it is in view.
pub fn level_box(x0: f32, y0: f32, x1: f32, y1: f32, sigma_px: f32, k: i32, w: i32, h: i32) -> Option<[i32; 4]> {
    let m = sigma_px * 3.0 + 2.0;
    let (ax, ay) = ((x0 - m).floor().max(0.0), (y0 - m).floor().max(0.0));
    let (bx, by) = ((x1 + m).ceil().min(w as f32), (y1 + m).ceil().min(h as f32));
    if bx <= ax || by <= ay {
        return None;
    }
    let tw = (((bx - ax) / k as f32).ceil() as i32).max(1);
    let th = (((by - ay) / k as f32).ceil() as i32).max(1);
    Some([ax as i32, ay as i32, tw, th])
}

impl Blur {
    /// The frame's (or the eye's) out-of-focus triangles and their levels:
    /// scene3d.rs `btris` and `blurs`. Used by the next `render` or `render_eye` only.
    pub fn set(&mut self, tris: &[f32], desc: &[f32]) {
        self.tris.clear();
        self.desc.clear();
        if desc.len() >= 10 && tris.len() >= 18 {
            self.tris.extend_from_slice(tris);
            self.desc.extend_from_slice(desc);
        }
    }

    pub fn clear(&mut self) {
        self.tris.clear();
        self.desc.clear();
        self.laid.clear();
    }

    /// Where in the scene's triangles (a corner index) the levels are laid.
    pub fn at(&self) -> usize {
        self.desc.first().map(|x| x.max(0.0) as usize / 6).unwrap_or(0)
    }

    /// Whether `prepare` left levels to lay.
    pub fn pending(&self) -> bool {
        !self.laid.is_empty()
    }

    fn init(&mut self, err: &mut String) -> bool {
        if self.blur != 0 {
            return true;
        }
        if self.failed {
            return false;
        }
        self.blur = crate::program(BLUR_VS, BLUR_FS, err);
        self.copy = crate::program(BLUR_VS, COPY_FS, err);
        if self.blur == 0 || self.copy == 0 {
            self.blur = 0;
            self.failed = true;
            return false;
        }
        self.blur_loc = ["dir", "w0", "lim", "depth", "off", "wt"].map(|n| gl::uniform_location(self.blur, n));
        self.copy_depth = gl::uniform_location(self.copy, "depth");
        self.copy_lim = gl::uniform_location(self.copy, "lim");
        // the levels' triangles, as the scene's (x y | depth | r g b)
        self.vao = gl::create_vertex_array();
        gl::bind_vertex_array(self.vao);
        self.vbo = gl::create_buffer();
        gl::bind_buffer(gl::ARRAY_BUFFER, self.vbo);
        for (i, n, off) in [(0u32, 2, 0usize), (1, 1, 8), (2, 3, 12)] {
            gl::enable_attrib(i);
            gl::attrib_pointer(i, n, gl::FLOAT, false, 24, off);
        }
        self.quad_vao = gl::create_vertex_array();
        gl::bind_vertex_array(self.quad_vao);
        self.quad_vbo = gl::create_buffer();
        gl::bind_buffer(gl::ARRAY_BUFFER, self.quad_vbo);
        gl::enable_attrib(0);
        gl::attrib_pointer(0, 2, gl::FLOAT, false, 16, 0);
        gl::enable_attrib(1);
        gl::attrib_pointer(1, 2, gl::FLOAT, false, 16, 8);
        gl::bind_vertex_array(0);
        true
    }

    /// Level `i`'s pictures, at least `w` x `h` (grown in steps, never shrunk).
    fn target(&mut self, i: usize, w: i32, h: i32) -> bool {
        while self.targets.len() <= i {
            self.targets.push(Target::default());
        }
        let t = &mut self.targets[i];
        if t.w >= w && t.h >= h && t.fbo[0] != 0 {
            return true;
        }
        if t.fbo[0] != 0 {
            for k in 0..2 {
                gl::delete_texture(t.tex[k]);
                gl::delete_framebuffer(t.fbo[k]);
            }
            gl::delete_renderbuffer(t.depth);
        }
        let (w, h) = (((w.max(t.w) + 63) / 64) * 64, ((h.max(t.h) + 63) / 64) * 64);
        let mut ok = true;
        for k in 0..2 {
            t.tex[k] = gl::create_texture();
            gl::bind_texture(gl::TEXTURE_2D, t.tex[k]);
            gl::tex_image(w, h, None);
            gl::tex_parameter(gl::TEXTURE_MIN_FILTER, gl::LINEAR);
            gl::tex_parameter(gl::TEXTURE_MAG_FILTER, gl::LINEAR);
            gl::tex_parameter(gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE);
            gl::tex_parameter(gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE);
            t.fbo[k] = gl::create_framebuffer();
            gl::bind_framebuffer(t.fbo[k]);
            gl::framebuffer_texture(t.tex[k]);
            if k == 0 {
                t.depth = gl::create_depth_stencil(w, h);
            }
            ok = ok && gl::framebuffer_ok();
        }
        t.w = w;
        t.h = h;
        ok
    }

    fn quad(&self, clip: [f32; 4], uv: [f32; 2]) {
        let [x0, y0, x1, y1] = clip;
        let v: [f32; 24] = [x0, y0, 0.0, 0.0, x1, y0, uv[0], 0.0, x1, y1, uv[0], uv[1], x0, y0, 0.0, 0.0, x1, y1, uv[0], uv[1], x0, y1, 0.0, uv[1]];
        gl::bind_vertex_array(self.quad_vao);
        gl::bind_buffer(gl::ARRAY_BUFFER, self.quad_vbo);
        let b = unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, 96) };
        gl::buffer_data(gl::ARRAY_BUFFER, b, gl::STREAM_DRAW);
        gl::draw_arrays(gl::TRIANGLES, 0, 6);
    }

    /// Paints and blurs the levels into their pictures. `tris_prog` and
    /// `tris_xf`: the scene's triangle program; `xf`: units to clip space as
    /// the frame's; `w` x `h`: the frame's (the eye's) pixels. Leaves its own
    /// framebuffer bound and the depth test, blending and scissor off: the
    /// frame sets its state after this. Returns the draw calls.
    pub fn prepare(&mut self, tris_prog: u32, tris_xf: i32, xf: [f32; 4], w: i32, h: i32, err: &mut String) -> u32 {
        self.laid.clear();
        self.pixels = 0;
        let n = self.desc.get(1).map(|x| *x as usize).unwrap_or(0);
        if n == 0 || self.desc.len() < 2 + n * 8 || w < 1 || h < 1 || !self.init(err) {
            return 0;
        }
        let mut calls = 0;
        gl::bind_vertex_array(self.vao);
        gl::bind_buffer(gl::ARRAY_BUFFER, self.vbo);
        let tb = unsafe { std::slice::from_raw_parts(self.tris.as_ptr() as *const u8, self.tris.len() * 4) };
        gl::buffer_data(gl::ARRAY_BUFFER, tb, gl::STREAM_DRAW);
        gl::disable(gl::SCISSOR_TEST);
        gl::disable(gl::STENCIL_TEST);
        gl::disable(gl::CULL_FACE);
        gl::disable(gl::BLEND);
        gl::color_mask(true);
        gl::active_texture(gl::TEXTURE0);
        let (wf, hf) = (w as f32, h as f32);
        // units to pixels from the bottom left
        let px = |x: f32| (x * xf[0] + xf[2] + 1.0) * 0.5 * wf;
        let py = |y: f32| (y * xf[1] + xf[3] + 1.0) * 0.5 * hf;
        for i in 0..n {
            let mut d = [0f32; 8];
            d.copy_from_slice(&self.desc[2 + i * 8..10 + i * 8]);
            let (from, to) = ((d[0].max(0.0) as usize / 6).min(self.tris.len() / 6), (d[1].max(0.0) as usize / 6).min(self.tris.len() / 6));
            let sigma = (d[2] * xf[0].abs() * 0.5 * wf).clamp(0.3, 64.0);
            let (ax, bx) = (px(d[4]).min(px(d[6])), px(d[4]).max(px(d[6])));
            let (ay, by) = (py(d[5]).min(py(d[7])), py(d[5]).max(py(d[7])));
            let k = coarse(sigma);
            let Some([x, y, tw, th]) = level_box(ax, ay, bx, by, sigma, k, w, h) else { continue };
            if to <= from || !self.target(i, tw, th) {
                continue;
            }
            let t = &self.targets[i];
            let (bw, bh) = ((tw * k) as f32, (th * k) as f32);
            // the level's triangles into its box
            gl::bind_framebuffer(t.fbo[0]);
            gl::viewport(0, 0, tw, th);
            gl::enable(gl::SCISSOR_TEST);
            gl::scissor(0, 0, tw, th);
            gl::depth_mask(true);
            gl::clear_color(0.0, 0.0, 0.0, 0.0);
            gl::clear_depth(1.0);
            gl::clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT);
            gl::enable(gl::DEPTH_TEST);
            gl::depth_func(gl::LEQUAL);
            gl::use_program(tris_prog);
            gl::uniform4f(tris_xf, xf[0] * wf / bw, xf[1] * hf / bh, (xf[2] + 1.0) * wf / bw - 2.0 * x as f32 / bw - 1.0, (xf[3] + 1.0) * hf / bh - 2.0 * y as f32 / bh - 1.0);
            gl::bind_vertex_array(self.vao);
            gl::draw_arrays(gl::TRIANGLES, from as i32, (to - from) as i32);
            // (its depth is not wanted again: a tiled GPU need not write it out)
            gl::invalidate(false, true);
            // blurred across into the other picture, then down back into the first
            gl::disable(gl::DEPTH_TEST);
            gl::depth_mask(false);
            gl::use_program(self.blur);
            let uv = [tw as f32 / t.w as f32, th as f32 / t.h as f32];
            let (w0, off, wt) = taps(sigma / k as f32);
            gl::uniform1f(self.blur_loc[1], w0);
            gl::uniform4f(self.blur_loc[4], off[0], off[1], off[2], off[3]);
            gl::uniform4f(self.blur_loc[5], wt[0], wt[1], wt[2], wt[3]);
            gl::uniform4f(self.blur_loc[2], 0.5 / t.w as f32, 0.5 / t.h as f32, uv[0] - 0.5 / t.w as f32, uv[1] - 0.5 / t.h as f32);
            gl::uniform1f(self.blur_loc[3], 0.5);
            for pass in 0..2 {
                gl::bind_framebuffer(t.fbo[1 - pass]);
                // (only the level's part is painted: the rest of the picture is kept, not invalidated)
                if pass == 1 {
                    gl::invalidate(false, true);
                }
                gl::bind_texture(gl::TEXTURE_2D, t.tex[pass]);
                if pass == 0 {
                    gl::uniformn(self.blur_loc[0], &[1.0 / t.w as f32, 0.0]);
                } else {
                    gl::uniformn(self.blur_loc[0], &[0.0, 1.0 / t.h as f32]);
                }
                self.quad([-1.0, -1.0, 1.0, 1.0], uv);
            }
            calls += 3;
            self.pixels += (tw * th * 3) as u32 + (bw * bh) as u32;
            self.laid.push(Laid {
                target: i,
                // (to the last texels' middles: nothing past the part is ever sampled)
                clip: [2.0 * x as f32 / wf - 1.0, 2.0 * y as f32 / hf - 1.0, 2.0 * (x as f32 + bw - 0.5 * k as f32) / wf - 1.0, 2.0 * (y as f32 + bh - 0.5 * k as f32) / hf - 1.0],
                uv: [uv[0] - 0.5 / t.w as f32, uv[1] - 0.5 / t.h as f32],
                lim: [0.5 / t.w as f32, 0.5 / t.h as f32, uv[0] - 0.5 / t.w as f32, uv[1] - 0.5 / t.h as f32],
                depth: d[3].clamp(0.0, 1.0),
            });
        }
        gl::disable(gl::SCISSOR_TEST);
        gl::bind_texture(gl::TEXTURE_2D, 0);
        gl::bind_vertex_array(0);
        calls
    }

    /// Lays the prepared levels into the bound framebuffer (the frame's
    /// viewport and scissor), far ones first, depth-tested but writing no
    /// depth. Leaves the program, the vertex array and texture 0 changed and
    /// the depth mask off. Returns the draw calls.
    pub fn lay(&mut self) -> u32 {
        if self.laid.is_empty() {
            return 0;
        }
        gl::enable(gl::BLEND);
        gl::blend_func(gl::ONE, gl::ONE_MINUS_SRC_ALPHA);
        gl::enable(gl::DEPTH_TEST);
        gl::depth_func(gl::LEQUAL);
        gl::depth_mask(false);
        gl::use_program(self.copy);
        gl::active_texture(gl::TEXTURE0);
        let laid = std::mem::take(&mut self.laid);
        for l in laid.iter() {
            gl::uniform1f(self.copy_depth, l.depth);
            gl::uniform4f(self.copy_lim, l.lim[0], l.lim[1], l.lim[2], l.lim[3]);
            gl::bind_texture(gl::TEXTURE_2D, self.targets[l.target].tex[0]);
            self.quad(l.clip, l.uv);
        }
        // (used once: the next frame sets its own)
        self.tris.clear();
        self.desc.clear();
        laid.len() as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_softer_level_gets_a_coarser_picture() {
        assert_eq!(coarse(0.6), 1);
        assert_eq!(coarse(1.5), 2);
        assert_eq!(coarse(3.9), 2);
        assert_eq!(coarse(6.0), 4);
    }

    #[test]
    fn the_taps_are_a_gaussian_of_the_sigma_asked() {
        for sg in [0.4f32, 0.8, 1.2, 2.0, 2.6, 4.0, 9.0] {
            let (w0, off, wt) = taps(sg);
            let sum = w0 + 2.0 * wt.iter().sum::<f32>();
            assert!((sum - 1.0).abs() < 1e-5, "{} {}", sg, sum);
            // the spread (each tap stands for two texels: its own offset is their
            // weighted middle, so its square undercounts by at most a quarter texel each)
            let var: f32 = (0..4).map(|k| 2.0 * wt[k] * off[k] * off[k]).sum();
            assert!((var.sqrt() - sg).abs() < 0.25 + 0.03 * sg, "{} {}", sg, var.sqrt());
            assert!((1..4).all(|k| wt[k] == 0.0 || off[k] > off[k - 1]), "{:?}", off);
        }
        // a small sigma needs few taps: 1.2 texels out to 4, two taps a side
        let (_, _, wt) = taps(1.2);
        assert!(wt[0] > 0.0 && wt[1] > 0.0 && wt[2] == 0.0, "{:?}", wt);
    }

    #[test]
    fn a_level_box_grows_by_the_blur_and_stays_in_view() {
        // 100..200 px, sigma 4 at half size: 14 px more each way
        assert_eq!(level_box(100.0, 100.0, 200.0, 200.0, 4.0, 2, 1000, 1000), Some([86, 86, 64, 64]));
        // cut at the view's edges
        assert_eq!(level_box(-50.0, 990.0, 10.0, 1200.0, 1.0, 1, 1000, 1000), Some([0, 985, 15, 15]));
        // all of it outside
        assert_eq!(level_box(1100.0, 0.0, 1200.0, 50.0, 2.0, 2, 1000, 1000), None);
    }
}
