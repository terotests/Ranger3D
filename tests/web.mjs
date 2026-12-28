// SPDX-License-Identifier: AGPL-3.0-or-later
// The web build in headless Chromium: web/r3d.js loads rg3d.wasm, paints a
// <scene3d> tree and an rg.three scene (GPU meshes, shadows, particles) with
// rg_gl into a see-through WebGL2 canvas, and picks.
//   bash scripts/build-web.sh && node tests/web.mjs
import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
// a local or global playwright (NODE_PATH="$(npm root -g)")
const { chromium } = createRequire(import.meta.url)("playwright");

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname), "..");
const dist = path.join(root, "dist/web");
const page = `<!doctype html><canvas id="c"></canvas><script type="module">
import { loadRanger3D } from "./r3d.js";
const canvas = document.getElementById("c");
const out = {};
try {
  const r3d = await loadRanger3D("./rg3d.wasm", { canvas });
  const read = (w, h) => {
    const c = document.createElement("canvas"); c.width = w; c.height = h;
    const g = c.getContext("2d"); g.drawImage(canvas, 0, 0);
    return (x, y) => Array.from(g.getImageData(x, y, 1, 1).data);
  };
  // 1. the <scene3d> tree
  const a = r3d.world();
  a.setScene({ t: "scene3d", a: {}, c: [
    { t: "perspectiveCamera", a: { position: [0, 0, 5], fov: 50, lookAt: [0, 0, 0] }, c: [] },
    { t: "ambientLight", a: { intensity: 1 }, c: [] },
    { t: "mesh", a: { name: "kuutio" }, c: [
      { t: "boxGeometry", a: { args: [1.5, 1.5, 1.5] }, c: [] },
      { t: "meshBasicMaterial", a: { color: "#ff0000" }, c: [] }] }] });
  out.okA = a.draw(200, 200, 1, 0);
  let px = read(200, 200);
  out.middleA = px(100, 100);
  out.cornerA = px(3, 3);
  out.pick = a.pick(100, 100);
  // 2. the scene graph: a lit floor and box under the sun with shadows, particles
  const b = r3d.world();
  b.patch("scene", { shadows: true });
  b.patch("camera", { x: 0, y: 4, z: 8, lookAt: [0, 0, 0], fov: 50 });
  b.patch("light", { id: "sun", type: "directional", x: 3, y: 6, z: 2, intensity: 1.2 });
  b.patch("light", { id: "amb", type: "ambient", intensity: 0.3 });
  b.patch("add", { id: "floor", shape: "box", size: [8, 0.2, 8], y: -0.1, color: "#dddddd" });
  b.patch("add", { id: "box", shape: "box", size: [1, 1, 1], y: 0.5, color: "#3366ff" });
  out.okB = b.draw(240, 160, 1, 1 / 60);
  px = read(240, 160);
  out.middleB = px(120, 80);
  // 3. a tree: leaves cut by the engine's own picture, bark, the sun's shadow
  const t = r3d.world();
  t.patch("scene", { shadows: true, wind: 0.5 });
  t.patch("camera", { x: 0, y: 5, z: 14, lookAt: [0, 5, 0], fov: 50 });
  t.patch("light", { id: "sun", type: "directional", x: 3, y: 6, z: 4, intensity: 1 });
  t.patch("light", { id: "amb", type: "ambient", intensity: 0.5 });
  t.patch("add", { id: "tree", shape: "tree", preset: "oak", height: 10 });
  out.okT = t.draw(240, 240, 1, 1 / 60);
  px = read(240, 240);
  let green = 0, clear = 0;
  for (let y = 20; y < 160; y += 2) for (let x = 40; x < 200; x += 2) {
    const c = px(x, y);
    if (c[3] < 10) clear++;
    else if (c[1] > c[0] && c[1] > c[2]) green++;
  }
  out.tree = [green, clear];
  out.stats = r3d.stats();
} catch (e) { out.error = String(e && e.stack || e); }
window.__out = out;
</script>`;

const server = http.createServer((req, res) => {
  const u = new URL(req.url, "http://x");
  if (u.pathname === "/") { res.writeHead(200, { "content-type": "text/html" }); return res.end(page); }
  const f = path.join(dist, path.basename(u.pathname));
  if (!fs.existsSync(f)) { res.writeHead(404); return res.end(); }
  const type = f.endsWith(".wasm") ? "application/wasm" : "text/javascript";
  res.writeHead(200, { "content-type": type });
  fs.createReadStream(f).pipe(res);
});
await new Promise((r) => server.listen(0, r));
const browser = await chromium.launch({ args: ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
const p = await browser.newPage();
const logs = [];
p.on("console", (m) => logs.push(m.text()));
await p.goto(`http://localhost:${server.address().port}/`);
await p.waitForFunction(() => window.__out, null, { timeout: 30000 });
const out = await p.evaluate(() => window.__out);
await browser.close();
server.close();

let fail = 0;
const check = (ok, what) => { console.log((ok ? "ok   " : "FAIL ") + what); if (!ok) fail++; };
if (out.error) { console.log(out.error); process.exit(1); }
check(out.okA, "the tree painted (r3d_gl_frame 1)");
check(out.middleA[0] > 200 && out.middleA[1] < 60 && out.middleA[3] > 250, "the red box in the middle " + out.middleA);
check(out.cornerA[3] === 0, "see-through where nothing is drawn " + out.cornerA);
check(out.pick.length > 0 && out.pick[0].name === "kuutio", "pick finds the box " + JSON.stringify(out.pick[0] || null));
check(out.okB, "the scene graph painted");
check(out.middleB[3] > 250 && out.middleB[2] > out.middleB[0], "the blue box lit in the middle " + out.middleB);
check(out.okT && out.tree[0] > 1000 && out.tree[1] > 500, "a tree's leaves, sky between them (green, clear) " + out.tree);
if (fail) console.log(logs.join("\n") + "\n" + out.stats);
process.exit(fail ? 1 : 0);
