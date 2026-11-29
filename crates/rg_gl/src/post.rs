// SPDX-License-Identifier: AGPL-3.0-or-later
//! The screen passes after the 3D layer (rg.three("scene", { post }),
//! rg3d scene3d.rs `Post`): bloom, exposure, ACES tone mapping and a
//! vignette.
//!
//! With any of them on, the 3D layer is drawn into a picture of its own the
//! size of the surface (cleared see-through, with its own depth) instead of
//! straight into the frame. Then:
//!
//! ```text
//!  scene ─bright─► ½ ─down─► ¼ ─down─► ⅛ …  (what is brighter than the threshold)
//!                  ½ ◄─up+── ¼ ◄─up+── ⅛ …  (each level adds the coarser one, a tent)
//!  frame ◄─final── scene + ½ × intensity, × exposure, tone mapped, vignette
//! ```
//!
//! The 2D drawn before the layer stays under it and the 2D after it on top,
//! untouched. Every bloom level is half the one before, so the chain costs
//! about a third of one full-screen pass; the final pass is one full-screen
//! pass. (A phone's or headset's GPU is limited by pixels written: keep the
//! radius small there.) The picture has no multisampling: a scene with
//! passes loses the surface's MSAA edges.

use crate::gl;

/// A full-screen triangle from gl_VertexID: no buffers.
const VS: &str = "#version 300 es
out vec2 t;
void main() {
  vec2 p = vec2(float((gl_VertexID & 1) << 2) - 1.0, float((gl_VertexID & 2) << 1) - 1.0);
  t = p * 0.5 + 0.5;
  gl_Position = vec4(p, 0.0, 1.0);
}";

/// The scene's bright part at half size: four taps (a box over 4×4 texels by
/// the texture's own smoothing), each kept by how far it is over the
/// threshold (softened over the knee). The scene is premultiplied.
const BRIGHT_FS: &str = "#version 300 es
precision highp float;
uniform sampler2D tex;
uniform vec2 px;
uniform vec4 th;   // threshold, knee, exposure, 0
in vec2 t;
out vec4 o;
vec3 keep(vec3 c) {
  c *= th.z;
  float l = max(c.r, max(c.g, c.b));
  float k = max(th.y, 1e-4);
  float s = clamp(l - th.x + k, 0.0, 2.0 * k);
  s = s * s / (4.0 * k);
  float w = max(s, l - th.x) / max(l, 1e-4);
  return c * w;
}
void main() {
  vec3 a = keep(texture(tex, t + px * vec2(-1.0, -1.0)).rgb) + keep(texture(tex, t + px * vec2(1.0, -1.0)).rgb)
         + keep(texture(tex, t + px * vec2(-1.0, 1.0)).rgb) + keep(texture(tex, t + px * vec2(1.0, 1.0)).rgb);
  o = vec4(a * 0.25, 1.0);
}";

/// Down a level: the middle and four diagonal taps (dual filter).
const DOWN_FS: &str = "#version 300 es
precision highp float;
uniform sampler2D tex;
uniform vec2 px;
in vec2 t;
out vec4 o;
void main() {
  vec3 a = texture(tex, t).rgb * 4.0;
  a += texture(tex, t + px * vec2(-1.0, -1.0)).rgb + texture(tex, t + px * vec2(1.0, -1.0)).rgb;
  a += texture(tex, t + px * vec2(-1.0, 1.0)).rgb + texture(tex, t + px * vec2(1.0, 1.0)).rgb;
  o = vec4(a * 0.125, 1.0);
}";

