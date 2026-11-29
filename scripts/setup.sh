#!/usr/bin/env bash
# Puts Ranger3D's source dependencies in .deps/ at the revisions it was built
# and tested with:
#
#   .deps/Ranger        the Ranger compiler (rgrc) and the `ranger` prelude crate
#   .deps/RangerThree   three.js's API in strict Rust (three/, built as the
#                       `rangerthree` crate by crates/rg_three against our Ranger)
#
# With RANGER_DIR / RANGERTHREE_DIR set to existing checkouts it links those
# instead of cloning. RangerGames' scripts/setup.sh does that, so a game
# build has one Ranger and one RangerThree.
set -euo pipefail
cd "$(dirname "$0")/.."
RANGER_REV=e4e275e9d3d33da249572cca14774011a210c670
RT_REV=fcab8e3a1951c2162d58e4d6b54c8487880b0613
mkdir -p .deps

fetch() { # name url rev
  local dir=".deps/$1"
  if [[ -L "$dir" ]]; then return; fi
  if [[ ! -d "$dir/.git" ]]; then
    git clone --filter=blob:none --no-checkout "$2" "$dir"
  fi
  git -C "$dir" fetch --filter=blob:none origin "$3" 2>/dev/null || git -C "$dir" fetch origin
  git -C "$dir" checkout -q "$3"
}

link() { # name dir
  rm -rf ".deps/$1"
  ln -sfn "$(cd "$2" && pwd)" ".deps/$1"
}

if [[ -n "${RANGER_DIR:-}" ]]; then link Ranger "$RANGER_DIR"; else fetch Ranger https://github.com/terotests/Ranger.git "$RANGER_REV"; fi
if [[ -n "${RANGERTHREE_DIR:-}" ]]; then link RangerThree "$RANGERTHREE_DIR"; else fetch RangerThree https://github.com/terotests/RangerThree.git "$RT_REV"; fi
echo "ready: .deps/Ranger ($(git -C .deps/Ranger rev-parse --short HEAD)), .deps/RangerThree ($(git -C .deps/RangerThree rev-parse --short HEAD))"
