#version 300 es
// A mesh drawn on the GPU (rg_shader gpu.rs): its corners stay in a buffer
// in the object's own units; here each is placed, lit and projected exactly
// as scene3d.rs `render_gl` does on the CPU (`shade_sunlit`, `light_parts`,
// `fogged_at`, the water's), and handed to mesh/mesh.fs (a mesh() hook) or
// mesh/plain.fs with the values the CPU path gives (mesh.vs).
// Everything is relative to the eye (world minus rg_eye), so that far from
// the origin nothing loses its place to float rounding.
precision highp float;
layout(location = 0) in vec3 a_p;    // the corner (the object's units)
layout(location = 1) in vec3 a_n;    // its normal (unit or not; the back copy of a double face turned round)
layout(location = 2) in vec3 a_lp;   // where its light is worked out: itself, or its flat face's middle
layout(location = 3) in vec3 a_col;  // its colour
layout(location = 4) in vec2 a_uv;   // its place on the picture
layout(location = 5) in vec2 a_su;   // the sun reaching it (0..1), unlit (1) or lit (0)
// the object (one an instance, so that many alike are one draw): its units
// to the world minus the eye (columns, place), its normals' matrix
layout(location = 6) in vec3 rg_m0;
layout(location = 7) in vec3 rg_m1;
layout(location = 8) in vec3 rg_m2;
layout(location = 9) in vec3 rg_mt;
layout(location = 10) in vec3 rg_n0;
layout(location = 11) in vec3 rg_n1;
layout(location = 12) in vec3 rg_n2;
// its colours times rg_tint; its places plus rg_uvo.xy, rg_uvo.z 1: the
// picture by the world's places (mesh.fs; v_uv then carries the offset)
layout(location = 13) in vec3 rg_tint;
layout(location = 14) in vec3 rg_uvo;
// shiny, env, depth bias, the water's surface (1); the picture's repeat
uniform vec4 rg_mat;
uniform vec2 rg_uvk;
#include "lib/view.glsl"
// the water (as mesh.fs has them)
uniform float rg_time;
uniform float rg_water, rg_surface, rg_scatter, rg_caustics, rg_cscale;
uniform vec3 rg_wcolor, rg_absorb, rg_sun, rg_suncol, rg_sky;
out vec3 v_p; out vec3 v_n; out vec3 v_col; out vec3 v_base; out vec3 v_amb; out vec3 v_sun; out vec2 v_uv; out vec3 v_dk;
// for a normal map (mesh.fs): the sun's and lamps' light before n . l (through
// the fog) and the way it mostly comes from (weighted by brightness)
out vec3 v_lc; out vec3 v_ld;
// the air per pixel (lib/fog.glsl): the scene's fog, its colour and the eye's
// height, v_fq the corner from the eye; v_fog.x 0 when the corners carry it
// (under water, or no fog)
out vec3 v_fq; flat out vec4 v_fog; flat out vec3 v_fogc; flat out float v_fey;
flat out float v_uvw;
#ifdef RG_SHADOW
// the sun's shadow (lib/shadow.glsl): the corner on the map (0..1), what the
// shadowing sun gives its colour (lit, through the fog; taken off in shadow)
// and its share of v_dk
#include "lib/shadow.glsl"
out vec3 v_sc; out vec3 v_shc; out vec3 v_shd;
#endif
#include "lib/water.glsl"
// `bend`: per instance, and the mesh along its own x (lib/bend.glsl)
layout(location = 15) in vec4 rg_bend;
uniform vec2 rg_span;
#include "lib/bend.glsl"

vec3 place(vec3 p) { return rg_m0 * p.x + rg_m1 * p.y + rg_m2 * p.z + (rg_mt - RG_OFF); }

#include "lib/fogat.glsl"

