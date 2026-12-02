#!/usr/bin/env bash
# Ranger3D's render tests: small scenes (scenes/, each one thing or one mix of
# things) painted by RangerGames' `rg shot` with the real GL renderer (Mesa
# llvmpipe in the cloud and CI), each picture compared with the one kept in
# expected/, and the draw-path report checked against expected/<name>.expect.
#
#   cd RangerGames && bash ../Ranger3D/tests/render/run.sh            # check
#   cd RangerGames && bash ../Ranger3D/tests/render/run.sh --update   # keep the new pictures
#   … run.sh material                                                # one case
#
# RG: the rg binary (default target/release/rg, built when missing).
# A difference is allowed up to RENDER_MAX_PERCENT (0.5) % of the pixels
# differing by more than RENDER_TOLERANCE (24 of 255): another Mesa version
# rounds edges a little differently; expected/<name>.max sets a case's own
# percentage (a thin line is a few hundredths of a percent). The pictures of a failed case are in
# target/render/ (<name>.png, <name>-diff.png).
set -uo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
update=0
only=()
for a in "$@"; do
  if [[ "$a" == "--update" ]]; then update=1; else only+=("$a"); fi
done
RG="${RG:-target/release/rg}"
if [[ ! -x "$RG" ]]; then
  cargo build --release -p rg_cli >/dev/null || exit 1
fi
OUT=target/render
mkdir -p "$OUT" "$HERE/expected"
tol="${RENDER_TOLERANCE:-24}"
maxp="${RENDER_MAX_PERCENT:-0.5}"
failed=0
n=0
while IFS='|' read -r name scene opts; do
  trim() { local v="${1#"${1%%[![:space:]]*}"}"; echo "${v%"${v##*[![:space:]]}"}"; }
  name="$(trim "$name")"
  [[ -z "$name" || "$name" == \#* ]] && continue
  if [[ ${#only[@]} -gt 0 && ! " ${only[*]} " == *" $name "* ]]; then continue; fi
  scene="$(trim "$scene")"
  n=$((n + 1))
  # shellcheck disable=SC2086
  "$RG" shot "$HERE/scenes" "$scene" --at 0.5 $opts --out "$OUT/$name.png" >"$OUT/$name.txt" 2>&1
  status=$?
  why=""
  if [[ $status -ne 0 ]]; then why="rg shot failed ($status)"; fi
  if [[ -z "$why" && $update -eq 1 ]]; then
    cp "$OUT/$name.png" "$HERE/expected/$name.png"
    echo "kept  $name"
    continue
  fi
  if [[ -z "$why" ]]; then
    if [[ ! -f "$HERE/expected/$name.png" ]]; then
      why="no expected/$name.png (run.sh --update)"
    elif ! "$RG" compare "$HERE/expected/$name.png" "$OUT/$name.png" --tolerance "$tol" --max-percent "$(cat "$HERE/expected/$name.max" 2>/dev/null || echo "$maxp")" --out "$OUT/$name-diff.png" >"$OUT/$name-compare.txt" 2>&1; then
      why="picture: $(head -2 "$OUT/$name-compare.txt" | tr '\n' ' ')"
    fi
  fi
  if [[ -f "$HERE/expected/$name.expect" ]]; then
    while IFS= read -r line; do
      [[ -z "$line" || "$line" == \#* ]] && continue
      if ! grep -qF -- "$line" "$OUT/$name.txt"; then why="${why:+$why; }report lacks: $line"; fi
    done <"$HERE/expected/$name.expect"
  fi
  if [[ -n "$why" ]]; then
    echo "FAIL  $name: $why"
    failed=$((failed + 1))
  else
    echo "ok    $name"
  fi
done <"$HERE/cases.txt"
echo "$n render cases, $failed failed"
[[ $failed -eq 0 ]]
