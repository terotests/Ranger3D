// SPDX-License-Identifier: AGPL-3.0-or-later
//! The screen passes after the 3D layer (rg.three("scene", { post }),
//! rg3d scene3d.rs `Post`): depth of field, light shafts, bloom, exposure,
//! ACES tone mapping and a vignette.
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
//! Depth of field reads the picture's depth (a depth texture then, not a
//! renderbuffer): each pixel's distance from the depth, its circle of
//! confusion from how far it is from the focus. A half-size pass gathers 24
//! taps over the largest circle (a tap counts when its own circle reaches
//! the pixel; one behind the pixel no further than the pixel's own circle,
//! so a blurred background does not spread over a sharp tower), and the
//! final pass mixes it in by the pixel's circle, or by a nearer blurred
//! thing's that reaches over it.
//!
//! Light shafts read the same depth: a half-size pass walks 48 steps from
//! each pixel towards the sun's place on the screen and adds up where the
//! sky shows (depth at its far end), brighter nearer the sun, each step
//! weaker by `decay`; the final pass adds it in the sun's colour. Towers in
//! front of the sun leave dark rays between the bright ones.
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

/// Distance and the circle of confusion from the depth texture (`dep`, its
/// size the picture's or more: `dr.zw` scales uv to it). Window depth d is
/// (1/n - 1/z) / (1/n - 1/f) with n, f the depth range (scene3d.rs).
const DOF_LIB: &str = "
uniform highp sampler2D dep;
uniform vec4 dr;   // depth's near and far ends, uv scale into dep
uniform vec4 fc;   // focus, range (sharp ± it), largest circle (px), on
float zat(vec2 u) {
  float d = texture(dep, u * dr.zw).r;
  return 1.0 / (1.0 / dr.x - d * (1.0 / dr.x - 1.0 / dr.y));
}
float coc(float z) { return fc.z * clamp(2.0 * (abs(z - fc.x) - fc.y) / z, 0.0, 1.0); }
";

/// The blurred scene at half size: 24 taps on a golden-angle disc as wide as
/// the largest circle, each by whether its circle reaches the pixel.
const DOF_FS: &str = "
uniform sampler2D tex;
uniform vec2 px;   // a full-size texel
in vec2 t;
out vec4 o;
void main() {
  float zc = zat(t);
  float cc = coc(zc);
  vec4 sum = texture(tex, t);
  float ws = 1.0;
  for (int i = 0; i < 24; i++) {
    float r = sqrt((float(i) + 0.5) / 24.0) * fc.z;
    float a = float(i) * 2.3999632;
    vec2 u = t + vec2(cos(a), sin(a)) * r * px;
    float z = zat(u);
    float c = coc(z);
    if (z > zc) c = min(c, cc);
    float w = clamp(c - r + 1.0, 0.0, 1.0);
    sum += texture(tex, u) * w;
    ws += w;
  }
  o = sum / ws;
}";

