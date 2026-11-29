#version 300 es
// GPU particles (particles.vs): a soft round spot, premultiplied.
precision mediump float;
in vec2 v_q;
in vec4 v_c;
out vec4 o;
void main() {
  float r = dot(v_q, v_q);
  if (r >= 1.0) discard;
  float a = 1.0 - r;
  o = v_c * (a * a);
}
