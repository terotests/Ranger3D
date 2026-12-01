// A planet (a globe, drawn by the host's globe shader) and meshes in front of
// it and behind it: the one in front covers the planet, the one behind is
// hidden by it (the planet's front writes depth for the meshes).
rg.three("camera", { x: 0, y: 0, z: 10, lookAt: [0, 0, 0], fov: 50 });
rg.three("space", { sun: [100, 30, 100], stars: 0 });
rg.three("planet", { id: "p", x: 0, y: 0, z: 0, r: 2.5, ocean: "#2255aa", land: "#44aa44" });
rg.three("light", { id: "amb", type: "ambient", intensity: 0.5 });
rg.three("light", { id: "sun", type: "directional", x: 1, y: 0.3, z: 1, intensity: 1 });
rg.three("add", { id: "front", shape: "box", size: [0.8, 0.8, 0.8], x: -1.2, y: 0.8, z: 4, color: "#e04040" });
rg.three("add", { id: "behind", shape: "box", size: [0.8, 0.8, 0.8], x: 0.6, y: -0.4, z: -4, color: "#f0d040" });
rg.three("add", { id: "beside", shape: "box", size: [0.6, 0.6, 0.6], x: 3.4, y: 1.5, z: 0, color: "#40e080" });
function view() { return <div class="s"></div>; }
