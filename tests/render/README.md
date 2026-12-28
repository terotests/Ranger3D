# Render tests (Ranger3D Lab)

Small scenes, each testing one thing or one mix of things, painted with the
real GL renderer by RangerGames' `rg shot` (Mesa llvmpipe in the cloud and in
CI) and compared with the pictures kept in `expected/`. The draw-path report
(`--paths`, `--vr`) is checked too: `expected/<name>.expect` holds lines the
output must contain. CI (`.github/workflows/ci.yml`) runs them on every PR.

```sh
cd RangerGames                                   # with RANGER3D_DIR=../Ranger3D scripts/setup.sh
bash ../Ranger3D/tests/render/run.sh             # all cases
bash ../Ranger3D/tests/render/run.sh material    # one case
bash ../Ranger3D/tests/render/run.sh --update    # keep the new pictures (look at them first)
```

A failed case leaves `target/render/<name>.png`, `<name>-diff.png` (changed
pixels red) and `<name>.txt` (rg shot's output).

| Scene | What it tests | Cases |
|---|---|---|
| material | one textured quad per look: plain, shiny, smooth, blur, see-through, no uvs; the picture shows or the report says `LOST=` | material |
| transparent | see-through planes in front of, behind and through a solid box: order, no depth written by see-through faces | transparent |
| additive | dim additive lights: rows of 1, 4, 16, 64 discs with the same total light | additive |
| multiview | a headset: plain GPU meshes keep the one pass; an out-of-focus mesh ends it and is named | multiview-gpu, multiview-blur |
| stereo | thin bars and a slanted ring in both eyes | stereo |
| blurlay | an out-of-focus box cut by the view's edge, so each headset eye paints a picture of its own size: no line at the smaller picture's top and right edges (Solar Pilot launch, 2026-12-02); its own limit in `expected/blurlay.max` | blurlay |
| globes | a planet (globe shader) with boxes in front of, behind and beside it: the one behind is hidden, on the GPU path and on the CPU path | globes, globes-cpu |
| textatlas | more text on screen than the 2048 × 2048 text atlas holds (four pixels a unit, painted every frame): every line reads right, no letters of other lines (Lataa pelejä on a tablet, 2026-12-19) | textatlas |
| trees | trees (`shape: "tree"`): leaves cut by their picture, bark, shadows, a bare and a coloured one, coarser ones far off; in a headset still one pass; the plain form without GPU meshes | trees, trees-vr, trees-cpu |

The scenes are ordinary game folders: they also run on a phone or a Quest
(copy one into RangerGames' `games/` and use `scripts/dev.sh`) and in the
browser, as far as the platforms allow.

## The rule

A new engine render bug gets a small scene here (or a case of an existing
scene with `--set key=value`, read by `rg.load`) before it is fixed: the case
first fails, then passes. A picture changed on purpose is kept with
`--update` in the same PR, and the PR says why.

## Known issues the pictures keep (to fix later, on purpose)

- additive: the 64-disc row (alpha 0.00125 each) is not drawn at all and the
  16-disc row shifts colour: an 8-bit frame rounds dim added light away.
- material: an out-of-focus quad and a see-through quad are drawn without
  their picture (said as `LOST=`); a box has no uvs, so its picture never shows.
- Globes: a game's own surface shader and the phone's near-ground mesh are not drawn by rg shot (the engine's ray-cast look is).
