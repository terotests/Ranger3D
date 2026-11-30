// `bend` (rg.three add / set): a mesh bent sideways (its own z) along its own
// x, the front at +x, as a fish's body goes when it swims. rg_bend: the
// tail's swing in lengths, the phase, the waves the body holds, a steady
// bow (per instance); rg_span: the mesh's front x and one over its length
// (mesh/gmesh.vs and mesh/shadow.vs declare both).
// The swing is least a quarter of the way back and greatest at the tail;
// scene3d.rs `bend_shift` is the same on the CPU.

// the corner bent; `slope`: how far sideways a step forwards goes there
vec3 rg_bent(vec3 p, vec4 rg_bend, vec2 rg_span, out float slope) {
  slope = 0.0;
  if (rg_span.y <= 0.0 || (rg_bend.x == 0.0 && rg_bend.w == 0.0)) return p;
  float s = clamp((rg_span.x - p.x) * rg_span.y, 0.0, 1.0);
  float a = rg_bend.x * (0.2 - 0.8 * s + 1.6 * s * s);
  float da = rg_bend.x * (-0.8 + 3.2 * s);
  float k = 6.2831853 * rg_bend.z;
  float w = rg_bend.y - k * s;
  float sn = sin(w), cs = cos(w);
  p.z += (a * sn + rg_bend.w * s * s) / rg_span.y;
  slope = -(da * sn - a * k * cs + 2.0 * rg_bend.w * s);
  return p;
}
