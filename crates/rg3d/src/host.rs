// SPDX-License-Identifier: AGPL-3.0-or-later
//! A host for the 3D core without a game engine: what Sliqtly's presentations
//! (and any other non-game host) drive. The API is the one the plan names:
//!
//! ```text
//!  set_scene(tree)     the <scene3d> tree as JSON ({t, id?, a: {props}, c}, fiber.rs)
//!  patch(op, args)     an rg.three command to the scene graph (scene3d.rs header)
//!  frame(w, h, dt)     advance dt seconds and draw: `draw` (stream) and `tris`
//!  pick(x, y)          what the last frame drew under a point (fiber's raycast)
//!  still(w, h)         one frame with no time passing, for exports
//! ```
//!
//! Files (glTF models, pictures, height maps) come from the host's VFS
//! (`add_file`). `gl` chooses the output: true writes depth-tested triangles
//! into `tris` for rg_gl / gl3d.js, false draws sorted polygons into the
//! stream (a CPU painter, server-side stills).

use crate::draw::DrawStream;
use crate::fiber::World;
use crate::scene3d::Scene;
use rg_core::json::Json;
use rg_core::vfs::Vfs;

pub struct Host {
    pub vfs: Vfs,
    /// the folder relative file names are read from (default "/")
    pub dir: String,
    pub world: World,
    pub scene: Scene,
    tree: Json,
    /// GL output (triangles in `tris`) or polygons in the stream
    pub gl: bool,
    /// the frame is painted whole by rg_gl (the stream's kind 9 places the
    /// triangles; GPU meshes, shadows, out-of-focus objects, hooks on the
    /// GPU), as RangerGames' engine does with `gl_all`; needs `gl`
    pub unified: bool,
    /// the last frame: the draw stream and (with `gl`) the triangles
    pub draw: DrawStream,
    pub tris: Vec<f32>,
}

impl Host {
    pub fn new() -> Host {
        Host { vfs: Vfs::new(), dir: "/".into(), world: World::new(), scene: Scene::new(), tree: Json::Null, gl: false, unified: false, draw: DrawStream::new(), tris: Vec::new() }
    }

    pub fn add_file(&mut self, path: &str, data: Vec<u8>) {
        self.vfs.add(path, data);
    }

    /// The `<scene3d>` tree, replaced whole (Json::Null clears it).
    pub fn set_scene(&mut self, tree: Json) {
        self.tree = tree;
    }

    /// One command to the scene graph: "camera", "add", "set", "remove", "clear" …
    pub fn patch(&mut self, op: &str, args: &Json) {
        self.scene.command(op, args);
    }

    /// Advances the animations by `dt` seconds and draws a w × h frame.
    pub fn frame(&mut self, w: f64, h: f64, dt: f64) {
        self.scene.advance(dt);
        self.draw = DrawStream::new();
        self.tris.clear();
        let all = self.gl && self.unified;
        self.scene.gl = self.gl;
        self.scene.unified = all;
        self.scene.mesh_ok = all;
        self.scene.blur_ok = all;
        self.scene.mesh_gpu = all;
        self.scene.gpu_ok = all;
        self.scene.split_through = all && !self.tree.is_null();
        self.scene.render(&mut self.draw, w, h);
        let t0 = self.scene.tris.len();
        // the world reads models from our files only during the render
        self.world.vfs = &self.vfs as *const Vfs;
        self.world.dir = self.dir.clone();
        let tree = self.tree.clone();
        self.world.render(&tree, w, h, self.gl, &mut self.draw, &mut self.scene.tris);
        self.world.vfs = std::ptr::null();
        if all {
            // where the triangles go: the JSX world's, then the scene's see-through ones
            self.draw.layer3d(t0, self.scene.tris.len());
            if self.scene.split_through {
                let from = self.scene.through_from().min(t0);
                self.draw.layer3d(from, t0);
            }
        }
        self.tris = std::mem::take(&mut self.scene.tris);
    }

    /// One frame without time passing (an export's still picture).
    pub fn still(&mut self, w: f64, h: f64) {
        self.frame(w, h, 0.0);
    }

    /// The objects under (x, y) of the last frame, nearest first:
    /// [{id, name, distance, point}] as the game's raycast answers.
    pub fn pick(&self, x: f64, y: f64) -> Vec<Json> {
        self.world.raycast(x as f32, y as f32)
    }
}

