#version 300 es
// The clouds' pictures: a box in clip space with its place in the picture (0..1).
layout(location = 0) in vec2 p;
layout(location = 1) in vec2 uv;
out vec2 t;
void main() { t = uv; gl_Position = vec4(p, 0.0, 1.0); }
