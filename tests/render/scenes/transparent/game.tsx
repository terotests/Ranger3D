// See-through faces in front of, behind and through a solid box: the solid
// hides what is behind it, the see-through ones add their light over it, far
// ones first, and none of them cuts the others (no depth written).
rg.three("camera", { x: 0, y: 0.6, z: 4, lookAt: [0, 0, 0], fov: 55 });
rg.three("scene", { background: "#101418" });
rg.three("light", { id: "amb", type: "ambient", intensity: 0.7 });
rg.three("light", { id: "sun", type: "directional", x: 1, y: 2, z: 3, intensity: 0.6 });
rg.three("add", { id: "solid", shape: "box", size: [1, 1, 1], color: "#c04040" });
rg.three("add", { id: "front", shape: "plane", size: [2.4, 0.5], x: 0, y: -0.2, z: 0.9, color: "#40a0ff", opacity: 0.4 });
rg.three("add", { id: "behind", shape: "plane", size: [2.4, 0.5], x: 0, y: 0.35, z: -0.9, color: "#40ff80", opacity: 0.5 });
rg.three("add", { id: "through", shape: "plane", size: [0.5, 2.0], x: 0.2, y: 0, z: 0, color: "#ffd040", opacity: 0.35 });
function view() { return <div class="s"></div>; }
