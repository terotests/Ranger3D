#version 300 es
// The sun's shadow map (lib/shadow.glsl): the GPU meshes' depth seen from
// the sun, placed as mesh/gmesh.vs places them (relative to the eye).
precision highp float;
layout(location = 0) in vec3 a_p;
layout(location = 6) in vec3 rg_m0;
layout(location = 7) in vec3 rg_m1;
layout(location = 8) in vec3 rg_m2;
layout(location = 9) in vec3 rg_mt;
#include "lib/shadow.glsl"
// `bend`: per instance, and the mesh along its own x (lib/bend.glsl)
layout(location = 15) in vec4 rg_bend;
uniform vec2 rg_span;
#include "lib/bend.glsl"
void main() {
  float slope;
  vec3 p = rg_bent(a_p, rg_bend, rg_span, slope);
  vec3 q = rg_m0 * p.x + rg_m1 * p.y + rg_m2 * p.z + rg_mt;
  gl_Position = vec4(rg_shadow_ndc(q), 1.0);
}
