#version 300 es
// A mesh drawn on the GPU without a hook (mesh/gmesh.vs): the colour the
// corners were lit to, as the CPU's triangles have it.
precision mediump float;
in vec3 v_col;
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
  o = vec4(c, 1.0);
}
