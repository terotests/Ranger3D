# Ranger3D

The 3D core of [RangerGames](https://github.com/terotests/RangerGames) as its
own repository, so that RangerGames (games on the web, Android and Quest) and
Sliqtly (3D in presentations) share one 3D stack. Written in Rust; the
portable core stays in Ranger's strict subset so Ranger can write it for
other targets.

| Crate | What |
|---|---|
| `crates/rg_core` | portable core (Ranger strict subset): JSON, VFS, frame clock, animations, easing, input events |
| `crates/rg_shader` + `shaders/` | the GLSL: built-in stages, `lib/*.glsl`, the assembler (`#include`, host defines), game hooks |
| `crates/rg_gl` | the draw stream painted with WebGL2 / OpenGL ES 3 in one surface |
| `crates/rg_three` | [RangerThree](https://github.com/terotests/RangerThree)'s `three` crate built against our Ranger |
| `crates/rg3d_c` | `rg3d::host::Host` behind a C ABI: a WebAssembly module (Sliqtly) or a native library (`r3d_new`, `r3d_set_scene`, `r3d_patch`, `r3d_frame`, `r3d_pick` …) |
| `crates/rg3d` | the 3D scene: `rg.three` scene graph (`scene3d`), `<scene3d>` fiber (React Three Fiber names), glTF, globes, particles, clouds, splats, fluid, XR eyes, and the draw stream they write |

Nothing here knows about CErXes, EVG or games. A host sends JSON commands and
gets a draw stream, triangles and GPU draws that `rg_gl` paints.

## Build

```sh
scripts/setup.sh          # .deps/Ranger, .deps/RangerThree at pinned revisions
cargo test --workspace
scripts/check-ranger.sh   # rg_core still in Ranger's subset (needs node)
```

## Used by

- **RangerGames**: `scripts/setup.sh` there pins a Ranger3D revision into
  `.deps/Ranger3D` and links its own Ranger and RangerThree into it; the
  engine crates depend on `.deps/Ranger3D/crates/*` by path. A change here
  reaches the games when RangerGames bumps `R3D_REV`.
- **Sliqtly** (planned, V2): `<scene3d>` in presentations drawn by rg3d + rg_gl
  as a WebAssembly module.

## Plan

V1 (this repository's start): the crates above moved out of RangerGames
unchanged, plus the host API for non-game hosts (`rg3d::host`: `set_scene`,
`patch`, `frame(w, h, dt)`, `pick(x, y)`, `still(w, h)`) and its C ABI
(`rg3d_c`; `cargo build --release --target wasm32-wasip1 -p rg3d_c` gives a
~1 MB module). Next: screen-space passes in rg_gl (bloom, depth-based depth of
field, per-pixel exponential and height fog, light shafts), then V2: Sliqtly
draws its `<scene3d>` programs with rg3d_c.

License: AGPL-3.0-or-later (`crates/rg_three`'s RangerThree code: MIT).
