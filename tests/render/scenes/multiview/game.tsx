// In a headset: plain GPU meshes keep the one multiview pass; a mesh lit on
// the CPU or out of focus ends it, and the reason names the mesh.
// rg.load("mode"): "gpu" (default), "blur".
const mode = rg.load("mode", "gpu");
rg.three("camera", { x: 0, y: 1.6, z: 3, lookAt: [0, 1.6, 0], fov: 60 });
rg.three("scene", { background: "#87b8e8" });
rg.three("light", { id: "amb", type: "ambient", intensity: 0.6 });
rg.three("light", { id: "sun", type: "directional", x: 1, y: 2, z: 3, intensity: 0.8 });
rg.three("add", { id: "floor", shape: "box", size: [6, 0.1, 6], x: 0, y: 0, z: 0, color: "#5a8a50" });
rg.three("add", { id: "a", shape: "box", size: [0.5, 0.5, 0.5], x: -0.7, y: 1.6, z: 0, color: "#e05050" });
rg.three("add", { id: "b", shape: "sphere", size: [0.6], x: 0.7, y: 1.6, z: 0, color: "#f0d040" });
if (mode === "blur") rg.three("add", { id: "soft", shape: "box", size: [0.4, 0.4, 0.4], x: 0, y: 2.2, z: -0.5, color: "#4060e0", blur: 30 });
function view() { return <div class="s"></div>; }