impl Default for Host {
    fn default() -> Host {
        Host::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rg_core::json::parse;

    fn cube_tree() -> Json {
        parse(r##"{"t":"scene3d","a":{},"c":[
            {"t":"perspectiveCamera","a":{"position":[0,0,5],"fov":50,"lookAt":[0,0,0]},"c":[]},
            {"t":"ambientLight","a":{"intensity":1},"c":[]},
            {"t":"mesh","a":{"name":"kuutio"},"c":[
                {"t":"boxGeometry","a":{"args":[1,1,1]},"c":[]},
                {"t":"meshStandardMaterial","a":{"color":"#ff0000"},"c":[]}]}]}"##)
    }

    #[test]
    fn a_scene_draws_and_a_point_on_it_picks_the_mesh() {
        let mut h = Host::new();
        h.set_scene(cube_tree());
        h.frame(400.0, 400.0, 0.0);
        assert!(h.world.drawn > 0, "the cube was drawn");
        let hit = h.pick(200.0, 200.0);
        assert!(!hit.is_empty(), "the middle of the screen is on the cube");
        assert!(h.pick(5.0, 5.0).is_empty(), "the corner is not");
    }

    // a quad of two triangles in front of the camera, red and green corners
    const QUAD: &str = r##"{"op":"geometry","id":"quad","position":[-1,-1,0, 1,-1,0, 1,1,0, -1,1,0],
        "color":[1,0,0, 1,0,0, 0,1,0, 0,1,0],"index":[0,1,2, 0,2,3]}"##;

    fn quad_tree(how: &str) -> Json {
        let mesh = match how {
            "child" => r##"{"t":"mesh","a":{"name":"q"},"c":[
                {"t":"bufferGeometry","a":{"buffer":"quad"},"c":[]},
                {"t":"meshBasicMaterial","a":{"vertexColors":true},"c":[]}]}"##,
            _ => r##"{"t":"mesh","a":{"name":"q","geometry":{"buffer":"quad"}},"c":[
                {"t":"meshBasicMaterial","a":{"vertexColors":true},"c":[]}]}"##,
        };
        parse(&format!(r##"{{"t":"scene3d","a":{{}},"c":[
            {{"t":"perspectiveCamera","a":{{"position":[0,0,5],"fov":50,"lookAt":[0,0,0]}},"c":[]}},{}]}}"##, mesh))
    }

    #[test]
    fn a_games_own_geometry_draws_and_picks() {
        for how in ["child", "prop"] {
            let mut h = Host::new();
            let r = h.world.sync(&parse(QUAD));
            assert_eq!(r.get("vertices").as_num(0.0), 4.0);
            assert_eq!(r.get("triangles").as_num(0.0), 2.0);
            h.set_scene(quad_tree(how));
            h.frame(400.0, 400.0, 0.0);
            assert!(h.world.drawn > 0, "{}: the quad was drawn", how);
            assert_eq!(h.pick(200.0, 200.0).first().map(|j| j.get("name").as_str()), Some("q".to_string()), "{}", how);
            assert!(h.pick(5.0, 5.0).is_empty(), "{}: the corner is not on it", how);
        }
    }

    #[test]
    fn a_disposed_geometry_is_not_drawn() {
        let mut h = Host::new();
        h.world.sync(&parse(QUAD));
        h.set_scene(quad_tree("child"));
        h.frame(400.0, 400.0, 0.0);
        // (270, 200) is on the quad but off three.js's default 1 x 1 x 1 box
        assert!(!h.pick(270.0, 200.0).is_empty());
        h.world.sync(&parse(r#"{"op":"disposeGeometry","id":"quad"}"#));
        h.frame(400.0, 400.0, 0.0);
        assert!(h.pick(270.0, 200.0).is_empty(), "the mesh fell back to the default box");
    }

    #[test]
    fn gl_output_is_triangles() {
        let mut h = Host::new();
        h.gl = true;
        h.set_scene(cube_tree());
        h.still(400.0, 400.0);
        assert!(!h.tris.is_empty());
    }

    #[test]
    fn patch_adds_to_the_scene_graph() {
        let mut h = Host::new();
        h.patch("camera", &parse(r#"{ "x": 0, "y": 0, "z": 10, "lookAt": [0, 0, 0] }"#));
        h.patch("add", &parse(r##"{ "id": "b", "shape": "box", "size": 2, "color": "#00ff00" }"##));
        h.frame(400.0, 400.0, 1.0 / 60.0);
        assert!(h.scene.drawn > 0 || h.draw.nums.len() > 0);
    }
}
