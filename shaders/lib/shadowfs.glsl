// The sun's shadow at a pixel (lib/shadow.glsl): sc its place on the map
// (0..1, the depth less the bias), 1 lit, 0 in shadow; lit outside the map,
// fading out towards its sides.
uniform highp sampler2DShadow rg_shadow;
float rg_sunlit(vec3 sc) {
  vec2 e = abs(sc.xy - 0.5) * 2.0;
  float out_ = smoothstep(0.8, 1.0, max(e.x, e.y));
  if (out_ >= 1.0 || sc.z >= 1.0) return 1.0;
  return mix(texture(rg_shadow, sc), 1.0, out_);
}
