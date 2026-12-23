#!/bin/sh
# Writes the comparison with the D2 and Typst baselines in gallery/baseline/ (which
# render-baselines.sh makes): gallery/sheet/*.png, committed, and gallery/out/ (every Tympan
# render and the sheet at 2x), ignored.
#
#   gallery/render.sh                    # all figures
#   gallery/render.sh 06-greenhouse ...
#
# `cargo test` names the figures whose pixels, D2 or Typst source, baseline or tool version have
# changed since their images were made.
set -eu
cd "$(dirname "$0")/.."
TYMPAN_GALLERY="write $*" cargo test -q -p tympan --test gallery