/// Up a level: a tent over the coarser level, added (blend ONE, ONE).
const UP_FS: &str = "#version 300 es
precision highp float;
uniform sampler2D tex;
uniform vec2 px;
in vec2 t;
out vec4 o;
void main() {
  vec3 a = texture(tex, t).rgb * 4.0;
  a += (texture(tex, t + vec2(px.x, 0.0)).rgb + texture(tex, t - vec2(px.x, 0.0)).rgb
      + texture(tex, t + vec2(0.0, px.y)).rgb + texture(tex, t - vec2(0.0, px.y)).rgb) * 2.0;
  a += texture(tex, t + px).rgb + texture(tex, t - px).rgb
     + texture(tex, t + vec2(px.x, -px.y)).rgb + texture(tex, t + vec2(-px.x, px.y)).rgb;
  o = vec4(a / 16.0, 1.0);
}";

/// The layer back into the frame: the scene (premultiplied) and the bloom,
/// exposure, tone mapping (ACES, Narkowicz's fit) and the vignette; laid
/// over what is under it (blend ONE, ONE_MINUS_SRC_ALPHA).
const FINAL_FS: &str = "#version 300 es
precision highp float;
uniform sampler2D tex;
uniform sampler2D glow;
uniform vec4 k;    // bloom intensity, exposure, tonemap (1), bloom on (1)
uniform vec4 vg;   // vignette amount, softness, aspect, 0
in vec2 t;
out vec4 o;
vec3 aces(vec3 x) { return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0); }
void main() {
  vec4 s = texture(tex, t);
  vec3 c = s.rgb * k.y;
  vec3 b = k.w > 0.5 ? texture(glow, t).rgb * k.x : vec3(0.0);
  float a = s.a;
  if (k.z > 0.5) {
    // the tone curve on the colour, then back to premultiplied
    vec3 u = a > 1e-4 ? c / a : vec3(0.0);
    c = aces(u) * a;
  }
  c += b;
  // the glow spreads over see-through pixels too
  a = clamp(max(a, max(b.r, max(b.g, b.b))), 0.0, 1.0);
  if (vg.x > 0.0) {
    vec2 d = (t - 0.5) * vec2(vg.z, 1.0) * 2.0;
    float r = length(d) / length(vec2(vg.z, 1.0));
    float v = 1.0 - vg.x * smoothstep(1.0 - vg.y, 1.0 + 1e-3, r);
    c *= v;
  }
  o = vec4(c, a);
}";

/// The passes' settings as the 3D layer command carries them (scene3d.rs
/// `Post::extras`): bloom intensity, threshold, knee, radius, tonemap,
/// exposure, vignette, its softness.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub bloom: f32,
    pub threshold: f32,
    pub knee: f32,
    pub radius: u32,
    pub tonemap: bool,
    pub exposure: f32,
    pub vignette: f32,
    pub vsoft: f32,
}

impl Settings {
    /// From the command's extra numbers (version 1), None without them.
    pub fn from_extras(x: &[f32]) -> Option<Settings> {
        if x.len() < 9 || x[0] != 1.0 {
            return None;
        }
        Some(Settings {
            bloom: x[1].max(0.0),
            threshold: x[2],
            knee: x[3],
            radius: (x[4].round() as u32).clamp(1, 6),
            tonemap: x[5] > 0.5,
            exposure: x[6].max(0.0),
            vignette: x[7].clamp(0.0, 1.0),
            vsoft: x[8].clamp(0.01, 1.0),
        })
    }
}

#[derive(Default, Clone, Copy)]
struct Pic {
    tex: u32,
    fbo: u32,
    w: i32,
    h: i32,
}

#[derive(Default)]
pub struct Post {
    progs: [u32; 4],
    // per program: tex, px, th / k, vg, glow
    u: [[i32; 5]; 4],
    failed: bool,
    scene: Pic,
    depth: u32,
    levels: Vec<Pic>,
}

const BRIGHT: usize = 0;
const DOWN: usize = 1;
const UP: usize = 2;
const FINAL: usize = 3;

impl Post {
    pub fn new() -> Post {
        Post::default()
    }

