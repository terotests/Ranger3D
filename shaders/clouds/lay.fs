#version 300 es
// Lays the clouds' pictures (clouds/march.fs) into the frame. The far part is
// laid at the clouds' own depth, so a mesh in front of a cloud hides it and one
// behind is covered; the near part (the mist between the eye and what the
// camera looks at) goes over everything.
precision highp float;
uniform sampler2D u_near, u_far, u_depth;
uniform float u_mode;      // 0: the far part, 1: the near part
in vec2 t;
out vec4 o;
void main() {
  if (u_mode > 0.5) {
    // (five samples: the mist has no edges to keep, and the march's uneven first
    // step would show as grain)
    vec2 e = 1.2 / vec2(textureSize(u_near, 0));
    o = (texture(u_near, t) * 2.0 + texture(u_near, t + e) + texture(u_near, t - e) + texture(u_near, t + vec2(e.x, -e.y)) + texture(u_near, t + vec2(-e.x, e.y))) / 6.0;
    gl_FragDepth = 0.0;
  } else {
    // (the clouds' edges and shadows soft as the mist: five samples; the depth stays the pixel's own)
    vec2 e = 1.3 / vec2(textureSize(u_far, 0));
    o = (texture(u_far, t) * 2.0 + texture(u_far, t + e) + texture(u_far, t - e) + texture(u_far, t + vec2(e.x, -e.y)) + texture(u_far, t + vec2(-e.x, e.y))) / 6.0;
    // (the depth is two bytes: read whole, never blended between pixels)
    vec4 d = texelFetch(u_depth, ivec2(t * vec2(textureSize(u_depth, 0))), 0);
    gl_FragDepth = (d.r * 65280.0 + d.g * 255.0) / 65535.0;
  }
  if (o.a < 0.002) discard;
}
