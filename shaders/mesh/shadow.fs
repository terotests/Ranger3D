#version 300 es
// The sun's shadow map (mesh/shadow.vs): depth only; a tree's leaves cut out
// by their picture.
precision mediump float;
#ifdef RG_TREE
precision highp float;
in vec2 v_uv;
uniform sampler2D rg_tex;
uniform float rg_textured;
void main() {
  if (v_uv.x > 0.5 && rg_textured > 0.5 && texture(rg_tex, vec2(v_uv.x - 1.0, v_uv.y)).a < 0.4) discard;
}
#else
void main() {}
#endif
