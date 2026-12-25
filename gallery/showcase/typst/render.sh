#!/bin/sh
# Draws the Typst counterparts of the showcase figures, 830 pixels wide, beside their sources.
#
#   gallery/showcase/typst/render.sh            # all figures
#   gallery/showcase/typst/render.sh tides ...
#
# Needs Typst 0.15.1, @preview/lilaq:0.6.0 (charts), @preview/chronos:0.3.0 (lending), and the static font instances that
# gallery/render-baselines.sh writes on its first run.
set -eu
cd "$(dirname "$0")"
CACHE=${TYMPAN_GALLERY_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/tympan-gallery}
[ -d "$CACHE/fonts" ] || { echo "no fonts in $CACHE/fonts: run gallery/render-baselines.sh" >&2; exit 1; }
[ $# -gt 0 ] || set -- $(ls *.typ | sed '/^kit\.typ$/d; s/\.typ$//')
for n in "$@"; do
    typst compile --root .. --ignore-system-fonts --font-path "$CACHE/fonts" --ppi 72 "$n.typ" "$n.png"
done