    fn init(&mut self, err: &mut String) -> bool {
        if self.progs[0] != 0 {
            return true;
        }
        if self.failed {
            return false;
        }
        for (i, fs) in [BRIGHT_FS, DOWN_FS, UP_FS, FINAL_FS].iter().enumerate() {
            let p = crate::program(VS, fs, err);
            if p == 0 {
                self.failed = true;
                return false;
            }
            self.progs[i] = p;
            let names = if i == FINAL { ["tex", "glow", "k", "vg", ""] } else { ["tex", "px", "th", "", ""] };
            for (j, n) in names.iter().enumerate() {
                self.u[i][j] = if n.is_empty() { -1 } else { gl::uniform_location(p, n) };
            }
        }
        true
    }

    fn pic(p: &mut Pic, w: i32, h: i32, depth: Option<&mut u32>) -> bool {
        if p.fbo != 0 && p.w == w && p.h == h {
            return true;
        }
        if p.fbo != 0 {
            gl::delete_texture(p.tex);
            gl::delete_framebuffer(p.fbo);
        }
        p.tex = gl::create_texture();
        gl::bind_texture(gl::TEXTURE_2D, p.tex);
        gl::tex_image(w, h, None);
        gl::tex_parameter(gl::TEXTURE_MIN_FILTER, gl::LINEAR);
        gl::tex_parameter(gl::TEXTURE_MAG_FILTER, gl::LINEAR);
        gl::tex_parameter(gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE);
        gl::tex_parameter(gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE);
        p.fbo = gl::create_framebuffer();
        gl::bind_framebuffer(p.fbo);
        gl::framebuffer_texture(p.tex);
        if let Some(d) = depth {
            if *d != 0 {
                gl::delete_renderbuffer(*d);
            }
            *d = gl::create_depth_stencil(w, h);
        }
        p.w = w;
        p.h = h;
        gl::framebuffer_ok()
    }

