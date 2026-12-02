// An out-of-focus white box seen by both eyes of a headset (Solar Pilot's
// Apollo 11 launch, 2026-12-02: a thin white L at the far building's edges
// that moved with the head). Each eye paints the box into the level's
// picture at its own size; laying the smaller one must not show the other
// eye's larger picture past its top and right edges.
rg.three("camera", { x: 0, y: 1.6, z: 3, lookAt: [0, 1.6, 0], fov: 60 });
rg.three("scene", { background: "#202838" });
rg.three("light", { id: "amb", type: "ambient", intensity: 1.0 });
rg.three("add", { id: "far", shape: "box", size: [3.0, 1.2, 0.2], x: -2.2, y: 1.4, z: -1, color: "#ffffff", blur: 20 });
function view() { return <div class="s"></div>; }
