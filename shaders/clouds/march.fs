#version 300 es
// A layer of clouds with thickness (rg.three "clouds"), one ray a pixel of a
// small picture (crates/rg_gl/src/clouds.rs lays it into the frame).
//
// The layer's own frame: x and z level, y up, metres; the ground is a ball
// that curves away below (a height is y + what the ground has dropped). The
// clouds stand between `base` and `top`: where they are comes from the sky's
// map (cloudnoise.rs: islands of many sizes), each island a dome that narrows
// upwards with a flat base, cut into billows by the volume noise.
//
// Light: the sun through the cloud above (three looks towards the sun), spread
// by the droplets (bright edges against the sun, a soft glow from deep inside),
// and the sky's light from above with the ground's from below, so tops are
// white and bases grey. Clouds far away take the air's colour.
//
// Three pictures come out: the mist nearer than `split` (laid over everything),
// the clouds beyond it (with the shadows they throw on the ground), and how far
// those are (for the depth test against the scene's meshes).
precision highp float;
precision highp sampler3D;
uniform sampler2D u_map;
uniform sampler3D u_noise;
uniform vec3 u_r, u_u, u_f;      // the camera's right, up and forward in the layer's frame
uniform vec4 u_view;             // the view's width and height in units, its centre
uniform float u_focal;
uniform vec3 u_eye;              // x, z: the eye in the layer's map (wrapped), y: its height over the origin's level
uniform vec3 u_off;              // x, y: the eye's level offset from the origin; z: 1 / (2 * the ground's radius)
uniform vec4 u_slab;             // base, top, the high layer's height (0: none), the range
uniform vec3 u_sun;              // towards the sun
uniform vec3 u_suncol, u_sky, u_ground, u_haze;
uniform vec4 u_par;              // cover, density (1/m), scale, opacity
uniform vec4 u_par2;             // haze (1/m), the shadows' strength, steps, split (m)
uniform vec4 u_par3;             // the depth's near and far, dither, the high layer's amount
uniform vec4 u_spot[4];          // x, z (from the eye), radius, amount (under 0: a clearing)
in vec2 t;
layout(location = 0) out vec4 o_near;
layout(location = 1) out vec4 o_far;
layout(location = 2) out vec4 o_depth;

const float MAP = 25600.0;       // metres across the sky's map at scale 1
const float BILLOW = 2560.0;     // metres across the volume noise (the map's tenth: both wrap together)
const float BIG = 1e9;

float height(vec3 p) { vec2 q = u_off.xy + p.xz; return u_eye.y + p.y + dot(q, q) * u_off.z; }

