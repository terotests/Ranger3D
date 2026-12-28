//! The tree generator against EZ-Tree itself: tests/ez_tree.json holds what
//! the original (dgreenheck/ez-tree dcf309b, three.js) grows from each of its
//! presets: corners, triangles, the corners' mean and seven corners of each mesh.
use rg_core::json;
use rg_core::tree::{grow, Tree, TreeDetail, TreeMesh, TreeOptions};
use rg_core::tree_presets::{tree_preset, TREE_PRESETS};

fn tree(name: &str) -> Tree {
    let mut o = TreeOptions::new();
    o.read(&json::parse(&tree_preset(name)));
    grow(&o)
}

fn compare(name: &str, m: &TreeMesh, want: &json::Json) {
    let near = |a: f64, b: f64, what: &str| assert!((a - b).abs() < 1e-5, "{} {}: {} is not {}", name, what, a, b);
    assert_eq!(m.verts.len() / 3, want.get("corners").as_num(0.0) as usize, "{} corners", name);
    assert_eq!(m.tris.len() / 3, want.get("tris").as_num(0.0) as usize, "{} triangles", name);
    let n = (m.verts.len() / 3) as f64;
    for k in 0..3 {
        near(m.verts.iter().skip(k).step_by(3).sum::<f64>() / n, want.get("mean").items()[k].as_num(9e9), "mean");
    }
    for c in want.get("at").items() {
        let c: Vec<f64> = c.items().iter().map(|x| x.as_num(9e9)).collect();
        let i = c[0] as usize;
        for k in 0..3 {
            near(m.verts[i * 3 + k], c[1 + k], "corner");
            near(m.normals[i * 3 + k], c[4 + k], "normal");
        }
        near(m.uvs[i * 2], c[7], "u");
        near(m.uvs[i * 2 + 1], c[8], "v");
    }
}

#[test]
fn the_same_seed_grows_the_same_tree_as_ez_tree() {
    let want = json::parse(include_str!("ez_tree.json"));
    let mut n = 0;
    for name in TREE_PRESETS.split(' ') {
        let w = want.get(name);
        if w.is_null() {
            continue;
        }
        let t = tree(name);
        compare(name, &t.bark_mesh(&TreeDetail::full()), &w.get("bark"));
        compare(name, &t.leaf_mesh(&TreeDetail::full()), &w.get("leaf"));
        n += 1;
    }
    assert_eq!(n, 15);
}

#[test]
fn every_preset_grows_and_gets_coarser() {
    for name in TREE_PRESETS.split(' ') {
        let t = tree(name);
        let d = TreeDetail { section_step: 3, segment_scale: 0.5, leaf_step: 4, leaf_scale: 1.8, leaf_single: true, min_radius: 0.2 };
        let (b, l) = (t.bark_mesh(&TreeDetail::full()), t.leaf_mesh(&TreeDetail::full()));
        let (b2, l2) = (t.bark_mesh(&d), t.leaf_mesh(&d));
        println!("{:14} {:6} + {:6} triangles, coarse {:5} + {:5}", name, b.tris.len() / 3, l.tris.len() / 3, b2.tris.len() / 3, l2.tris.len() / 3);
        assert!(b.verts.iter().chain(l.verts.iter()).all(|x| x.is_finite()), "{}", name);
        assert!(b2.tris.len() < b.tris.len() && l2.tris.len() < l.tris.len(), "{}", name);
        let n = (b.verts.len() / 3) as i64;
        assert!(b.tris.iter().all(|i| *i >= 0 && *i < n));
    }
}

#[test]
fn bad_options_still_end() {
    let mut o = TreeOptions::new();
    o.read(&json::parse(r#"{ "branch": { "levels": 99, "children": [1, 0, 2], "sections": [0, 0, 0, 0], "segments": { "0": -5 } }, "leaves": { "count": 0 } }"#));
    let t = grow(&o);
    assert!(t.bark_mesh(&TreeDetail::full()).tris.len() > 0);
}
