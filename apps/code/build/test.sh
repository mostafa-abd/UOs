#!/bin/bash
# Runs RSCode's own tests, and ours, of the parts that our patches touch.
#
#   apps/code/build/test.sh <folder made by prepare.mjs>
set -euo pipefail
cd "$1"
failed=0
TSRS_TEST=1 bun test port/tools/tsrs || failed=1
cd native
export CARGO_PROFILE_DEV_DEBUG=false CARGO_PROFILE_TEST_DEBUG=false

# The renderer has a workspace of its own. It gets the versions of the program.
cp Cargo.lock vendor/gpui-fast/Cargo.lock
(cd vendor/gpui-fast && CARGO_TARGET_DIR=../../target/renderer cargo test -p gpui_renderer_wgpu --lib -- cosmic_text_system base_direction software) || failed=1

parts=(
  editor:: workbench::editor_view workbench::find_widget workbench::input_box_view
  workbench::diagnostics workbench::word_wrap workbench::content_hover workbench::debug_hover
  workbench::search_editor_view workbench::dialogs workbench::extension_editor
  workbench::title_bar_style workbench::part_grid workbench::menubar
  workbench::trusted_publishers product:: settings_import the_settings_of_the_program
)
xvfb-run -a -s '-screen 0 1280x800x24' cargo test -p app --locked -- "${parts[@]}" || failed=1
exit $failed
