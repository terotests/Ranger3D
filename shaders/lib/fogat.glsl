// (needs lib/view.glsl, lib/water.glsl and the water's uniforms first)
#include "lib/fog.glsl"
// what reaches the eye of colour c at q (relative to the eye) through the fog
// or the water: c * k + add (scene3d.rs `fogged_at`)
void fog_at(vec3 q, out vec3 k, out vec3 add) {
  float dist = length(q);
  if (rg_water > 0.5) {
    vec3 d = dist > 1e-9 ? q / dist : vec3(0.0, 0.0, -1.0);
    k = exp(-(rg_absorb + rg_scatter) * dist);
    add = water_inscatter(rg_eye.y, d, dist);
  } else if (rg_fog.x > 0.5) {
    rg_fog_mix(q, rg_eye.y, rg_fog, rg_fogc, k, add);
  } else {
    k = vec3(1.0);
    add = vec3(0.0);
  }
}
