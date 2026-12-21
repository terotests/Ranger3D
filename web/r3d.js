// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Ranger3D in a web page: loads rg3d_c.wasm (crates/rg3d_c, built with
// scripts/build-web.sh) and paints its frames with WebGL2 through rg_gl.
// One module and one WebGL2 context per page; many worlds (handles) can be
// drawn into that one canvas one after another, each copied out by the
// caller (drawImage) before the next is drawn.
//
//   const r3d = await loadRanger3D(wasmUrl, { canvas, image, log })
//   const w = r3d.world()                   a handle
//   w.setScene(tree)                        the <scene3d> tree {t, a, c} (or null)
//   w.patch(op, args)                       an rg.three command ("add", "camera", "scene" …)
//   w.addFile(path, bytes)                  a glTF model, picture … the scene names
//   w.draw(wpx, hpx, dpr, dt, bg)           advance dt s and paint into the canvas
//                                           (bg [r, g, b, a], default see-through)
//   w.pick(x, y)                            [{id, name, distance, point}] of the last frame
//   w.drop()
//   r3d.stats()                             the renderer's numbers and its last error
//
// image(src): the picture for a texture path the scene names: an
// HTMLImageElement / ImageBitmap / canvas when it is ready, "error" when it
// cannot be had, or null while it loads (the caller then draws again).

const enc = new TextEncoder();
const dec = new TextDecoder();

function wasi(onOutput) {
  let memory = null;
  const pending = { 1: "", 2: "" };
  const view = () => new DataView(memory.buffer);
  return {
    setMemory(m) { memory = m; },
    imports: {
      fd_write(fd, iovs, iovsLen, nwritten) {
        if (fd !== 1 && fd !== 2) return 8;
        const v = view();
        let total = 0;
        for (let i = 0; i < iovsLen; i++) {
          const p = v.getUint32(iovs + i * 8, true);
          const n = v.getUint32(iovs + i * 8 + 4, true);
          pending[fd] += dec.decode(new Uint8Array(memory.buffer, p, n));
          total += n;
        }
        let nl;
        while ((nl = pending[fd].indexOf("\n")) >= 0) {
          onOutput(fd, pending[fd].slice(0, nl));
          pending[fd] = pending[fd].slice(nl + 1);
        }
        v.setUint32(nwritten, total, true);
        return 0;
      },
      random_get(buf, len) {
        const b = new Uint8Array(memory.buffer, buf, len);
        for (let i = 0; i < len; i += 65536) crypto.getRandomValues(b.subarray(i, Math.min(len, i + 65536)));
        return 0;
      },
      environ_sizes_get(count, size) { view().setUint32(count, 0, true); view().setUint32(size, 0, true); return 0; },
      environ_get() { return 0; },
      proc_exit(code) { throw new Error("rg3d exit " + code); },
      // newer Rust std asks the clock (Instant / SystemTime)
      clock_time_get(id, _precision, out) {
        const ms = id === 0 ? Date.now() : performance.now();
        view().setBigUint64(out, BigInt(Math.round(ms * 1e6)), true);
        return 0;
      },
      clock_res_get(_id, out) { view().setBigUint64(out, 1000n, true); return 0; },
      sched_yield() { return 0; },
    },
  };
}

