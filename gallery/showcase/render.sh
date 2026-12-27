#!/bin/sh
# Draws the showcase figures into gallery/showcase/renders/, committed: for each figure an SVG,
# a PNG at most 830 pixels wide and a PNG at twice the natural size, light and dark; for a figure
# built up in steps also a GIF at most 830 pixels wide.
#
#   gallery/showcase/render.sh                  # all figures
#   gallery/showcase/render.sh observatory ...
set -eu
cd "$(dirname "$0")"
cargo build -q --release -p tympan
tympan=../../target/release/tympan
mkdir -p renders
if [ "$#" -eq 0 ]; then
    set -- *.toml
fi
for figure in "$@"; do
    name=${figure%.toml}
    "$tympan" render "$name.toml" -o "renders/$name.svg" --themes light,dark >/dev/null
    for theme in light dark; do
        "$tympan" render "$name.toml" -o "renders/$name.$theme.png" --theme "$theme" --width 830 >/dev/null
        "$tympan" render "$name.toml" -o "renders/$name.$theme@2x.png" --theme "$theme" --scale 2 >/dev/null
        if grep -q "^reveal" "$name.toml"; then
            "$tympan" render "$name.toml" -o "renders/$name.$theme.gif" --theme "$theme" --width 830 >/dev/null
        fi
    done
done
