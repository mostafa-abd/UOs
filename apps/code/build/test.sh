#!/bin/bash
# Runs RSCode's own tests with ours among them, and those of the parts below it that we change.
#
#   apps/code/build/test.sh <folder made by prepare.mjs>
set -euo pipefail
cd "$1"
failed=0
TSRS_TEST=1 bun test port/tools/tsrs port/tools/package/markdown-lists.test.ts || failed=1
cd native
export CARGO_PROFILE_DEV_DEBUG=false CARGO_PROFILE_TEST_DEBUG=false

# The renderer has a workspace of its own. It gets the versions of the program.
cp Cargo.lock vendor/gpui-fast/Cargo.lock
(cd vendor/gpui-fast && CARGO_TARGET_DIR=../../target/renderer cargo test -p gpui_renderer_wgpu --lib -- cosmic_text_system base_direction software) || failed=1

cargo test -p config --locked || failed=1

# Some tests build an extension.
rustup target add wasm32-wasip2
xvfb-run -a -s '-screen 0 1280x800x24' cargo test -p app --locked --no-fail-fast || failed=1
exit $failed
