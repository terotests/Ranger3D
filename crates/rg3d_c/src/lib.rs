// SPDX-License-Identifier: AGPL-3.0-or-later
//! rg3d's `host::Host` behind a C ABI, the same calls for a WebAssembly page
//! and a native C/C++ host. One host per handle; strings are UTF-8 (ptr, len)
//! in the module's memory, given with `r3d_alloc` and freed with `r3d_free`.
//!
//! ```text
//!  h = r3d_new()                      r3d_drop(h)
//!  r3d_add_file(h, path, len, data, len)
//!  r3d_set_scene(h, json, len)        the <scene3d> tree ({t, a, c})
//!  r3d_patch(h, op, len, json, len)   an rg.three command
//!  r3d_set_gl(h, 0|1)                 triangles for rg_gl / gl3d.js, or polygons in the stream
//!  r3d_set_gpu(h, 0|1)                the whole frame for rg_gl (r3d_gl_frame)
//!  r3d_frame(h, w, h, dt)             r3d_still(h, w, h)
//!  r3d_draw_nums(h) / r3d_draw_nums_len(h)       the draw stream (f32, draw.rs)
//!  r3d_draw_strings(h) / r3d_draw_strings_len(h) its string table, NUL-separated
//!  r3d_tris(h) / r3d_tris_len(h)                 the triangles (f32)
//!  r3d_pick(h, x, y) -> length of a JSON array, read with r3d_text(h)
//!  r3d_gl_frame(h, wpx, hpx, dpr, r, g, b, a)   (wasm32) the last frame painted by
//!                                     rg_gl into the page's WebGL2 canvas: 2D, the
//!                                     triangles, GPU meshes, shadows, particles,
//!                                     clouds; GL calls are imports of module "gl",
//!                                     pictures and text of "rghost" (web/r3d.js)
//! ```

use rg3d::host::Host;
use rg_core::json::{self, Json};

pub struct Handle {
    host: Host,
    strings: String,
    text: String,
}

fn str_of<'a>(p: *const u8, n: usize) -> &'a str {
    if p.is_null() || n == 0 {
        return "";
    }
    // SAFETY: the caller passes n readable bytes at p (r3d_alloc'd or its own)
    let b = unsafe { std::slice::from_raw_parts(p, n) };
    std::str::from_utf8(b).unwrap_or("")
}

pub(crate) fn h<'a>(p: *mut Handle) -> &'a mut Handle {
    // SAFETY: p comes from r3d_new and is not used after r3d_drop
    unsafe { &mut *p }
}