void main() {
  float slope, ls;
  vec3 q = place(rg_bent(a_p, rg_bend, rg_span, slope));
  vec3 lq = place(rg_bent(a_lp, rg_bend, rg_span, ls));
  // (a bent mesh's normal leans with it)
  vec3 bn = vec3(a_n.x - slope * a_n.z, a_n.y, a_n.z);
  vec3 n = normalize(rg_n0 * bn.x + rg_n1 * bn.y + rg_n2 * bn.z);
  vec3 P = lq + rg_eye;
  vec3 base = a_col * rg_tint;
  float lit = a_su.x;
  vec3 k, fadd;
  fog_at(lq, k, fadd);
  // the air goes per pixel (mesh.fs, plain.fs): a big face fogged at its
  // corners alone shows the fog bent along its diagonal
  bool px = rg_water < 0.5 && rg_fog.x > 0.5;
  if (px) { k = vec3(1.0); fadd = vec3(0.0); }
  v_fog = px ? rg_fog : vec4(0.0);
  v_fogc = rg_fogc;
  v_fey = rg_eye.y;
  v_fq = lq;
  vec3 rest = vec3(0.0), sunl = vec3(0.0), glint = vec3(0.0);
  // (the sun's and lamps' light before n . l, and their ways weighted by it)
  vec3 sc = vec3(0.0), sd = vec3(0.0), lcl = vec3(0.0), ld = vec3(0.0);
  float net = 1.0;
  // (the shadowing sun's light and glint)
  vec3 shl = vec3(0.0), shg = vec3(0.0);
  v_lc = vec3(0.0);
  v_ld = vec3(0.0, 1.0, 0.0);
  if (a_su.y > 0.5) {
    // unlit: its own colour through the fog
    rest = vec3(1.0);
    v_col = base * k + fadd;
  } else {
    vec3 e = normalize(-lq);
    vec3 down = rg_water > 0.5 ? water_down(P.y) : vec3(1.0);
    float shiny = rg_mat.x, env = rg_mat.y;
    for (int i = 0; i < 8; i++) {
      if (i >= rg_nl) break;
      vec4 l0 = RG_L(i * 5), l1 = RG_L(i * 5 + 1), l2 = RG_L(i * 5 + 2), l3 = RG_L(i * 5 + 3), l4 = RG_L(i * 5 + 4);
      int kind = int(l0.w + 0.5);
      float kk = 0.0;
      vec3 to = vec3(0.0);
      vec3 lc = l1.rgb;
      if (kind == 0) {
        kk = l1.w;
        lc *= down;
      } else if (kind == 1) {
        to = normalize(l0.xyz);
        kk = max(dot(n, to), 0.0) * l1.w;
        lc *= down;
        sc += lc * l1.w;
        sd += to * dot(lc * l1.w, vec3(0.3, 0.59, 0.11));
      } else if (kind == 2) {
        vec3 d = l0.xyz - lq;
        float dist = length(d);
        to = d / max(dist, 1e-9);
        float fall = max(1.0 - dist / max(l2.x, 0.01), 0.0);
        float spot = 1.0;
        if (l2.z > 0.5) spot = clamp((dot(-to, l3.xyz) - l2.y) / max(1.0 - l2.y, 1e-3) * 2.5, 0.0, 1.0);
        kk = max(dot(n, to), 0.0) * l1.w * fall * fall * spot;
        // under water a lamp's light loses colour on its way (red first)
        if (rg_water > 0.5) lc *= exp(-rg_absorb * dist);
        vec3 lk = lc * (l1.w * fall * fall * spot);
        lcl += lk;
        ld += to * dot(lk, vec3(0.3, 0.59, 0.11));
      }
      if (kind == 1) sunl += lc * kk; else if (kind != 3) rest += lc * kk;
#ifdef RG_SHADOW
      if (float(i) == rg_shd.z) shl = lc * kk;
#endif
      if (shiny > 0.0 && (kind == 1 || kind == 2) && kk > 0.0) {
        vec3 h = normalize(to + e);
        float s = max(dot(n, h), 0.0);
        float s2 = s * s, s4 = s2 * s2, s8 = s4 * s4;
        glint += l1.rgb * (s8 * s8 * s8 * shiny * min(l1.w, 1.5));
#ifdef RG_SHADOW
        if (float(i) == rg_shd.z) shg = l1.rgb * (s8 * s8 * s8 * shiny * min(l1.w, 1.5));
#endif
      }
      if (kind == 3 && env > 0.0) {
        // the mirrored surroundings (`env_light`)
        vec3 r = n * 2.0 * dot(n, e) - e;
        float t = dot(r, normalize(l0.xyz));
        float x = clamp((0.08 - t) / 0.2, 0.0, 1.0);
        float g = x * x * (3.0 - 2.0 * x);
        rest += (l4.rgb * (1.0 - g) + l1.rgb * g) * l1.w * env;
      }
    }
    if (rg_water > 0.5) net = water_caustic(P);
    vec3 light = rest + sunl * net * lit;
    v_col = (base * light + glint * lit) * k + fadd;
    v_lc = (lcl + sc * net * lit) * k;
    v_ld = ld + sd * net * lit;
#ifdef RG_SHADOW
    v_shc = (base * shl * net + shg) * lit * k;
    v_shd = shl * net * lit * k;
#endif
    // the water's surface seen from below (scene3d.rs `Water::surface_color`)
    if (rg_mat.w > 0.5) {
      v_col = water_surface(n, normalize(lq), P) * k + fadd;
      v_lc = vec3(0.0);
    }
    sunl *= lit;
  }
#ifdef RG_SHADOW
  if (a_su.y > 0.5 || rg_mat.w > 0.5) {
    v_shc = vec3(0.0);
    v_shd = vec3(0.0);
  }
  vec3 sn = rg_shadow_ndc(q + RG_OFF);
  v_sc = vec3(sn.xy * 0.5 + 0.5, sn.z * 0.5 + 0.5 - rg_shd.y);
#endif
  v_p = q + rg_eye;
#ifdef RG_MV
  v_eye = rg_eye;
#endif
  v_n = n;
  v_base = base;
  v_amb = rest;
  v_sun = sunl;
  v_uv = rg_uvo.z > 0.5 ? rg_uvo.xy : a_uv * rg_uvk + rg_uvo.xy;
  v_uvw = rg_uvo.z;
  // what a unit of base becomes on the screen (lit, through the fog)
  v_dk = (rest + sunl * net) * k;
  gl_Position = rg_clip(q, rg_mat.z);
}
