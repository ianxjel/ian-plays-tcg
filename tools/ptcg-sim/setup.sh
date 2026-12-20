#!/bin/sh
# Clone ct-engine at the tested commit, apply the local engine fixes, build.
set -e
cd "$(dirname "$0")"
ENGINE_COMMIT=2192f00
if [ ! -d ct-engine ]; then
  git clone https://github.com/chenxiao-guan/ct-engine.git ct-engine
fi
git -C ct-engine fetch --quiet origin || true
if git -C ct-engine apply --reverse --check ../engine-fixes.patch 2>/dev/null; then
  echo "Engine fixes already applied"
else
  # Start from a clean tree at the tested commit (drops any older local patch).
  git -C ct-engine checkout --quiet -- .
  git -C ct-engine checkout --quiet "$ENGINE_COMMIT"
  git -C ct-engine apply ../engine-fixes.patch
  echo "Applied engine-fixes.patch to ct-engine $ENGINE_COMMIT"
fi
cargo build --release
echo "Built: target/release/run, gauntlet, cards, check_wild_growth"