// how far inside a cloud's outline the column at p is (over 0: inside)
float column(vec3 p, float lod) {
  vec2 c = u_eye.xz + p.xz;
  float m = textureLod(u_map, c / (MAP * u_par.z), lod).r;
  float wide = textureLod(u_map, c.yx / (MAP * u_par.z * 5.0) + 0.37, max(lod - 2.4, 0.0)).g;
  // (the threshold that leaves about `cover` of the sky under cloud)
  float s = m + (wide - 0.5) * 0.4 - (0.82 - u_par.x + 0.36 * u_par.x * u_par.x);
  for (int i = 0; i < 4; i++) {
    vec4 sp = u_spot[i];
    if (sp.z > 0.0) {
      float k = 1.0 - smoothstep(0.0, 1.0, length(p.xz - sp.xy) / sp.z);
      s = sp.w < 0.0 ? s + sp.w * k : max(s, mix(s, sp.w + (m - 0.5) * 0.25, k));
    }
  }
  return s;
}
// the dome: wide at the flat base, narrower upwards; 0 at its outline, towards 1 deep inside
float dome(float s, float hn) {
  float a = s - 0.34 * hn * hn - 0.01;
  return smoothstep(0.0, 0.3, a) * smoothstep(0.0, 0.08, hn) * smoothstep(1.0, 0.75, hn);
}
// the cloud without its billows (for the light's long way and the shadows)
float soft(vec3 p, float lod) {
  float hn = (height(p) - u_slab.x) / (u_slab.y - u_slab.x);
  if (hn <= 0.0 || hn >= 1.0) return 0.0;
  return smoothstep(0.1, 0.6, dome(column(p, lod), hn));
}
// the cloud with its billows; `fine`: with the small ones too; `may`: over 0 where
// a cloud can be at all (the dome at its widest), for the long steps through clear air
float cloud(vec3 p, float lod, bool fine, out float hn, out float may) {
  float h = height(p);
  hn = (h - u_slab.x) / (u_slab.y - u_slab.x);
  may = 0.0;
  if (hn <= 0.0 || hn >= 1.0) return 0.0;
  float s = column(p, min(lod, 2.5));
  float up = smoothstep(0.0, 0.3, hn);
  may = s + 0.175 * up - 0.34 * hn * hn - 0.01;
  if (may <= 0.0) return 0.0;
  vec3 q = vec3(u_eye.x + p.x, h, u_eye.z + p.z) / (BILLOW * u_par.z);
  vec4 n = textureLod(u_noise, q, max(lod - 0.5, 0.0));
  // towers: round heaps push the top up and the sides out (more the higher)
  float d = dome(s + (n.a - 0.42) * 0.3 * up, hn);
  // billows: the noise cuts into the sides (less low down: the base stays flat)
  d -= (1.0 - n.r) * 0.75 * (0.25 + 0.75 * up);
  if (d <= 0.0) return 0.0;
  if (fine && lod < 2.0) {
    float f = textureLod(u_noise, q * 6.0 + 0.21, lod).g;
    // (wisps: plain noise frays the outline too)
    d -= ((1.0 - f) * 0.2 + (1.0 - n.b) * 0.12) * (1.0 - lod / 2.0) * (1.0 - d);
  }
  // thin at the outline, thick only well inside: the edge is mist, not a wall
  float e = clamp(d / (0.5 + 0.1 * lod), 0.0, 1.0);
  return e * e * (3.0 - 2.0 * e) * (0.35 + 0.65 * e);
}
// where the ray is at height H: the two distances (BIG when it never is)
vec2 at_height(float a, float b, float c, float H) {
  float cc = c - H;
  if (a < 1e-13) return abs(b) < 1e-9 ? vec2(BIG) : vec2(-cc / b);
  float disc = b * b - 4.0 * a * cc;
  if (disc < 0.0) return vec2(BIG);
  float q = -0.5 * (b + (b < 0.0 ? -1.0 : 1.0) * sqrt(disc));
  float t1 = q / a, t2 = abs(q) > 1e-12 ? cc / q : t1;
  return vec2(min(t1, t2), max(t1, t2));
}
float first_ahead(vec2 r) { return r.x > 0.0 && r.x < BIG ? r.x : (r.y > 0.0 && r.y < BIG ? r.y : BIG); }
float phase(float c, float g) { return (1.0 - g * g) / pow(1.0 + g * g - 2.0 * g * c, 1.5); }

