// Trees (rg.three add { shape: "tree" }; rg3d tree.rs): the wind and the
// leaves' cut-out, for gmesh.vs, shadow.vs, mesh.fs and shadow.fs under
// RG_TREE. A tree's corner has in a_lp how the wind moves it: its height
// (0..1 of the tree's), how far out from the trunk (0..1) and how loose
// it is (a leaf's tip 1), and in a_uv its place on the bark's picture (u at or
// below 0) or the leaves' (u from 1 to 2).

// the wind's way (x, z), its strength (0 none, 1 a fresh wind) and time (s)
uniform vec4 u_wind;

// How far the wind has moved a corner p (the tree's units), in the world.
// w: a_lp; inst: the tree's own number and its height in the world.
vec3 rg_sway(vec3 p, vec3 w, vec2 inst) {
  float t = u_wind.w, ph = inst.x;
  vec3 dir = vec3(u_wind.x, 0.0, u_wind.y);
  float gust = 0.6 + 0.4 * sin(t * 0.43 + ph) * sin(t * 0.29 + ph * 1.7);
  // the whole tree leans and swings
  float lean = (0.35 + 0.65 * sin(t * 1.1 + ph)) * gust * pow(w.x, 1.6) * 0.030;
  // the branches bob, each in its own time
  float a = t * 1.9 + ph + p.x * 0.9 + p.z * 1.3;
  vec3 bob = vec3(0.4 * sin(a), sin(a * 0.87 + 1.0), 0.4 * cos(a)) * w.y * gust * 0.012;
  // the leaves flutter
  float b = t * 6.0 + dot(p, vec3(7.0, 5.0, 9.0));
  vec3 fl = vec3(sin(b), sin(b * 1.3 + 2.0), cos(b * 0.9)) * w.z * (0.4 + 0.6 * gust) * 0.004;
  return (dir * lean + bob + fl) * u_wind.z * inst.y;
}