function fontOf(fam, weight, italic, size) {
  const f = fam ? (fam.indexOf(",") >= 0 ? fam + ", sans-serif" : '"' + fam.replace(/"/g, "") + '", sans-serif') : "sans-serif";
  return (italic ? "italic " : "") + (weight ? weight + " " : "") + size + "px " + f;
}

/** The GL side: rg_gl's "gl" imports on one WebGL2 context. */
function glImports(self) {
  const g = () => self.gl;
  return {
    create_shader: function (t) { return self.put(g().createShader(t)); },
    shader_source: function (s, p, n) { g().shaderSource(self.get(s), self.str(p, n)); },
    compile_shader: function (s) { g().compileShader(self.get(s)); },
    shader_ok: function (s) {
      var ok = g().getShaderParameter(self.get(s), g().COMPILE_STATUS);
      if (!ok) console.warn("rg_gl shader: " + g().getShaderInfoLog(self.get(s)));
      return ok ? 1 : 0;
    },
    create_program: function () { return self.put(g().createProgram()); },
    attach_shader: function (p, s) { g().attachShader(self.get(p), self.get(s)); },
    link_program: function (p) { g().linkProgram(self.get(p)); },
    program_ok: function (p) {
      var ok = g().getProgramParameter(self.get(p), g().LINK_STATUS);
      if (!ok) console.warn("rg_gl program: " + g().getProgramInfoLog(self.get(p)));
      return ok ? 1 : 0;
    },
    uniform_location: function (p, np, nn) {
      var l = g().getUniformLocation(self.get(p), self.str(np, nn));
      return l ? self.put(l) : -1;
    },
    use_program: function (p) { g().useProgram(self.get(p)); },
    uniform1i: function (l, v) { if (l >= 0) g().uniform1i(self.get(l), v); },
    uniform1f: function (l, v) { if (l >= 0) g().uniform1f(self.get(l), v); },
    uniform4f: function (l, a, b, c, d) { if (l >= 0) g().uniform4f(self.get(l), a, b, c, d); },
    uniformn: function (l, n, a, b, c, d) {
      if (l < 0) return;
      var u = self.get(l), x = g();
      if (n === 1) x.uniform1f(u, a); else if (n === 2) x.uniform2f(u, a, b); else if (n === 3) x.uniform3f(u, a, b, c); else x.uniform4f(u, a, b, c, d);
    },
    uniform4fv: function (l, p, n) { if (l >= 0) g().uniform4fv(self.get(l), new Float32Array(self.memory.buffer, p >>> 0, n)); },
    create_buffer: function () { return self.put(g().createBuffer()); },
    bind_buffer: function (t, b) { g().bindBuffer(t, self.get(b)); },
    buffer_data: function (t, p, n, usage) { g().bufferData(t, self.bytes(p, n), usage); },
    create_vertex_array: function () { return self.put(g().createVertexArray()); },
    bind_vertex_array: function (a) { g().bindVertexArray(self.get(a)); },
    enable_attrib: function (i) { g().enableVertexAttribArray(i); },
    attrib_pointer: function (i, size, t, norm, stride, off) { g().vertexAttribPointer(i, size, t, !!norm, stride, off); },
    draw_elements: function (mode, count, off) { g().drawElements(mode, count, g().UNSIGNED_INT, off); },
    draw_arrays: function (mode, first, count) { g().drawArrays(mode, first, count); },
    draw_arrays_instanced: function (mode, first, count, n) { g().drawArraysInstanced(mode, first, count, n); },
    attrib_divisor: function (i, d) { g().vertexAttribDivisor(i, d); },
    create_texture: function () { return self.put(g().createTexture()); },
    delete_texture: function (t) { var o = self.get(t); if (o) { g().deleteTexture(o); self.objs[t] = null; self.free.push(t); } },
    delete_buffer: function (b) { var o = self.get(b); if (o) { g().deleteBuffer(o); self.objs[b] = null; self.free.push(b); } },
    delete_vertex_array: function (a) { var o = self.get(a); if (o) { g().deleteVertexArray(o); self.objs[a] = null; self.free.push(a); } },
    bind_texture: function (t, tex) { g().bindTexture(t, self.get(tex)); },
    active_texture: function (u) { g().activeTexture(u); },
    tex_image: function (w, h, p, n) {
      var gl = g();
      gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, n ? self.bytes(p, n) : null);
    },
    tex_sub_image: function (x, y, w, h, p, n) {
      var gl = g();
      gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
      gl.texSubImage2D(gl.TEXTURE_2D, 0, x, y, w, h, gl.RGBA, gl.UNSIGNED_BYTE, self.bytes(p, n));
    },
    tex_parameter: function (p, v) { g().texParameteri(g().TEXTURE_2D, p, v); },
    pixel_store: function (p, v) { g().pixelStorei(p, v); },
    bind_framebuffer: function (f) { g().bindFramebuffer(g().FRAMEBUFFER, self.get(f)); },
    viewport: function (x, y, w, h) { g().viewport(x, y, w, h); },
    scissor: function (x, y, w, h) { g().scissor(x, y, w, h); },
    enable: function (c) { g().enable(c); },
    disable: function (c) { g().disable(c); },
    cull_back: function (ccw) { var gl = g(); gl.frontFace(ccw ? gl.CCW : gl.CW); gl.cullFace(gl.BACK); gl.enable(gl.CULL_FACE); },
    blend_func: function (s, d) { g().blendFunc(s, d); },
    clear_color: function (r, gg, b, a) { g().clearColor(r, gg, b, a); },
    clear_depth: function (d) { g().clearDepth(d); },
    clear_stencil: function (s) { g().clearStencil(s); },
    clear: function (m) { g().clear(m); },
    color_mask: function (on) { g().colorMask(!!on, !!on, !!on, !!on); },
    depth_mask: function (on) { g().depthMask(!!on); },
    depth_func: function (f) { g().depthFunc(f); },
    stencil_func: function (f, r, m) { g().stencilFunc(f, r, m); },
    stencil_op: function (a, b, c) { g().stencilOp(a, b, c); },
    stencil_op_separate: function (face, a, b, c) { g().stencilOpSeparate(face, a, b, c); },
    stencil_mask: function (m) { g().stencilMask(m); },
    get_error: function () { return g().getError(); },
    // VR: the panel's framebuffer (crates/rg_gl render_panel)
    create_framebuffer: function () { return self.put(g().createFramebuffer()); },
    delete_framebuffer: function (f) { var o = self.get(f); if (o) { g().deleteFramebuffer(o); self.objs[f] = null; self.free.push(f); } },
    framebuffer_texture: function (t) { var gl = g(); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, self.get(t), 0); },
    framebuffer_multiview: function (attach, t, samples, base, n) {
      var gl = g(), e = gl.getExtension("OVR_multiview2");
      if (!e || samples > 1) return 0;
      e.framebufferTextureMultiviewOVR(gl.FRAMEBUFFER, attach, self.get(t), 0, base, n);
      return 1;
    },
    create_shadow_map: function (size) {
      var gl = g(), t = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, t);
      gl.texStorage2D(gl.TEXTURE_2D, 1, gl.DEPTH_COMPONENT24, size, size);
      return self.put(t);
    },
    create_depth_texture: function (w, h) {
      var gl = g(), t = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, t);
      gl.texStorage2D(gl.TEXTURE_2D, 1, gl.DEPTH_COMPONENT24, w, h);
      return self.put(t);
    },
    framebuffer_depth: function (t) { var gl = g(); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, self.get(t), 0); },
    create_texture_array: function (w, h, layers, fmt) {
      var gl = g(), t = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D_ARRAY, t);
      gl.texStorage2D ? gl.texStorage3D(gl.TEXTURE_2D_ARRAY, 1, fmt, w, h, layers) : 0;
      return self.put(t);
    },
    create_depth_stencil: function (w, h) {
      var gl = g(), rb = gl.createRenderbuffer();
      gl.bindRenderbuffer(gl.RENDERBUFFER, rb);
      gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH24_STENCIL8, w, h);
      gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_STENCIL_ATTACHMENT, gl.RENDERBUFFER, rb);
      return self.put(rb);
    },
    delete_renderbuffer: function (r) { var o = self.get(r); if (o) { g().deleteRenderbuffer(o); self.objs[r] = null; self.free.push(r); } },
    framebuffer_ok: function () { var gl = g(); return gl.checkFramebufferStatus(gl.FRAMEBUFFER) === gl.FRAMEBUFFER_COMPLETE ? 1 : 0; },
    // the clouds' noise and their three pictures (crates/rg_gl/src/clouds.rs)
    tex_image_3d: function (n, p, len) {
      var gl = g();
      gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
      gl.texImage3D(gl.TEXTURE_3D, 0, gl.RGBA8, n, n, n, 0, gl.RGBA, gl.UNSIGNED_BYTE, self.bytes(p, len));
    },
    tex_parameter_at: function (target, p, v) { g().texParameteri(target, p, v); },
    generate_mipmap: function (target) { g().generateMipmap(target); },
    framebuffer_texture_at: function (i, t) { var gl = g(); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0 + i, gl.TEXTURE_2D, self.get(t), 0); },
    draw_buffers: function (n) { var gl = g(), b = []; for (var i = 0; i < n; i++) b.push(gl.COLOR_ATTACHMENT0 + i); gl.drawBuffers(b); }

  };
}

