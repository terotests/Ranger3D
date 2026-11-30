#version 300 es
// Lays the clouds' pictures (clouds/march.fs) into the frame. The shadows go
// on the ground first, then the far part at the clouds' own depth, so a mesh
// in front of a cloud hides it and one behind is covered; the near part (the
// mist between the eye and what the camera looks at) goes over everything.
precision highp float;
uniform sampler2D u_near, u_far, u_depth;
uniform float u_mode;      // 0: the far part, 1: the near part, 2: the shadows on the ground
// the camera as march.fs has it (for the ground's depth under a shadow)
uniform vec3 u_r, u_u, u_f;
uniform vec4 u_view;
uniform float u_focal;
uniform vec3 u_eye, u_off;
uniform vec4 u_par3;       // the depth's near and far
in vec2 t;
out vec4 o;
float depth_of(float z) {
  return clamp((1.0 / u_par3.x - 1.0 / max(z, u_par3.x)) / (1.0 / u_par3.x - 1.0 / u_par3.y), 0.0, 1.0);
}
void main() {
  if (u_mode > 1.5) {
    // the shadow's strength between the small picture's pixels (its filter is the
    // nearest one, for the depth's bytes)
    vec2 sz = vec2(textureSize(u_depth, 0));
    vec2 q = t * sz - 0.5;
    ivec2 i = ivec2(floor(q)), mx = ivec2(sz) - 1;
    vec2 f = q - vec2(i);
    float s00 = texelFetch(u_depth, clamp(i, ivec2(0), mx), 0).a, s10 = texelFetch(u_depth, clamp(i + ivec2(1, 0), ivec2(0), mx), 0).a;
    float s01 = texelFetch(u_depth, clamp(i + ivec2(0, 1), ivec2(0), mx), 0).a, s11 = texelFetch(u_depth, clamp(i + ivec2(1, 1), ivec2(0), mx), 0).a;
    float sh = mix(mix(s00, s10, f.x), mix(s01, s11, f.x), f.y);
    if (sh < 0.004) discard;
    // where this pixel's ray meets the ground (march.fs: the height is c + b t + a t t)
    vec2 px = vec2(t.x * u_view.x, (1.0 - t.y) * u_view.y);
    vec3 ru = u_f + u_r * ((px.x - u_view.z) / u_focal) + u_u * ((u_view.w - px.y) / u_focal);
    float rl = length(ru);
    vec3 d = ru / rl;
    float a = dot(d.xz, d.xz) * u_off.z;
    float b = d.y + 2.0 * dot(u_off.xy, d.xz) * u_off.z;
    float c = u_eye.y + dot(u_off.xy, u_off.xy) * u_off.z;
    float tg;
    if (a < 1e-13) { if (b > -1e-9) discard; tg = -c / b; }
    else {
      float disc = b * b - 4.0 * a * c;
      if (disc < 0.0 || b > 0.0) discard;
      tg = 2.0 * c / (-b + sqrt(disc));
    }
    if (tg <= 0.0) discard;
    o = vec4(0.0, 0.0, 0.0, sh);
    // a tenth nearer than the ground: the ground's own depth never hides it, and what
    // stands on shadowed ground is in the shadow too
    gl_FragDepth = depth_of(tg * 0.9 / rl);
    return;
  }
  if (u_mode > 0.5) {
    // (five samples: the mist has no edges to keep, and the march's uneven first
    // step would show as grain)
    vec2 e = 1.2 / vec2(textureSize(u_near, 0));
    o = (texture(u_near, t) * 2.0 + texture(u_near, t + e) + texture(u_near, t - e) + texture(u_near, t + vec2(e.x, -e.y)) + texture(u_near, t + vec2(-e.x, e.y))) / 6.0;
    gl_FragDepth = 0.0;
  } else {
    o = texture(u_far, t);
    // (the depth is three bytes: read whole, never blended between pixels)
    vec4 d = texelFetch(u_depth, ivec2(t * vec2(textureSize(u_depth, 0))), 0);
    gl_FragDepth = (d.r * 65280.0 + d.g * 255.0 + d.b) / 65535.0;
  }
  if (o.a < 0.002) discard;
}
