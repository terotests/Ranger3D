#version 300 es
// Meshes through the mesh() hook (the engine's own: mesh.glsl; a game's:
// rg.shader kind "mesh"). The hook gets the pixel's place in the world and
// what the engine worked out at the corners, and returns the colour seen
// (alpha is ignored: meshes are solid). Under water `lib/water.glsl` has the
// engine's water as functions: the fog by the way, the surface seen from
// below, caustics.
precision highp float;
precision highp int;
in vec3 v_p; in vec3 v_n; in vec3 v_col; in vec3 v_base; in vec3 v_amb; in vec3 v_sun; in vec2 v_uv; in vec3 v_dk;
in vec3 v_lc; in vec3 v_ld;
// the air per pixel (gmesh.vs; v_fog.x 0: the corners carried it)
in vec3 v_fq; flat in vec4 v_fog; flat in vec3 v_fogc; flat in float v_fey;
// 1: the picture by the world's places (rg.three add { uvMode: "world" }), v_uv the offset
flat in float v_uvw;
uniform vec2 rg_uvk;
#ifdef RG_SHADOW
// the sun's shadow (mesh/gmesh.vs)
in vec3 v_sc; in vec3 v_shc; in vec3 v_shd;
#include "lib/shadowfs.glsl"
#endif
#ifdef RG_MV
// both eyes in one pass: this view's eye, from gmesh.vs
flat in vec3 v_eye;
#define rg_eye v_eye
#else
uniform vec3 rg_eye;
#endif
// the water's time (rg.three scene { water: { time } }: the caustics and waves move by it), else 0
uniform float rg_time;
// the scene's water (rg.three scene { water }), rg_water 0 when there is none
uniform float rg_water, rg_surface, rg_scatter, rg_caustics, rg_cscale;
uniform vec3 rg_wcolor, rg_absorb, rg_sun, rg_suncol, rg_sky;
// the object's picture (rg.three add { texture }), rg_textured 0 when it has none
uniform sampler2D rg_tex;
uniform float rg_textured;
// the object's normal map (rg.three add { normalMap, normalScale }) and its scale, 0 when it has none
uniform sampler2D rg_ntex;
uniform float rg_bump;
out vec4 o;
// p: the pixel in the world; n: its normal (unit, towards the eye's side); col: the engine's
// colour (lit at the corners, fogged); base: the object's colour; amb: light that is not the
// sun; sun: the sun's light on it without caustics; eye; view: unit, eye to p; t: rg_time;
// uv: the place on the object's picture; tex: the picture there (white without one);
// dk: what a unit of base becomes in col (lit, fogged), for `textured`
struct Mesh { vec3 p; vec3 n; vec3 col; vec3 base; vec3 amb; vec3 sun; vec3 eye; vec3 view; float t; vec2 uv; vec4 tex; vec3 dk; };
// The engine's colour with the picture on it: col as if base were base * tex.
vec3 textured(Mesh m) { return m.col + m.base * (m.tex.rgb - 1.0) * m.dk; }
#include "lib/noise.glsl"
#include "lib/light.glsl"
#include "lib/water.glsl"
#include "lib/fog.glsl"
#include "<hook>"
#ifdef RG_TREE
#include "lib/treefs.glsl"
#endif
// The normal map's normal at the pixel: its tangent frame from how the place
// and the picture's places change across the pixel (no tangents in the mesh).
// The picture's (0, 0) is its top left, so the map's green (up) is -v.
vec3 bumped(vec3 n, vec2 uv) {
  vec3 tn = texture(rg_ntex, uv).xyz * 2.0 - 1.0;
  tn.xy *= rg_bump;
  vec3 q = v_p - rg_eye;
  vec3 dp1 = dFdx(q), dp2 = dFdy(q);
  vec2 du1 = dFdx(uv), du2 = dFdy(uv);
  vec3 a = cross(dp2, n), b = cross(n, dp1);
  vec3 t = a * du1.x + b * du2.x;
  vec3 s = a * du1.y + b * du2.y;
  float m = max(dot(t, t), dot(s, s));
  if (!(m > 1e-30)) return n;
  float k = inversesqrt(m);
  return normalize(t * (k * tn.x) - s * (k * tn.y) + n * tn.z);
}

// The world's places on the side the face looks most to (a wall: across it
// and down, the picture's v; a roof or floor: x, z), times the repeat (tiles a
// world unit), plus the offset.
vec2 world_uv(vec3 n) {
  vec3 a = abs(n);
  vec2 w = a.y >= a.x && a.y >= a.z ? v_p.xz
         : a.x >= a.z ? vec2(n.x > 0.0 ? -v_p.z : v_p.z, -v_p.y)
         : vec2(n.z > 0.0 ? v_p.x : -v_p.x, -v_p.y);
  return w * rg_uvk + v_uv;
}

void main() {
  vec3 n = normalize(v_n);
  vec3 v = normalize(v_p - rg_eye);
  vec2 uv = v_uvw > 0.5 ? world_uv(n) : v_uv;
#ifdef RG_TREE
  vec4 tx = rg_tree_picture(uv);
#else
  vec4 tx = rg_textured > 0.5 ? texture(rg_tex, uv) : vec4(1.0);
#endif
  vec3 col = v_col, dk = v_dk;
#ifdef RG_SHADOW
  float sh = 1.0 - rg_sunlit(v_sc);
  col -= v_shc * sh;
  dk -= v_shd * sh;
#endif
#ifdef RG_TREE
#ifdef RG_SHADOW
  rg_tree_light(uv, tx, v, sh, n, col, dk);
#else
  rg_tree_light(uv, tx, v, 0.0, n, col, dk);
#endif
#else
  if (rg_bump > 0.0) {
    // the sun and lamps on the tilted normal instead of the smooth one
    vec3 nb = bumped(n, uv);
    float ll = length(v_ld);
    vec3 l = ll > 1e-12 ? v_ld / ll : n;
    vec3 d = v_lc * (max(dot(nb, l), 0.0) - max(dot(n, l), 0.0));
    col += v_base * d;
    dk += d;
    n = nb;
  }
#endif
  if (v_fog.x > 0.5) {
    vec3 fk, fa;
    rg_fog_mix(v_fq, v_fey, v_fog, v_fogc, fk, fa);
    col = col * fk + fa;
    dk *= fk;
  }
  vec4 c = mesh(Mesh(v_p, n, col, v_base, v_amb, v_sun, rg_eye, v, rg_time, uv, tx, dk));
  o = vec4(c.rgb, 1.0);
}
