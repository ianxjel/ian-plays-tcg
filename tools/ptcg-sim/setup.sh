#!/bin/sh
# Clone ct-engine at the tested commit, apply the local Wild Growth patch, build.
set -e
cd "$(dirname "$0")"
ENGINE_COMMIT=2192f00
if [ ! -d ct-engine ]; then
  git clone https://github.com/chenxiao-guan/ct-engine.git ct-engine
fi
git -C ct-engine fetch --quiet origin || true
if git -C ct-engine apply --reverse --check ../wild-growth.patch 2>/dev/null; then
  echo "Wild Growth patch already applied"
else
  git -C ct-engine checkout --quiet "$ENGINE_COMMIT"
  git -C ct-engine apply ../wild-growth.patch
  echo "Applied Wild Growth patch to ct-engine $ENGINE_COMMIT"
fi
cargo build --release
echo "Built: target/release/run, target/release/cards, target/release/check_wild_growth"