/// Light shafts at half size: the sky (depth at its far end) towards the
/// sun, brighter nearer it, each step `decay` times the last.
const SHAFT_FS: &str = "
uniform vec4 sh;   // the sun's place (uv), decay, aspect
in vec2 t;
out vec4 o;
void main() {
  vec2 d = (sh.xy - t) * (0.95 / 48.0);
  vec2 u = t;
  float w = 1.0, sum = 0.0;
  for (int i = 0; i < 48; i++) {
    u += d;
    if (u.x < 0.0 || u.y < 0.0 || u.x > 1.0 || u.y > 1.0) break;
    float sky = step(0.99999, texture(dep, u * dr.zw).r);
    float r = length((u - sh.xy) * vec2(sh.w, 1.0));
    float near = max(1.0 - r / 0.45, 0.0);
    sum += sky * near * near * near * w;
    w *= sh.z;
  }
  o = vec4(vec3(sum / 16.0), 1.0);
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
const FINAL_FS: &str = "
uniform sampler2D tex;
uniform sampler2D glow;
uniform sampler2D blurred;
uniform sampler2D shafts;
uniform vec4 shc;  // the shafts' colour times intensity, on (1)
uniform vec4 k;    // bloom intensity, exposure, tonemap (1), bloom on (1)
uniform vec4 vg;   // vignette amount, softness, aspect, 0
in vec2 t;
out vec4 o;
vec3 aces(vec3 x) { return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0); }
void main() {
  vec4 s = texture(tex, t);
  if (fc.w > 0.5) {
    // the pixel's circle, or a nearer blurred thing's reaching over it
    float zc = zat(t);
    float c = coc(zc);
    vec2 px = vec2(dFdx(t.x), dFdy(t.y));
    for (int i = 0; i < 8; i++) {
      float r = fc.z * (i < 4 ? 0.4 : 0.85);
      float a = float(i) * 0.7853982 + (i < 4 ? 0.0 : 0.3926991);
      float z = zat(t + vec2(cos(a), sin(a)) * r * px);
      if (z < zc) { float cn = coc(z); c = max(c, cn * clamp(cn - r + 1.0, 0.0, 1.0)); }
    }
    s = mix(s, texture(blurred, t), smoothstep(0.5, 2.5, c));
  }
  vec3 c = s.rgb * k.y;
  vec3 b = k.w > 0.5 ? texture(glow, t).rgb * k.x : vec3(0.0);
  float a = s.a;
  if (k.z > 0.5) {
    // the tone curve on the colour, then back to premultiplied
    vec3 u = a > 1e-4 ? c / a : vec3(0.0);
    c = aces(u) * a;
  }
  c += b;
  if (shc.w > 0.5) {
    vec3 r = texture(shafts, t).rgb * shc.rgb;
    c += r;
    b += r;
  }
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
/// exposure, vignette, its softness; then optionally depth of field: the
/// largest circle (px at 1080 high), focus, range, the depth's near and far ends.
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
    /// depth of field: the largest circle of confusion in px at 1080 high (0: off)
    pub dof: f32,
    pub focus: f32,
    pub range: f32,
    /// the depth's near and far ends (scene3d.rs `depth_range`)
    pub dnear: f32,
    pub dfar: f32,
    /// light shafts: intensity (0: off), the sun's place on the screen (uv,
    /// 0..1 from the bottom left), its colour, the steps' decay
    pub shafts: f32,
    pub sun: [f32; 2],
    pub sun_rgb: [f32; 3],
    pub decay: f32,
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
            dof: if x.len() >= 14 && x[12] > 0.0 && x[13] > x[12] { x[9].clamp(0.0, 32.0) } else { 0.0 },
            focus: x.get(10).copied().unwrap_or(0.0).max(0.0),
            range: x.get(11).copied().unwrap_or(0.0).max(0.0),
            dnear: x.get(12).copied().unwrap_or(0.0),
            dfar: x.get(13).copied().unwrap_or(0.0),
            shafts: if x.len() >= 21 { x[14].clamp(0.0, 8.0) } else { 0.0 },
            sun: [x.get(15).copied().unwrap_or(0.5), x.get(16).copied().unwrap_or(0.5)],
            sun_rgb: [x.get(17).copied().unwrap_or(1.0), x.get(18).copied().unwrap_or(1.0), x.get(19).copied().unwrap_or(1.0)],
            decay: x.get(20).copied().unwrap_or(0.96).clamp(0.5, 1.0),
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
    progs: [u32; 6],
    // per program: tex, px, th / k, vg, glow, blurred, dep, dr, fc, shafts, sh, shc
    u: [[i32; 12]; 6],
    failed: bool,
    scene: Pic,
    /// the picture's depth: a renderbuffer, or with depth of field a square
    /// depth texture `dsize` wide (one the size of the picture is not in
    /// every backend's calls)
    depth: u32,
    dtex: u32,
    dsize: i32,
    levels: Vec<Pic>,
    /// the blurred scene, half size
    half: Pic,
    /// the light shafts, half size
    shaft: Pic,
}

