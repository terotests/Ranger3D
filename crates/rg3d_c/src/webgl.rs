// SPDX-License-Identifier: AGPL-3.0-or-later
//! The page paints a handle's last frame with rg_gl into its WebGL2 canvas.
//! GL calls are imports of module "gl" (crates/rg_gl/src/gl.rs); pictures
//! and text runs of module "rghost", answered by web/r3d.js. One renderer
//! per page (one GL context), shared by every handle drawn into it.

use crate::{h, Handle};
use std::cell::RefCell;

mod rghost {
    #[link(wasm_import_module = "rghost")]
    extern "C" {
        pub fn image(p: *const u8, n: usize) -> i32;
        pub fn text_measure(tp: *const u8, tn: usize, fp: *const u8, fl: usize, wp: *const u8, wn: usize, italic: i32, size: f32, spacing: f32, out: *mut f32) -> i32;
        pub fn text_draw(tp: *const u8, tn: usize, fp: *const u8, fl: usize, wp: *const u8, wn: usize, italic: i32, size: f32, spacing: f32,
            r: i32, g: i32, b: i32, pad: i32, x: i32, y: i32, w: i32, h: i32) -> i32;
    }
}

struct PageHost;

impl rg_gl::Host for PageHost {
    fn image(&mut self, path: &str) -> rg_gl::Img {
        match unsafe { rghost::image(path.as_ptr(), path.len()) } {
            -1 => rg_gl::Img::Pending,
            r if r < 0 => rg_gl::Img::Failed,
            r => rg_gl::Img::Ready((r as u32) >> 16, (r as u32) & 0xffff),
        }
    }
    fn text_measure(&mut self, run: &rg_gl::TextRun) -> Option<(f32, f32, f32)> {
        let mut out = [0f32; 3];
        let ok = unsafe {
            rghost::text_measure(run.text.as_ptr(), run.text.len(), run.family.as_ptr(), run.family.len(), run.weight.as_ptr(), run.weight.len(),
                run.italic as i32, run.size, run.spacing, out.as_mut_ptr())
        };
        if ok != 0 { Some((out[0], out[1], out[2])) } else { None }
    }
    fn text_draw(&mut self, run: &rg_gl::TextRun, x: i32, y: i32, w: i32, h: i32) -> bool {
        unsafe {
            rghost::text_draw(run.text.as_ptr(), run.text.len(), run.family.as_ptr(), run.family.len(), run.weight.as_ptr(), run.weight.len(),
                run.italic as i32, run.size, run.spacing, run.rgb[0] as i32, run.rgb[1] as i32, run.rgb[2] as i32, run.pad, x, y, w, h) != 0
        }
    }
    // globes are painted by the page's own painter in RangerGames; not here yet
    fn globes(&mut self, _nums: &[f32], _strings: &[String], _from: usize, _to: usize, _px: f32) -> Option<rg_gl::Globes> {
        None
    }
}

thread_local! {
    static GL: RefCell<rg_gl::Renderer> = RefCell::new(rg_gl::Renderer::new());
}

/// Paints the handle's last frame (made with r3d_set_gl(h, 1) and r3d_frame
/// at w × h units) into the WebGL2 canvas: wpx × hpx device pixels, dpr
/// device pixels a unit, cleared to (r, g, b, a) (a = 0: see-through, the
/// slide shows where nothing is drawn). 1 when the renderer works.
#[no_mangle]
pub extern "C" fn r3d_gl_frame(p: *mut Handle, wpx: i32, hpx: i32, dpr: f64, r: f32, g: f32, b: f32, a: f32) -> i32 {
    let x = h(p);
    let host = &mut x.host;
    GL.with(|gl| {
        let mut gl = gl.borrow_mut();
        let d = dpr.max(1e-3) as f32;
        let v = rg_gl::View { scale: 1.0, x: 0.0, y: 0.0, w: wpx as f32 / d, h: hpx as f32 / d, density: d, width: wpx, height: hpx };
        let sc = &host.scene;
        gl.meshes.set(&sc.mtris, &sc.mbatches, &sc.menv);
        gl.meshes.set_gpu(&sc.mgpu);
        gl.meshes.set_gdraws(&sc.gdraws, &sc.genv);
        gl.blur.set(&sc.btris, &sc.blurs);
        gl.clouds.set(&sc.cloudv);
        gl.render(&mut PageHost, &host.draw.nums, &host.draw.strings, &host.tris, &sc.ptris, &sc.plights, &v, [r, g, b, a]);
        gl.ok() as i32
    })
}

/// The renderer's error (shader compile, framebuffer), as text in r3d_text.
#[no_mangle]
pub extern "C" fn r3d_gl_stats(p: *mut Handle) -> usize {
    let s = GL.with(|gl| gl.borrow().stats());
    let hd = h(p);
    hd.text = s;
    hd.text.len()
}