void main() {
  vec2 px = vec2(t.x * u_view.x, (1.0 - t.y) * u_view.y);
  vec3 ru = u_f + u_r * ((px.x - u_view.z) / u_focal) + u_u * ((u_view.w - px.y) / u_focal);
  float rl = length(ru);
  vec3 d = ru / rl;
  // the ray's height by the way gone: c + b t + a t t
  float a = dot(d.xz, d.xz) * u_off.z;
  float b = d.y + 2.0 * dot(u_off.xy, d.xz) * u_off.z;
  float c = u_eye.y + dot(u_off.xy, u_off.xy) * u_off.z;
  float base = u_slab.x, top = u_slab.y, range = u_slab.w;
  vec2 rb = at_height(a, b, c, base), rt = at_height(a, b, c, top);
  float tg = c > 0.0 ? first_ahead(at_height(a, b, c, 0.0)) : BIG;
  float te = BIG, tx = BIG;
  if (c >= top) {
    if (rt.x > 0.0 && rt.x < BIG) { te = rt.x; tx = rb.x > te && rb.x < BIG ? rb.x : rt.y; }
  } else if (c > base) {
    te = 0.0;
    tx = min(first_ahead(rb), first_ahead(rt));
  } else {
    te = first_ahead(rb);
    tx = first_ahead(rt);
    if (tg < te) te = BIG;
  }
  tx = min(tx, range);
  vec3 cn = vec3(0.0), cf = vec3(0.0);
  float tn = 1.0, tf = 1.0, zsum = 0.0, wsum = 0.0;
  float split = u_par2.w, dens = u_par.y;
  float cs = dot(d, u_sun);
  float ph = mix(phase(cs, 0.72), phase(cs, -0.2), 0.5);
  // the high ice layer: a sheet, seen through from below and from above
  float ice = 0.0, tice = BIG;
  vec3 icecol = vec3(0.0);
  if (u_slab.z > 0.0 && u_par3.w > 0.0) {
    tice = first_ahead(at_height(a, b, c, u_slab.z));
    if (tice < range * 3.0 && tice < tg) {
      vec2 q = u_eye.xz + d.xz * tice;
      float s1 = textureLod(u_map, q / (MAP * u_par.z * 2.5) + 0.11, 0.0).b, s2 = textureLod(u_map, q.yx / (MAP * u_par.z), 0.0).b;
      float steep = abs(b + 2.0 * a * tice);
      ice = u_par3.w * smoothstep(0.42, 0.85, s1 * 0.75 + s2 * 0.35) * min(1.0 / max(steep, 0.12), 3.5) * 0.3;
      ice *= smoothstep(0.0, 500.0, abs(c - u_slab.z)) * (1.0 - smoothstep(range * 1.5, range * 3.0, tice));
      ice = clamp(ice, 0.0, 0.85);
      icecol = u_suncol * (0.5 + 0.25 * phase(cs, 0.6)) + u_sky * 0.35;
      icecol = mix(1.0 - exp(-icecol * 1.3), u_haze, 1.0 - exp(-tice * u_par2.x * 0.5));
    }
  }
  if (ice > 0.0 && tice <= te) {
    if (tice < split) { cn += tn * ice * icecol; tn *= 1.0 - ice; }
    else { cf += tf * ice * icecol; zsum += tf * ice * tice; wsum += tf * ice; tf *= 1.0 - ice; }
    ice = 0.0;
  }
  if (te < tx) {
    int n = int(u_par2.z);
    // (the dither only for an eye inside the layer, where the steps would show as rings:
    // elsewhere every ray starts at the layer's own face, so what it finds depends on
    // the ray alone. A pattern fixed to the screen's pixels made the clouds' thin
    // edges come and go as the head moved, and differently in each eye.)
    float jit = te <= 0.0 ? fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715)))) * u_par3.z : 0.0;
    // long steps through clear air (longer far away), short ones inside a cloud: a
    // long step that lands in a cloud is taken again in short ones
    // Long steps through air where no cloud can be, short ones where one can. A long
    // step that lands where a cloud can be is taken again in short ones, and a cloud's
    // face is found by halving the short step that crossed it, so every pixel starts
    // at the face itself (no terraces, no grain). Far away both steps grow.
    // (the first sample a little way in, differently in every pixel: an eye inside a
    // cloud would see the steps as rings otherwise)
    float tt = te + jit * max(42.0 * u_par.z, 0.012 * te), prev = 0.0, last = 0.0, spent = 0.0, fn = float(n);
    float until = -1.0;
    bool clear = true, first = true;
    for (int i = 0; i < 200; i++) {
      if (spent >= fn || tt >= tx) break;
      spent += 1.0;
      // (the steps lengthen as the ray's samples run out, so a ray with few of them
      // still gets through its clouds: coarser, never cut off in the middle)
      float used = spent / fn;
      float small = max(42.0 * u_par.z, 0.012 * tt) * (1.0 + 3.0 * used * used), big = 4.2 * small;
      vec3 p = d * tt;
      float lod = clamp(log2(small / (45.0 * u_par.z)), 0.0, 6.0);
      float hn, may;
      float dn = cloud(p, lod, true, hn, may);
      if (may <= 0.0 && tt < until) {
        // on the way again over a long step that reached a cloud's place: shorter steps
        // up to where it landed (a long one would land there again, for ever)
        last = small * 2.2;
        tt += last; prev = 0.0;
        continue;
      }
      if (may <= 0.0) {
        // clear air (the first long step of a ray is a part of one: the dither)
        last = first ? big * (0.3 + 0.7 * jit) : big;
        tt += last; prev = 0.0; clear = true; first = false;
        continue;
      }
      if (clear && !first) {
        // a long step into where a cloud can be: again from its start, in short steps
        clear = false;
        until = tt;
        tt = max(tt - last, te) + small * 0.5;
        last = small;
        continue;
      }
      clear = false; first = false;
      if (dn > 0.004 && prev <= 0.004 && last > 0.0) {
        float lo = tt - last, hi = tt;
        for (int k = 0; k < 4; k++) {
          float mid = 0.5 * (lo + hi);
          float h3, m3;
          if (cloud(d * mid, lod, true, h3, m3) > 0.004) hi = mid; else lo = mid;
        }
        spent += 2.0;
        // the first short step starts at the face
        tt = lo + small * 0.5;
        p = d * tt;
        dn = cloud(p, lod, true, hn, may);
      }
      // where a cloud could be but is not: a longer step (the face is found by halving);
      // deep in a cloud, where little shows through any more: longer too
      float dt = dn > 0.004 ? small * (1.0 + 1.5 * (1.0 - tn * tf)) : small * 2.2;
      if (dn > 0.004) {
        // the sun's way through the cloud above
        float h2, m2;
        float tau = dn * 14.0 + cloud(p + u_sun * 40.0, lod + 0.5, false, h2, m2) * 70.0 + cloud(p + u_sun * 125.0, lod + 1.0, false, h2, m2) * 120.0 + soft(p + u_sun * 310.0, lod + 1.5) * 230.0;
        tau *= 0.6 * sqrt(dens * 0.02);
        float sun = exp(-tau) * ph + 0.5 * exp(-0.3 * tau) * mix(ph, 1.0, 0.6) + 0.22 * exp(-0.07 * tau);
        // the sky from above, the ground from below, less of both deep inside
        vec3 amb = mix(u_ground, u_sky, 0.15 + 0.85 * hn) * (1.0 - 0.2 * dn);
        vec3 col = min(u_suncol * sun * 0.38 + amb * 0.8, 1.0);
        col = mix(col, u_haze, 1.0 - exp(-tt * u_par2.x));
        float al = (1.0 - exp(-dn * dens * dt)) * (1.0 - smoothstep(range * 0.7, range, tt));
        if (tt < split) { cn += tn * al * col; tn *= 1.0 - al; }
        else { cf += tf * al * col; zsum += tf * al * tt; wsum += tf * al; tf *= 1.0 - al; }
        if (tf < 0.03) { tf = 0.0; break; }
      }
      prev = dn;
      last = dt;
      tt += dt;
    }
  }
  if (ice > 0.0) { cf += tf * ice * icecol; zsum += tf * ice * tice; wsum += tf * ice; tf *= 1.0 - ice; }
  // the clouds' shadows on the ground
  // (a picture of their own, in the depth picture's fourth byte: lay.fs lays it on the
  // ground at the ground's depth worked out for every pixel of the frame. As a part of
  // the far picture, at this small picture's depth, it fought the ground's own depth.)
  float zfar = wsum > 0.004 ? zsum / wsum : BIG;
  float shadow = 0.0;
  if (tg < range && u_par2.y > 0.0 && u_sun.y > 0.08 && tf > 0.05) {
    vec3 pg = d * tg;
    float lod = clamp(log2(tg / 2500.0), 0.0, 5.0) + 1.0;
    float tau = 0.0;
    for (int i = 0; i < 3; i++) {
      float hh = mix(base, top, 0.2 + 0.25 * float(i));
      tau += soft(pg + u_sun * (hh / u_sun.y), lod);
    }
    // (not where the ground is seen nearly edge on: its place is not known well there)
    float graze = smoothstep(0.012, 0.035, -(b + 2.0 * a * tg));
    shadow = (1.0 - exp(-tau * (top - base) / u_sun.y * dens * 0.2)) * u_par2.y * (1.0 - smoothstep(0.4, 1.0, tg / min(range * 0.6, 9000.0 + 5.0 * c))) * graze * u_par.w;
  }
  o_near = vec4(cn, 1.0 - tn) * u_par.w;
  o_far = vec4(cf, 1.0 - tf) * u_par.w;
  // the far part's depth as the scene's meshes have it (scene3d.rs: 1/z between the near and the far)
  float z = zfar / rl;
  float dp = clamp((1.0 / u_par3.x - 1.0 / max(z, u_par3.x)) / (1.0 / u_par3.x - 1.0 / u_par3.y), 0.0, 1.0);
  // (three bytes: two left the far clouds' depth too coarse against a far building)
  float hi = floor(dp * 65535.0);
  float lo = floor((dp * 65535.0 - hi) * 255.0 + 0.5);
  o_depth = vec4(floor(hi / 256.0) / 255.0, mod(hi, 256.0) / 255.0, lo / 255.0, shadow);
}
