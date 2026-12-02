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
# RG: the rg binary (default target/release/rg, built first).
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
# (built every time unless RG is given: a cached target/ holds an rg made from
# another Ranger3D, and `cargo run -p rg_cli` builds only the rg_cli binary)
if [[ -z "${RG:-}" ]]; then
  cargo build --release -p rg_cli --bin rg >/dev/null || exit 1
fi
RG="${RG:-target/release/rg}"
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
    # (CI keeps no pictures it can show: the changed area's middle row, expected | got)
    area="$(grep -o 'x [0-9]*\.\.[0-9]*, y [0-9]*\.\.[0-9]*' "$OUT/$name-compare.txt" 2>/dev/null | head -1)"
    if [[ -n "$area" ]] && command -v python3 >/dev/null; then
      python3 - "$HERE/expected/$name.png" "$OUT/$name.png" "$area" <<'PY' || true
import sys, re, zlib, struct
def png(path):
    d = open(path, 'rb').read(); i = 8; w = h = 0; idat = b''
    while i < len(d):
        n, t = struct.unpack('>I4s', d[i:i + 8]); c = d[i + 8:i + 8 + n]; i += 12 + n
        if t == b'IHDR': w, h, bits, ct = struct.unpack('>IIBB', c[:10]); bpp = 4 if ct == 6 else 3
        elif t == b'IDAT': idat += c
    raw = zlib.decompress(idat); rows = []; prev = bytearray(w * bpp); s = w * bpp
    for y in range(h):
        f = raw[y * (s + 1)]; line = bytearray(raw[y * (s + 1) + 1:(y + 1) * (s + 1)])
        for x in range(s):
            a = line[x - bpp] if x >= bpp else 0; b = prev[x]; c2 = prev[x - bpp] if x >= bpp else 0
            if f == 1: line[x] = (line[x] + a) & 255
            elif f == 2: line[x] = (line[x] + b) & 255
            elif f == 3: line[x] = (line[x] + (a + b) // 2) & 255
            elif f == 4:
                p = a + b - c2; pa, pb, pc = abs(p - a), abs(p - b), abs(p - c2)
                line[x] = (line[x] + (a if pa <= pb and pa <= pc else b if pb <= pc else c2)) & 255
        rows.append(line); prev = line
    return w, bpp, rows
x0, x1, y0, y1 = map(int, re.findall(r'\d+', sys.argv[3]))
y = (y0 + y1) // 2
for path in sys.argv[1:3]:
    w, bpp, rows = png(path)
    print('   ', path.split('/')[-1], 'row', y, ' '.join('%d:%s' % (x, tuple(rows[y][x * bpp:x * bpp + 3])) for x in range(max(0, x0 - 3), min(w, x1 + 4))))
PY
    fi
    failed=$((failed + 1))
  else
    echo "ok    $name"
  fi
done <"$HERE/cases.txt"
echo "$n render cases, $failed failed"
[[ $failed -eq 0 ]]