function hostImports(self, image) {
  const textCanvas = document.createElement("canvas");
  const textCtx = textCanvas.getContext("2d");
  return {
    // uploads into the bound texture: w << 16 | h, -1 not loaded yet, -2 not a picture
    image(p, n) {
      const src = self.str(p, n);
      const img = image ? image(src) : "error";
      if (img === "error") return -2;
      if (!img) return -1;
      const gl = self.gl;
      gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
      gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
      const w = img.naturalWidth || img.width, h = img.naturalHeight || img.height;
      return ((w & 0x7fff) << 16) | (h & 0xffff);
    },
    text_measure(tp, tn, fp, fl, wp, wn, italic, size, spacing, out) {
      textCtx.font = fontOf(self.str(fp, fl), self.str(wp, wn), italic, size);
      if ("letterSpacing" in textCtx) textCtx.letterSpacing = spacing + "px";
      const m = textCtx.measureText(self.str(tp, tn));
      const o = new Float32Array(self.memory.buffer, out >>> 0, 3);
      o[0] = m.width;
      o[1] = -(m.fontBoundingBoxAscent ?? size * 0.93);
      o[2] = m.fontBoundingBoxDescent ?? size * 0.23;
      return 1;
    },
    text_draw(tp, tn, fp, fl, wp, wn, italic, size, spacing, r, gg, b, pad, x, y, w, h) {
      if (textCanvas.width < w || textCanvas.height < h) {
        textCanvas.width = Math.max(textCanvas.width, w);
        textCanvas.height = Math.max(textCanvas.height, h);
      }
      textCtx.setTransform(1, 0, 0, 1, 0, 0);
      textCtx.clearRect(0, 0, w, h);
      textCtx.font = fontOf(self.str(fp, fl), self.str(wp, wn), italic, size);
      if ("letterSpacing" in textCtx) textCtx.letterSpacing = spacing + "px";
      const text = self.str(tp, tn);
      const m = textCtx.measureText(text);
      textCtx.fillStyle = "rgb(" + r + "," + gg + "," + b + ")";
      textCtx.textBaseline = "alphabetic";
      textCtx.fillText(text, pad, pad + (m.fontBoundingBoxAscent ?? size * 0.93));
      const gl = self.gl;
      gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
      gl.texSubImage2D(gl.TEXTURE_2D, 0, x, y, w, h, gl.RGBA, gl.UNSIGNED_BYTE, textCtx.getImageData(0, 0, w, h));
      gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
      return 1;
    },
  };
}