#[no_mangle]
pub extern "C" fn r3d_alloc(n: usize) -> *mut u8 {
    let mut v: Vec<u8> = Vec::with_capacity(n.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

#[no_mangle]
pub extern "C" fn r3d_free(p: *mut u8, n: usize) {
    if !p.is_null() {
        // SAFETY: p was given by r3d_alloc(n)
        unsafe { drop(Vec::from_raw_parts(p, 0, n.max(1))) }
    }
}

#[no_mangle]
pub extern "C" fn r3d_new() -> *mut Handle {
    Box::into_raw(Box::new(Handle { host: Host::new(), strings: String::new(), text: String::new() }))
}

#[no_mangle]
pub extern "C" fn r3d_drop(p: *mut Handle) {
    if !p.is_null() {
        // SAFETY: p comes from r3d_new
        unsafe { drop(Box::from_raw(p)) }
    }
}

#[no_mangle]
pub extern "C" fn r3d_add_file(p: *mut Handle, path: *const u8, path_len: usize, data: *const u8, data_len: usize) {
    let bytes = if data.is_null() { Vec::new() } else { unsafe { std::slice::from_raw_parts(data, data_len) }.to_vec() };
    h(p).host.add_file(str_of(path, path_len), bytes);
}

#[no_mangle]
pub extern "C" fn r3d_set_scene(p: *mut Handle, s: *const u8, n: usize) {
    let t = str_of(s, n);
    h(p).host.set_scene(if t.is_empty() { Json::Null } else { json::parse(t) });
}

#[no_mangle]
pub extern "C" fn r3d_patch(p: *mut Handle, op: *const u8, op_len: usize, s: *const u8, n: usize) {
    let a = json::parse(str_of(s, n));
    h(p).host.patch(str_of(op, op_len), &a);
}

#[no_mangle]
pub extern "C" fn r3d_set_gl(p: *mut Handle, on: i32) {
    h(p).host.gl = on != 0;
}

/// on: the frame is painted whole by rg_gl (r3d_gl_frame): the stream
/// places the triangles, the scene graph's solid meshes are GPU draws
/// (normal maps, the sun's shadow map), out-of-focus objects and mesh hooks
/// on the GPU. Not for a host that draws `tris` itself (gl3d.js).
#[no_mangle]
pub extern "C" fn r3d_set_gpu(p: *mut Handle, on: i32) {
    h(p).host.unified = on != 0;
}

fn after_frame(x: &mut Handle) {
    x.strings = x.host.draw.strings.join("\u{0}");
}

#[no_mangle]
pub extern "C" fn r3d_frame(p: *mut Handle, w: f64, ht: f64, dt: f64) {
    let x = h(p);
    x.host.frame(w, ht, dt);
    after_frame(x);
}

#[no_mangle]
pub extern "C" fn r3d_still(p: *mut Handle, w: f64, ht: f64) {
    let x = h(p);
    x.host.still(w, ht);
    after_frame(x);
}

#[no_mangle]
pub extern "C" fn r3d_draw_nums(p: *mut Handle) -> *const f32 { h(p).host.draw.nums.as_ptr() }
#[no_mangle]
pub extern "C" fn r3d_draw_nums_len(p: *mut Handle) -> usize { h(p).host.draw.nums.len() }
#[no_mangle]
pub extern "C" fn r3d_draw_strings(p: *mut Handle) -> *const u8 { h(p).strings.as_ptr() }
#[no_mangle]
pub extern "C" fn r3d_draw_strings_len(p: *mut Handle) -> usize { h(p).strings.len() }
#[no_mangle]
pub extern "C" fn r3d_tris(p: *mut Handle) -> *const f32 { h(p).host.tris.as_ptr() }
#[no_mangle]
pub extern "C" fn r3d_tris_len(p: *mut Handle) -> usize { h(p).host.tris.len() }

/// The hits under (x, y) as a JSON array in r3d_text; returns its length.
#[no_mangle]
pub extern "C" fn r3d_pick(p: *mut Handle, x: f64, y: f64) -> usize {
    let hd = h(p);
    hd.text = Json::Arr(hd.host.pick(x, y)).write();
    hd.text.len()
}

#[no_mangle]
pub extern "C" fn r3d_text(p: *mut Handle) -> *const u8 { h(p).text.as_ptr() }

#[cfg(target_arch = "wasm32")]
mod webgl;

#[cfg(test)]
mod tests {
    use super::*;

    fn put(s: &str) -> (*const u8, usize) { (s.as_ptr(), s.len()) }

    #[test]
    fn the_c_calls_draw_and_pick() {
        let hd = r3d_new();
        let tree = r##"{"t":"scene3d","a":{},"c":[{"t":"perspectiveCamera","a":{"position":[0,0,5],"lookAt":[0,0,0]},"c":[]},{"t":"mesh","a":{"name":"m"},"c":[{"t":"boxGeometry","a":{"args":[1,1,1]},"c":[]}]}]}"##;
        let (p, n) = put(tree);
        r3d_set_scene(hd, p, n);
        r3d_set_gl(hd, 1);
        r3d_frame(hd, 300.0, 300.0, 0.0);
        assert!(r3d_tris_len(hd) > 0);
        let n = r3d_pick(hd, 150.0, 150.0);
        let t = str_of(r3d_text(hd), n).to_string();
        assert!(t.starts_with('[') && t.len() > 2, "{}", t);
        r3d_drop(hd);
    }
}
