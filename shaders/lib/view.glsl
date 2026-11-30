// The view of a GPU draw (mesh/gmesh.vs, particles/particles.vs): what
// scene3d.rs hands over a frame (rg_shader gpu.rs `GENV`), one eye's or,
// with RG_MV (both eyes in one pass, OVR_multiview2), each view's by
// gl_ViewID_OVR. Places are relative to the eye (world minus rg_eye).
#ifdef RG_MV
// both eyes in one pass (OVR_multiview2): what differs between them by the
// view drawn; the objects are placed from the first eye, rg_offs[v] is
// where eye v is from it
uniform vec4 xfs[2];
uniform vec3 rg_vrs[2], rg_vus[2], rg_vfs[2];
uniform vec4 rg_projs[2], rg_depths[2], rg_fogs[2];
uniform vec3 rg_fogcs[2];
uniform vec4 rg_ls[80];
uniform int rg_nls[2];
uniform vec3 rg_eyes[2], rg_offs[2];
#define RG_V int(gl_ViewID_OVR)
// each by a constant index (a choice by the view, not a[RG_V]): on the Quest
// (Adreno) an array indexed by gl_ViewID_OVR is suspected of a wrong second view
#define RG_PICK(a) (RG_V == 0 ? a[0] : a[1])
#define xf RG_PICK(xfs)
#define rg_vr RG_PICK(rg_vrs)
#define rg_vu RG_PICK(rg_vus)
#define rg_vf RG_PICK(rg_vfs)
#define rg_proj RG_PICK(rg_projs)
#define rg_depth RG_PICK(rg_depths)
#define rg_fog RG_PICK(rg_fogs)
#define rg_fogc RG_PICK(rg_fogcs)
#define rg_nl RG_PICK(rg_nls)
#define rg_eye RG_PICK(rg_eyes)
#define RG_L(i) (RG_V == 0 ? rg_ls[(i)] : rg_ls[40 + (i)])
#define RG_OFF RG_PICK(rg_offs)
// the eye for mesh.fs (its rg_eye)
flat out vec3 v_eye;
#else
uniform vec4 xf;
// the view: right, up, forward; focal, centre x, y; depth's near and far ends
uniform vec3 rg_vr, rg_vu, rg_vf;
uniform vec4 rg_proj;   // focal, cx, cy, 0
uniform vec4 rg_depth;  // dn, df
uniform vec4 rg_fog;    // mode (0 none, 1 linear, 2 exp, 3 exp2), near or density, far or height, thinning (lib/fog.glsl)
uniform vec3 rg_fogc;
// lights: 5 vec4 each (gpu.rs GLIGHT): place or way + kind (0 ambient, 1
// directional, 2 lamp, 3 env), colour + intensity, range + cone cos + cone,
// cone way, sky
uniform vec4 rg_l[40];
uniform int rg_nl;
uniform vec3 rg_eye;
#define RG_L(i) rg_l[i]
#define RG_OFF vec3(0.0)
#endif

// q (relative to the first eye, RG_OFF taken off already) to the screen as
// scene3d.rs projects (x right, y down; depth 1/dn - 1/z over 1/dn - 1/df,
// less bias), written so that the clip place is linear in q: GL cuts what
// crosses the near plane correctly
vec4 rg_clip(vec3 q, float bias) {
  vec3 v = vec3(dot(q, rg_vr), dot(q, rg_vu), dot(q, rg_vf));
  float f = rg_proj.x;
  float B = 1.0 / (1.0 / rg_depth.x - 1.0 / rg_depth.y);
  float A = B / rg_depth.x - bias;
  return vec4((rg_proj.y * xf.x + xf.z) * v.z + v.x * f * xf.x,
              (rg_proj.z * xf.y + xf.w) * v.z - v.y * f * xf.y,
              (2.0 * A - 1.0) * v.z - 2.0 * B,
              v.z);
}