/**
 * Loads the module (url or its bytes) and takes a WebGL2 context on
 * `canvas`. Rejects when there is no WebGL2.
 */
export async function loadRanger3D(wasm, { canvas, image = null, log = (fd, line) => (fd === 2 ? console.warn : console.log)("rg3d: " + line) } = {}) {
  const gl = canvas.getContext("webgl2", { alpha: true, premultipliedAlpha: true, antialias: true, depth: true, stencil: true, preserveDrawingBuffer: false });
  if (!gl) throw new Error("no WebGL2 for Ranger3D");
  const self = {
    gl,
    memory: null,
    objs: [null],
    free: [],
    put(o) {
      if (!o) return 0;
      const i = this.free.length ? this.free.pop() : this.objs.length;
      this.objs[i] = o;
      return i;
    },
    get(i) { return this.objs[i] || null; },
    str(p, n) { return n ? dec.decode(new Uint8Array(this.memory.buffer, p >>> 0, n)) : ""; },
    bytes(p, n) { return new Uint8Array(this.memory.buffer, p >>> 0, n); },
  };
  const w = wasi(log);
  const imports = { wasi_snapshot_preview1: w.imports, gl: glImports(self), rghost: hostImports(self, image) };
  const bytes = typeof wasm === "string" ? await (await fetch(wasm)).arrayBuffer() : wasm;
  const module = await WebAssembly.compile(bytes);
  // any other WASI call a Rust version may pull in answers ENOSYS (52)
  for (const im of WebAssembly.Module.imports(module)) {
    if (im.module === "wasi_snapshot_preview1" && im.kind === "function" && !imports.wasi_snapshot_preview1[im.name]) imports.wasi_snapshot_preview1[im.name] = () => 52;
  }
  const instance = await WebAssembly.instantiate(module, imports);
  const x = instance.exports;
  self.memory = x.memory;
  w.setMemory(x.memory);

  // a string or bytes into the module's memory for one call
  function withBytes(b, fn) {
    const n = b.length;
    const p = x.r3d_alloc(n);
    new Uint8Array(x.memory.buffer, p, n).set(b);
    try { return fn(p, n); } finally { x.r3d_free(p, n); }
  }
  const withText = (s, fn) => withBytes(enc.encode(s), fn);
  const text = (h, n) => (n ? dec.decode(new Uint8Array(x.memory.buffer, x.r3d_text(h), n)) : "");

  function world() {
    const h = x.r3d_new();
    x.r3d_set_gl(h, 1);
    x.r3d_set_gpu(h, 1);
    return {
      setScene(tree) { withText(tree == null ? "" : typeof tree === "string" ? tree : JSON.stringify(tree), (p, n) => x.r3d_set_scene(h, p, n)); },
      patch(op, args) {
        withText(op, (op_p, op_n) => withText(JSON.stringify(args ?? {}), (p, n) => x.r3d_patch(h, op_p, op_n, p, n)));
      },
      addFile(path, data) {
        const b = data instanceof Uint8Array ? data : typeof data === "string" ? enc.encode(data) : new Uint8Array(data);
        withText(path, (pp, pn) => withBytes(b, (dp, dn) => x.r3d_add_file(h, pp, pn, dp, dn)));
      },
      draw(wpx, hpx, dpr = 1, dt = 0, bg = [0, 0, 0, 0]) {
        if (canvas.width !== wpx) canvas.width = wpx;
        if (canvas.height !== hpx) canvas.height = hpx;
        x.r3d_frame(h, wpx / dpr, hpx / dpr, dt);
        return x.r3d_gl_frame(h, wpx, hpx, dpr, bg[0], bg[1], bg[2], bg[3]) === 1;
      },
      pick(px, py) {
        const n = x.r3d_pick(h, px, py);
        try { return JSON.parse(text(h, n) || "[]"); } catch (_) { return []; }
      },
      drop() { x.r3d_drop(h); },
      handle: h,
    };
  }

  let statsHandle = 0;
  function stats() {
    if (!statsHandle) statsHandle = x.r3d_new();
    return text(statsHandle, x.r3d_gl_stats(statsHandle));
  }

  return { world, stats, gl };
}