const BRIGHT: usize = 0;
const DOWN: usize = 1;
const UP: usize = 2;
const FINAL: usize = 3;
const DOF: usize = 4;
const SHAFT: usize = 5;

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
        let head = "#version 300 es\nprecision highp float;\n";
        for (i, fs) in [BRIGHT_FS, DOWN_FS, UP_FS, FINAL_FS, DOF_FS, SHAFT_FS].iter().enumerate() {
            let src = if i >= FINAL { format!("{}{}{}", head, DOF_LIB, fs) } else { fs.to_string() };
            let p = crate::program(VS, &src, err);
            if p == 0 {
                self.failed = true;
                return false;
            }
            self.progs[i] = p;
            let names = match i {
                FINAL => ["tex", "glow", "k", "vg", "", "blurred", "dep", "dr", "fc", "shafts", "", "shc"],
                DOF => ["tex", "px", "", "", "", "", "dep", "dr", "fc", "", "", ""],
                SHAFT => ["", "", "", "", "", "", "dep", "dr", "fc", "", "sh", ""],
                _ => ["tex", "px", "th", "", "", "", "", "", "", "", "", ""],
            };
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
    /// `dof`: a depth texture to sample (depth of field, light shafts).
    pub fn begin(&mut self, w: i32, h: i32, dof: bool, err: &mut String) -> Option<u32> {
        if w < 2 || h < 2 || !self.init(err) {
            return None;
        }
        // the depth's kind changes: a new picture
        if self.scene.fbo != 0 && dof != (self.dtex != 0) {
            gl::delete_texture(self.scene.tex);
            gl::delete_framebuffer(self.scene.fbo);
            self.scene = Pic::default();
            if self.dtex != 0 {
                gl::delete_texture(self.dtex);
                self.dtex = 0;
                self.dsize = 0;
            }
        }
        let ok = if dof {
            let fresh = !(self.scene.fbo != 0 && self.scene.w == w && self.scene.h == h);
            let ok = Self::pic(&mut self.scene, w, h, None);
            if fresh {
                if self.depth != 0 {
                    gl::delete_renderbuffer(self.depth);
                    self.depth = 0;
                }
                let s = w.max(h);
                if self.dsize != s {
                    if self.dtex != 0 {
                        gl::delete_texture(self.dtex);
                    }
                    self.dtex = gl::create_shadow_map(s);
                    gl::tex_parameter(gl::TEXTURE_COMPARE_MODE, 0);
                    gl::tex_parameter(gl::TEXTURE_MIN_FILTER, gl::NEAREST);
                    gl::tex_parameter(gl::TEXTURE_MAG_FILTER, gl::NEAREST);
                    self.dsize = s;
                }
                gl::bind_framebuffer(self.scene.fbo);
                gl::framebuffer_depth(self.dtex);
                gl::framebuffer_ok()
            } else {
                ok
            }
        } else {
            let mut d = self.depth;
            let ok = Self::pic(&mut self.scene, w, h, Some(&mut d));
            self.depth = d;
            ok
        };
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
            gl::uniformn(self.u[prog][1], &px); // a vec2: uniform4f would not set it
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
        // depth of field: the blurred scene at half size
        let dof = s.dof > 0.0 && self.dtex != 0 && Self::pic(&mut self.half, (w / 2).max(1), (h / 2).max(1), None);
        let blur_px = s.dof * h as f32 / 1080.0;
        let set_dof = |p: &Post, i: usize, on: bool| {
            gl::active_texture(gl::TEXTURE2);
            gl::bind_texture(gl::TEXTURE_2D, p.dtex);
            gl::uniform1i(p.u[i][6], 2);
            let k = 1.0 / p.dsize.max(1) as f32;
            gl::uniform4f(p.u[i][7], s.dnear, s.dfar, w as f32 * k, h as f32 * k);
            gl::uniform4f(p.u[i][8], s.focus, s.range, blur_px, if on { 1.0 } else { 0.0 });
        };
        if dof {
            gl::disable(gl::BLEND);
            gl::bind_framebuffer(self.half.fbo);
            gl::viewport(0, 0, self.half.w, self.half.h);
            gl::use_program(self.progs[DOF]);
            set_dof(self, DOF, true);
            self.pass(DOF, self.scene.tex, [1.0 / w as f32, 1.0 / h as f32]);
            calls += 1;
        }
        // light shafts: half size, from the depth
        let shafts = s.shafts > 0.0 && self.dtex != 0 && Self::pic(&mut self.shaft, (w / 2).max(1), (h / 2).max(1), None);
        if shafts {
            gl::disable(gl::BLEND);
            gl::bind_framebuffer(self.shaft.fbo);
            gl::viewport(0, 0, self.shaft.w, self.shaft.h);
            gl::use_program(self.progs[SHAFT]);
            set_dof(self, SHAFT, false);
            gl::uniform4f(self.u[SHAFT][10], s.sun[0], s.sun[1], s.decay, w as f32 / h.max(1) as f32);
            gl::draw_arrays(gl::TRIANGLES, 0, 3);
            calls += 1;
        }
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
        set_dof(self, FINAL, dof);
        gl::active_texture(gl::TEXTURE3);
        gl::bind_texture(gl::TEXTURE_2D, if dof { self.half.tex } else { self.scene.tex });
        gl::uniform1i(self.u[FINAL][5], 3);
        gl::active_texture(gl::TEXTURE4);
        gl::bind_texture(gl::TEXTURE_2D, if shafts { self.shaft.tex } else { self.scene.tex });
        gl::uniform1i(self.u[FINAL][9], 4);
        let k = s.shafts;
        gl::uniform4f(self.u[FINAL][11], s.sun_rgb[0] * k, s.sun_rgb[1] * k, s.sun_rgb[2] * k, if shafts { 1.0 } else { 0.0 });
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
        assert_eq!(s.dof, 0.0);
    }

    #[test]
    fn depth_of_field_needs_a_depth_range() {
        let base = [1.0, 0.0, 0.8, 0.2, 5.0, 0.0, 1.0, 0.0, 0.5];
        let with = |t: [f32; 5]| { let mut v = base.to_vec(); v.extend_from_slice(&t); Settings::from_extras(&v).unwrap() };
        let s = with([8.0, 40.0, 5.0, 0.5, 900.0]);
        assert_eq!((s.dof, s.focus, s.range), (8.0, 40.0, 5.0));
        assert_eq!(with([8.0, 40.0, 5.0, 0.0, 0.0]).dof, 0.0);
    }

    #[test]
    fn light_shafts_follow_depth_of_field() {
        let mut v = vec![1.0, 0.0, 0.8, 0.2, 5.0, 0.0, 1.0, 0.0, 0.5, 0.0, 20.0, 0.0, 0.5, 900.0];
        assert_eq!(Settings::from_extras(&v).unwrap().shafts, 0.0);
        v.extend_from_slice(&[0.6, 0.3, 0.8, 1.0, 0.9, 0.7, 0.95]);
        let s = Settings::from_extras(&v).unwrap();
        assert_eq!((s.shafts, s.sun, s.decay, s.dof), (0.6, [0.3, 0.8], 0.95, 0.0));
    }
}
