// The scene's air (rg.three scene { fog }) for a point q relative to the eye,
// the eye at height eyey: what reaches the eye of colour c is c * k + add
// (scene3d.rs `fog_amount`). fog: mode (0 none, 1 linear, 2 exp, 3 exp2),
// then linear: near, far; exp, exp2: density, the height the air thins from;
// w: how fast it thins upwards (1/units, 0: the same at every height).
// Used at the corners (lib/fogat.glsl) and per pixel (mesh/mesh.fs, plain.fs).
float rg_fog_amount(vec3 q, float eyey, vec4 fog) {
  float dist = length(q);
  if (fog.x < 1.5) {
    return fog.z > fog.y ? clamp((dist - fog.y) / (fog.z - fog.y), 0.0, 1.0) : 0.0;
  }
  // the air's thickness along the way: density over the way times how much
  // of it there is on average between the eye's height and the point's
  float od = fog.y * dist;
  if (fog.w > 0.0) {
    float a = fog.w * (eyey - fog.z), b = fog.w * (eyey + q.y - fog.z);
    float d = b - a;
    od *= abs(d) < 1e-4 ? exp(-a) : (exp(-a) - exp(-b)) / d;
  }
  return fog.x < 2.5 ? 1.0 - exp(-od) : 1.0 - exp(-od * od);
}

void rg_fog_mix(vec3 q, float eyey, vec4 fog, vec3 fogc, out vec3 k, out vec3 add) {
  float f = rg_fog_amount(q, eyey, fog);
  k = vec3(1.0 - f);
  add = fogc * f;
}
