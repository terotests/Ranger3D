// Thin things seen by both eyes: rows of thin bars and a flat ring at a slant.
// Both eyes must show the same shapes, shifted only by the eyes' distance.
rg.three("camera", { x: 0, y: 1.6, z: 3, lookAt: [0, 1.6, 0], fov: 60 });
rg.three("scene", { background: "#0a0e18" });
rg.three("light", { id: "amb", type: "ambient", intensity: 1 });
for (let i = 0; i < 12; i++) {
  rg.three("add", { id: "bar" + i, shape: "box", size: [0.012, 0.8, 0.012], x: -0.9 + i * 0.16, y: 1.6, z: -0.5, color: "#ffffff" });
}
rg.three("add", { id: "ring", shape: "torus", size: [0.6, 0.01], x: 0, y: 1.6, z: 0, rx: 70, color: "#e0c080" });
function view() { return <div class="s"></div>; }
