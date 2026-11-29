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
#define xf xfs[RG_V]
#define rg_vr rg_vrs[RG_V]
#define rg_vu rg_vus[RG_V]
#define rg_vf rg_vfs[RG_V]
#define rg_proj rg_projs[RG_V]
#define rg_depth rg_depths[RG_V]
#define rg_fog rg_fogs[RG_V]
#define rg_fogc rg_fogcs[RG_V]
#define rg_nl rg_nls[RG_V]
#define rg_eye rg_eyes[RG_V]
#define RG_L(i) rg_ls[RG_V * 40 + (i)]
#define RG_OFF rg_offs[RG_V]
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
