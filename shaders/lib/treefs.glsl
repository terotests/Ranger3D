// A tree's pixels (mesh/mesh.fs under RG_TREE; lib/tree.glsl has the wind):
// one mesh has the bark (u at or below 0, its picture rg_ntex) and the
// leaves (u from 1 to 2, rg_tex, cut out by its alpha). rg_bump 1: the
// bark's picture is the engine's (its shade and normal, rg_gl treetex.rs);
// 0: a game's own picture (its colours).

// The bark's picture at uv. The engine's is laid twice, the second turned round
// the branch and moved along it, and one gives way to the other here and there:
// its repeats do not show up the trunk.
vec4 rg_bark(vec2 uv, vec2 dx, vec2 dy) {
  vec4 a = textureGrad(rg_ntex, uv, dx, dy);
  if (rg_bump < 0.5) return a;
  float k = sin(uv.y * 2.17 + 1.3 * sin(uv.x * 6.2831853)) + sin(uv.y * 0.91 + 1.0);
  return mix(a, textureGrad(rg_ntex, uv + vec2(0.43, 0.37), dx, dy), smoothstep(-0.12, 0.12, k));
}

// The picture at uv, what it leaves out thrown away.
vec4 rg_tree_picture(vec2 uv) {
  // (the differences before the branch: the mipmaps' choice needs them)
  vec2 dx = dFdx(uv), dy = dFdy(uv);
  if (uv.x > 0.5) {
    if (rg_textured < 0.5) return vec4(1.0);
    vec4 c = textureGrad(rg_tex, vec2(uv.x - 1.0, uv.y), dx, dy);
    // smaller mipmaps are ever thinner: made up for, so that a far crown stays full
    vec2 s = vec2(textureSize(rg_tex, 0));
    float lod = 0.5 * log2(max(max(dot(dx * s, dx * s), dot(dy * s, dy * s)), 1e-8));
    if (c.a * (1.0 + clamp(lod, 0.0, 6.0) * 0.12) < 0.5) discard;
    return vec4(c.rgb, 1.0);
  }
  vec4 b = rg_bark(uv, dx, dy);
  // (the engine's: a shade, and how warm its colour is)
  float w = b.a * 2.0 - 1.0;
  return rg_bump > 0.5 ? vec4(b.r * vec3(1.0 + 0.16 * w, 1.0, 1.0 - 0.30 * w), 1.0) : vec4(b.rgb, 1.0);
}

// The light on it: the bark's bumps, the sun through the leaves. sh: how much
// of the sun a shadow takes (0..1).
void rg_tree_light(vec2 uv, vec4 tx, vec3 v, float sh, inout vec3 n, inout vec3 col, inout vec3 dk) {
  float ll = length(v_ld);
  vec3 l = ll > 1e-12 ? v_ld / ll : n;
  float nl = dot(n, l);
  vec3 d = vec3(0.0);
  if (uv.x > 0.5) {
    // a leaf with the sun behind it glows, most when looked at against the sun
    float through = max(-nl, 0.0) * 0.40 + 0.14 + 0.55 * pow(max(dot(v, l), 0.0), 5.0);
    d = v_lc * through * (1.0 - 0.75 * sh) * vec3(1.10, 1.05, 0.45);
  } else if (rg_bump > 0.5) {
    vec2 b = rg_bark(uv, dFdx(uv), dFdy(uv)).yz * 2.0 - 1.0;
    // round and along the branch, from how the places change on the screen
    vec3 q = v_p - rg_eye;
    vec3 p1 = dFdx(q), p2 = dFdy(q);
    vec2 u1 = dFdx(uv), u2 = dFdy(uv);
    vec3 a = cross(p2, n), c = cross(n, p1);
    vec3 t = a * u1.x + c * u2.x, s = a * u1.y + c * u2.y;
    float m = max(dot(t, t), dot(s, s));
    if (m > 1e-30) {
      vec3 nb = normalize(n * sqrt(max(1.0 - dot(b, b), 0.05)) + (t * b.x + s * b.y) * inversesqrt(m));
      d = v_lc * (max(dot(nb, l), 0.0) - max(nl, 0.0)) * (1.0 - sh);
      // (the sky's light from above, so that the shaded side has its bumps too)
      d += v_amb * 0.45 * (nb.y - n.y);
      n = nb;
    }
  }
  col += v_base * d;
  dk += d;
}