    /// Takes the layer's picture (w × h, the surface) into use, cleared
    /// see-through; returns its framebuffer, or None when it cannot be made
    /// (the layer is then drawn into the frame as without passes).
    pub fn begin(&mut self, w: i32, h: i32, err: &mut String) -> Option<u32> {
        if w < 2 || h < 2 || !self.init(err) {
            return None;
        }
        let mut d = self.depth;
        let ok = Self::pic(&mut self.scene, w, h, Some(&mut d));
        self.depth = d;
        if !ok {
            return None;
        }
        gl::bind_framebuffer(self.scene.fbo);
        gl::viewport(0, 0, w, h);
        gl::disable(gl::SCISSOR_TEST);
        gl::color_mask(true);
        gl::depth_mask(true);
        gl::stencil_mask(0xff);
        gl::clear_color(0.0, 0.0, 0.0, 0.0);
        gl::clear_depth(1.0);
        gl::clear_stencil(0);
        gl::clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT | gl::STENCIL_BUFFER_BIT);
        Some(self.scene.fbo)
    }

    fn pass(&self, prog: usize, src: u32, px: [f32; 2]) {
        gl::use_program(self.progs[prog]);
        gl::active_texture(gl::TEXTURE0);
        gl::bind_texture(gl::TEXTURE_2D, src);
        gl::uniform1i(self.u[prog][0], 0);
        if self.u[prog][1] >= 0 {
            gl::uniform4f(self.u[prog][1], px[0], px[1], 0.0, 0.0);
        }
        gl::draw_arrays(gl::TRIANGLES, 0, 3);
    }

    /// The passes and the layer laid into framebuffer `fbo` (the frame),
    /// `clip` its scissor (x, y, w, h from the bottom); returns the draw calls.
    pub fn finish(&mut self, s: &Settings, fbo: u32, clip: [i32; 4]) -> u32 {
        let (w, h) = (self.scene.w, self.scene.h);
        let mut calls = 0;
        gl::bind_vertex_array(0);
        gl::disable(gl::DEPTH_TEST);
        gl::disable(gl::STENCIL_TEST);
        gl::disable(gl::SCISSOR_TEST);
        gl::disable(gl::CULL_FACE);
        gl::depth_mask(false);
        gl::color_mask(true);
        let n = if s.bloom > 0.0 { s.radius as usize } else { 0 };
        while self.levels.len() < n {
            self.levels.push(Pic::default());
        }
        let mut ok = true;
        for i in 0..n {
            let (lw, lh) = ((w >> (i + 1)).max(1), (h >> (i + 1)).max(1));
            ok = ok && Self::pic(&mut self.levels[i], lw, lh, None);
        }
        let bloom = n > 0 && ok;
        if bloom {
            // down: the bright part at half size, then each level half the last
            gl::disable(gl::BLEND);
            for i in 0..n {
                let l = self.levels[i];
                gl::bind_framebuffer(l.fbo);
                gl::viewport(0, 0, l.w, l.h);
                if i == 0 {
                    gl::use_program(self.progs[BRIGHT]);
                    gl::uniform4f(self.u[BRIGHT][2], s.threshold, s.knee, s.exposure, 0.0);
                    self.pass(BRIGHT, self.scene.tex, [0.5 / w as f32, 0.5 / h as f32]);
                } else {
                    let p = self.levels[i - 1];
                    self.pass(DOWN, p.tex, [1.0 / p.w as f32, 1.0 / p.h as f32]);
                }
                calls += 1;
            }
            // up: each level adds the coarser one
            gl::enable(gl::BLEND);
            gl::blend_func(gl::ONE, gl::ONE);
            for i in (0..n.saturating_sub(1)).rev() {
                let (l, c) = (self.levels[i], self.levels[i + 1]);
                gl::bind_framebuffer(l.fbo);
                gl::viewport(0, 0, l.w, l.h);
                self.pass(UP, c.tex, [1.0 / c.w as f32, 1.0 / c.h as f32]);
                calls += 1;
            }
        }
        // the layer into the frame
        gl::bind_framebuffer(fbo);
        gl::viewport(0, 0, w, h);
        gl::enable(gl::SCISSOR_TEST);
        gl::scissor(clip[0], clip[1], clip[2], clip[3]);
        gl::enable(gl::BLEND);
        gl::blend_func(gl::ONE, gl::ONE_MINUS_SRC_ALPHA);
        gl::use_program(self.progs[FINAL]);
        gl::active_texture(gl::TEXTURE1);
        gl::bind_texture(gl::TEXTURE_2D, if bloom { self.levels[0].tex } else { self.scene.tex });
        gl::uniform1i(self.u[FINAL][1], 1);
        let fb = if s.bloom > 0.0 { s.bloom * (1.0 + 0.25 * (n as f32 - 1.0)) / n.max(1) as f32 } else { 0.0 };
        gl::uniform4f(self.u[FINAL][2], fb, s.exposure, if s.tonemap { 1.0 } else { 0.0 }, if bloom { 1.0 } else { 0.0 });
        gl::uniform4f(self.u[FINAL][3], s.vignette, s.vsoft, w as f32 / h.max(1) as f32, 0.0);
        gl::active_texture(gl::TEXTURE0);
        gl::bind_texture(gl::TEXTURE_2D, self.scene.tex);
        gl::uniform1i(self.u[FINAL][0], 0);
        gl::draw_arrays(gl::TRIANGLES, 0, 3);
        calls + 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_come_from_version_1_extras() {
        assert_eq!(Settings::from_extras(&[]), None);
        assert_eq!(Settings::from_extras(&[2.0, 1.0, 0.8, 0.2, 5.0, 1.0, 1.0, 0.4, 0.5]), None);
        let s = Settings::from_extras(&[1.0, 0.8, 0.9, 0.2, 9.0, 1.0, 1.2, 0.4, 0.5]).unwrap();
        assert_eq!(s.radius, 6);
        assert!(s.tonemap);
        assert_eq!(s.exposure, 1.2);
    }
}
