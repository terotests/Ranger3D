// The sun's shadow map (rg.three scene { shadows }, rg_gl meshes.rs): a
// square round rg_shc.xyz (relative to the first eye), seen along the way to
// the sun rg_shl.xyz, rg_shl.w its half size, rg_shd.x its half depth,
// rg_shd.y the bias, rg_shd.z the shadowing light's index, rg_shc.w its pixels.
uniform vec4 rg_shc, rg_shl, rg_shd;

// the map's x and y ways for the way to the sun l (scene3d.rs `shadow_basis`)
void rg_shadow_basis(vec3 l, out vec3 x, out vec3 y) {
  vec3 a = abs(l.y) < 0.99 ? vec3(0.0, 1.0, 0.0) : vec3(1.0, 0.0, 0.0);
  x = normalize(cross(a, l));
  y = cross(l, x);
}

// p (relative to the first eye) on the map: x, y, depth in -1..1 (nearer the sun smaller)
vec3 rg_shadow_ndc(vec3 p) {
  vec3 x, y;
  rg_shadow_basis(rg_shl.xyz, x, y);
  vec3 s = p - rg_shc.xyz;
  return vec3(dot(s, x) / rg_shl.w, dot(s, y) / rg_shl.w, -dot(s, rg_shl.xyz) / rg_shd.x);
}
