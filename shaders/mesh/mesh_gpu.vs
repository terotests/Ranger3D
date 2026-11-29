#version 300 es
// A mesh drawn through a game's mesh() hook from corners kept on the GPU
// (scene3d.rs `mgpu`, rg_gl meshes.rs): what mesh.vs gets from the engine's
// CPU for each eye and frame is worked out here. The corners stay in the
// mesh's own frame (sized, not turned); the engine gives the turn, the view
// and the light (ambient and up to four directional lights) each draw, so a
// turning rock costs the CPU nothing. The light is the engine's
// (scene3d.rs light_parts, horizon_light): n . l of each directional light,
// all of it times how much of the strongest one the mesh's own horizon lets
// through at the corner.
precision highp float;
precision highp int;
layout(location = 0) in vec3 ps;     // from the mesh's middle, in its own frame
layout(location = 1) in vec3 pn;     // the smooth normal, in its own frame
layout(location = 2) in vec3 base;   // the corner's own colour
layout(location = 3) in vec4 h0;     // its horizon in 16 directions, 0..1 = -90..90 degrees
layout(location = 4) in vec4 h1;
layout(location = 5) in vec4 h2;
layout(location = 6) in vec4 h3;
layout(location = 7) in vec2 uv;     // the place on the object's picture (times textureRepeat)
uniform vec4 xf;
uniform vec3 g_m0, g_m1, g_m2;       // the mesh's frame into view space (the view's rows times the turn)
uniform vec3 g_t;                    // the mesh's middle in view space
uniform vec4 g_p;                    // the screen's middle x, y (the game's units), the focal length
uniform vec2 g_d;                    // depth: clip z = g_d.x * z - g_d.y
uniform vec3 g_r0, g_r1, g_r2;       // the turn's rows: the mesh's frame into the world
uniform vec3 g_pos;                  // the mesh's middle in the world
uniform vec3 g_amb;                  // ambient light
uniform float g_uvk;                 // 1: the corners have places on a picture
uniform vec4 g_sun;                  // the strongest directional light's way in the mesh's frame; w 1: it has horizons
uniform vec3 g_l0, g_c0, g_l1, g_c1, g_l2, g_c2, g_l3, g_c3;   // directional lights: way, colour times intensity
out vec3 v_p; out vec3 v_n; out vec3 v_col; out vec3 v_base; out vec3 v_amb; out vec3 v_sun;
// (mesh.fs's picture)
out vec2 v_uv; out vec3 v_dk;
// (mesh.fs's normal map: none here)
out vec3 v_lc; out vec3 v_ld;
// (mesh.fs's per-pixel air: none here, the corners carry it)
out vec3 v_fq; flat out vec4 v_fog; flat out vec3 v_fogc; flat out float v_fey;
flat out float v_uvw;   // (the corners' places: mesh.fs)

// scene3d.rs horizon_light: up is the way out from the middle through the corner
float horizonLight(vec3 up, vec3 l) {
  vec3 e = cross(vec3(0.0, 1.0, 0.0), up);
  vec3 east = dot(e, e) < 1e-12 ? vec3(1.0, 0.0, 0.0) : normalize(e);
  vec3 north = cross(up, east);
  float le = dot(l, east), ln = dot(l, north), lu = dot(l, up);
  float elev = atan(lu, max(sqrt(le * le + ln * ln), 1e-9));
  float f = mod(atan(ln, le) / 6.28318531 * 16.0, 16.0);
  int i = min(int(f), 15);
  float t = f - float(i);
  float hs[16] = float[16](h0.x, h0.y, h0.z, h0.w, h1.x, h1.y, h1.z, h1.w, h2.x, h2.y, h2.z, h2.w, h3.x, h3.y, h3.z, h3.w);
  float a = (hs[i] - 0.5) * 3.14159265, b = (hs[(i + 1) % 16] - 0.5) * 3.14159265;
  float hz = a * (1.0 - t) + b * t;
  float k = clamp((elev - hz) / 0.12 + 0.5, 0.0, 1.0);
  return k * k * (3.0 - 2.0 * k);
}

void main() {
  v_fq = vec3(0.0); v_fog = vec4(0.0); v_fogc = vec3(0.0); v_fey = 0.0; v_uvw = 0.0;
  vec3 n = vec3(dot(g_r0, pn), dot(g_r1, pn), dot(g_r2, pn));
  v_p = vec3(dot(g_r0, ps), dot(g_r1, ps), dot(g_r2, ps)) + g_pos;
  v_n = n;
  vec3 sun = g_c0 * max(dot(n, g_l0), 0.0) + g_c1 * max(dot(n, g_l1), 0.0) + g_c2 * max(dot(n, g_l2), 0.0) + g_c3 * max(dot(n, g_l3), 0.0);
  if (g_sun.w > 0.5) sun *= horizonLight(normalize(ps), g_sun.xyz);
  v_sun = sun;
  v_amb = g_amb;
  v_base = base;
  v_col = base * (g_amb + sun);
  v_uv = uv;
  v_dk = (g_amb + sun) * g_uvk;
  v_lc = vec3(0.0);
  v_ld = vec3(0.0, 1.0, 0.0);
  vec3 v = vec3(dot(g_m0, ps), dot(g_m1, ps), dot(g_m2, ps)) + g_t;
  // screen x = cx + v.x / z * focal, y = cy - v.y / z * focal, then xf; times z
  // (no division: the GPU cuts what is behind the eye)
  float x = (g_p.x * xf.x + xf.z) * v.z + v.x * g_p.z * xf.x;
  float y = (g_p.y * xf.y + xf.w) * v.z - v.y * g_p.z * xf.y;
  gl_Position = vec4(x, y, g_d.x * v.z - g_d.y, v.z);
}
