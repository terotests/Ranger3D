// Trees (shape: "tree"): leaves cut by their picture, bark, the sun's shadow,
// a bare one, a coloured one, and the same trees far off in their coarser levels.
rg.three("camera", { x: 0, y: 3, z: 26, lookAt: [0, 5, 0], fov: 40 });
rg.three("scene", { background: "#a9cbe6", wind: { x: 1, z: 0.3, strength: 0.4 }, shadows: { size: 50, res: 1024, depth: 120 } });
rg.three("light", { id: "amb", type: "ambient", intensity: 0.55 });
rg.three("light", { id: "sun", type: "directional", x: 5, y: 6, z: 4, intensity: 1 });
rg.three("add", { id: "floor", shape: "box", size: [120, 1, 120], y: -0.5, z: -40, color: "#5a7040" });
["birch", "spruce", "oak", "maple"].forEach((preset, i) =>
  rg.three("add", { id: preset, shape: "tree", preset, height: 9, x: i * 7 - 12,
    places: [[0, 0, 0, 0, 1], [2, 0, -70, 1, 1], [-3, 0, -85, 2, 0.8]] }));
rg.three("add", { id: "bare", shape: "tree", preset: "oak", seed: 3, height: 8, x: 14, leaves: false });
rg.three("add", { id: "autumn", shape: "tree", preset: "bush", height: 2, x: 5, z: 8, leafColor: "#d9731c" });
function view() { return <div class="s"></div>; }
