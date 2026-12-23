#!/bin/sh
# Writes the comparison with the D2 and Typst baselines in gallery/baseline/ (which
# render-baselines.sh makes): gallery/sheet/*.png, committed, and gallery/out/ (every Tympan
# render and the sheet at 2x), ignored. `cargo test` fails when a source, baseline, kit or
# version has changed since the sheet was made; a change inside Tympan asks for nothing.
set -eu
cd "$(dirname "$0")/.."
TYMPAN_GALLERY=write cargo test -q -p tympan --test gallery
