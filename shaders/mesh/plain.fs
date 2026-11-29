#version 300 es
// A mesh drawn on the GPU without a hook (mesh/gmesh.vs): the colour the
// corners were lit to, as the CPU's triangles have it.
precision highp float;
in vec3 v_col;
// the air per pixel (gmesh.vs): the pixel from the eye, fog, colour, eye height
in vec3 v_fq; flat in vec4 v_fog; flat in vec3 v_fogc; flat in float v_fey;
#include "lib/fog.glsl"
#ifdef RG_SHADOW
in vec3 v_sc; in vec3 v_shc; in vec3 v_shd;
#include "lib/shadowfs.glsl"
#endif
out vec4 o;
void main() {
  vec3 c = v_col;
#ifdef RG_SHADOW
  c -= v_shc * (1.0 - rg_sunlit(v_sc));
#endif
  if (v_fog.x > 0.5) {
    vec3 fk, fa;
    rg_fog_mix(v_fq, v_fey, v_fog, v_fogc, fk, fa);
    c = c * fk + fa;
  }
  o = vec4(c, 1.0);
}
