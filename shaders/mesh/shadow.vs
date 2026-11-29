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
void main() {
  vec3 q = rg_m0 * a_p.x + rg_m1 * a_p.y + rg_m2 * a_p.z + rg_mt;
  gl_Position = vec4(rg_shadow_ndc(q), 1.0);
}
