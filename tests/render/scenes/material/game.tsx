// One textured quad per look, side by side: the picture must show on every
// path (or the path must say LOST). Left to right, top row: plain, shiny,
// smooth; bottom row: blur, see-through, no uvs (a box).
rg.three("camera", { x: 0, y: 0, z: 3.2, lookAt: [0, 0, 0], fov: 60 });
rg.three("scene", { background: "#202830" });
rg.three("light", { id: "amb", type: "ambient", intensity: 0.6 });
rg.three("light", { id: "sun", type: "directional", x: 1, y: 2, z: 3, intensity: 0.8 });
const Q = { shape: "mesh", color: "#ffffff", texture: "img/checker.png", verts: [-0.5,-0.5,0, 0.5,-0.5,0, 0.5,0.5,0, -0.5,0.5,0], tris: [0,1,2, 0,2,3], uvs: [0,1, 1,1, 1,0, 0,0] };
rg.three("add", { ...Q, id: "plain", x: -1.1, y: 0.55 });
rg.three("add", { ...Q, id: "shiny", x: 0, y: 0.55, shiny: 0.6 });
rg.three("add", { ...Q, id: "smooth", x: 1.1, y: 0.55, smooth: true });
rg.three("add", { ...Q, id: "blurred", x: -1.1, y: -0.55, blur: 20 });
rg.three("add", { ...Q, id: "glass", x: 0, y: -0.55, opacity: 0.5 });
rg.three("add", { id: "nouv", shape: "box", size: [0.8, 0.8, 0.1], x: 1.1, y: -0.55, color: "#ffffff", texture: "img/checker.png" });
function view() { return <div class="s"></div>; }
