// Dim see-through lights added on top of each other (a rocket's exhaust):
// rows of 1, 4, 16 and 64 overlapping discs, each row's discs with alpha
// 0.08, 0.02, 0.005 and 0.00125, so every row should show the same soft
// grey. An 8-bit frame rounds the dim ones away (bands, colour rings).
rg.three("camera", { x: 0, y: 0, z: 4, lookAt: [0, 0, 0], fov: 60 });
rg.three("scene", { background: "#000000" });
const rows = [[1, 0.08], [4, 0.02], [16, 0.005], [64, 0.00125]];
rows.forEach(([n, a], r) => {
  for (let i = 0; i < n; i++) {
    rg.three("add", { id: "d" + r + "_" + i, shape: "sphere", size: [0.7], x: -1.2 + r * 0.8, y: 0, z: 0, color: "#ffb060", emissive: true, opacity: a });
  }
});
function view() { return <div class="s"></div>; }
