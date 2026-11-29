#version 300 es
// GPU particles (rg.three add { shape: "particles" }, scene3d.rs `Particles`):
// nothing is simulated a frame; each particle's place, size and colour are a
// function of its random numbers (8 an instance, made once) and the time, so
// thousands cost the CPU nothing. Each is a quad facing the eye (corner by
// gl_VertexID), soft and round in particles.fs, depth tested, not writing
// depth, premultiplied (alpha 0: added light).
//   field: the particles fill a box round the object's place and stay put in
//          the world (drifting by `v`) as the box follows it: marine snow,
//          dust in the air, rain.
//   stream: they leave the object's place in a cone, live their lives and
//          are born again: bubbles, sparks, smoke, a fountain.
precision highp float;
layout(location = 0) in vec4 a_r0;
layout(location = 1) in vec4 a_r1;
// rg_shader gpu.rs `PU`: mode, time, count, -; box or way + spread; offset or
// v + sway; speed min max, life min max; g + sway phase; size start end, edge
// fade, near fade; colour + alpha at the start; at the end; brightness
uniform vec4 rg_pu[10];
// the object's place, relative to the first eye
uniform vec3 rg_at;
#include "lib/view.glsl"
uniform float rg_time;
uniform float rg_water, rg_surface, rg_scatter, rg_caustics, rg_cscale;
uniform vec3 rg_wcolor, rg_absorb, rg_sun, rg_suncol, rg_sky;
#include "lib/water.glsl"
#include "lib/fogat.glsl"
out vec2 v_q;
out vec4 v_c;

const float TAU = 6.28318531;

void main() {
  int c = gl_VertexID % 6;
  vec2 corner = vec2(c == 1 || c == 2 || c == 4 ? 1.0 : -1.0, c == 2 || c == 4 || c == 5 ? 1.0 : -1.0);
  v_q = corner;
  vec4 u0 = rg_pu[0], u1 = rg_pu[1], u2 = rg_pu[2], u3 = rg_pu[3], u4 = rg_pu[4], u5 = rg_pu[5];
  float t = u0.y;
  vec3 p;
  float k, size, alpha = 1.0;
  if (u0.x < 0.5) {
    // field: the box's place (its middle at the object) by the drift, wrapped
    vec3 box = max(u1.xyz, vec3(1e-4));
    p = mod(a_r0.xyz * box + u2.xyz, box) - box * 0.5;
    k = a_r0.w;
    size = mix(u5.x, u5.y, a_r1.x);
    // faint towards the box's sides, so that none pops in or out
    vec3 e = abs(p) * 2.0 / box;
    float m = max(e.x, max(e.y, e.z));
    alpha = 1.0 - smoothstep(1.0 - max(u5.z, 1e-3), 1.0, m);
  } else {
    // stream: born again every life; the way in a cone round u1.xyz
    float life = mix(u3.z, u3.w, a_r0.x);
    float age = mod(t + a_r0.y * life, life);
    if (t - age < 0.0) {
      gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
      v_c = vec4(0.0);
      return;
    }
    k = age / life;
    float ct = 1.0 - a_r0.z * (1.0 - cos(u1.w));
    float st = sqrt(max(1.0 - ct * ct, 0.0));
    float ph = a_r0.w * TAU;
    vec3 d = normalize(u1.xyz + vec3(0.0, 1e-6, 0.0));
    vec3 a = abs(d.y) < 0.99 ? vec3(0.0, 1.0, 0.0) : vec3(1.0, 0.0, 0.0);
    vec3 x = normalize(cross(a, d)), y = cross(d, x);
    vec3 way = d * ct + (x * cos(ph) + y * sin(ph)) * st;
    vec3 vel = way * mix(u3.x, u3.y, a_r1.x) + u2.xyz;
    p = vel * age + 0.5 * u4.xyz * age * age;
    size = mix(u5.x, u5.y, k);
    alpha = smoothstep(0.0, 0.08, k) * (1.0 - smoothstep(0.85, 1.0, k));
  }
  // swaying (the swell): each its own way round
  p += u2.w * vec3(sin(u4.w + a_r1.y * TAU), 0.0, sin(u4.w + a_r1.z * TAU));
  vec4 col = mix(rg_pu[6], rg_pu[7], k);
  vec3 q = rg_at - RG_OFF + p;
  float dist = length(q);
  // none big right at the eye
  alpha *= col.a * smoothstep(u5.w, u5.w * 2.0 + 1e-4, dist);
  vec3 fk, fadd;
  fog_at(q, fk, fadd);
  vec3 rgb = col.rgb * rg_pu[8].x;
  // added light fades in the water as it goes; a see-through one takes the water's colour too
  rgb = u0.w > 0.5 ? rgb * fk : rgb * fk + fadd;
  v_c = vec4(rgb * alpha, u0.w > 0.5 ? 0.0 : alpha);
  gl_Position = rg_clip(q + (rg_vr * corner.x + rg_vu * corner.y) * size, 0.0);
}
