#!/bin/sh
# Writes gallery/out/ (the Tympan renders) and gallery/sheet/*.png (the comparison with the D2 and
# Typst baselines in gallery/baseline/, which render-baselines.sh makes). `cargo test` fails while
# any of them is out of date.
set -eu
cd "$(dirname "$0")/.."
TYMPAN_GALLERY=write cargo test -q -p tympan --test gallery
