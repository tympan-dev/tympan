#!/bin/sh
# Draws the D2 counterpart of the showcase sequence, 830 pixels wide, beside its source.
#
# Needs D2 0.12.0 (set D2 to its path if `d2` is another) and the static font instances that gallery/render-baselines.sh writes on its
# first run.
set -eu
cd "$(dirname "$0")"
CACHE=${TYMPAN_GALLERY_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/tympan-gallery}
F=$CACHE/fonts
[ -d "$F" ] || { echo "no fonts in $F: run gallery/render-baselines.sh" >&2; exit 1; }
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
draw() {
    "${D2:-d2}" --pad 28 --omit-version --no-xml-tag \
        --font-regular "$F/DMSans-400.ttf" --font-italic "$F/DMSans-500.ttf" \
        --font-semibold "$F/DMSans-500.ttf" --font-bold "$F/DMSans-600.ttf" \
        --font-mono "$F/SpaceGrotesk-600.ttf" --font-mono-semibold "$F/SpaceGrotesk-600.ttf" \
        --font-mono-italic "$F/SpaceGrotesk-600.ttf" --font-mono-bold "$F/SpaceGrotesk-700.ttf" \
        "$@"
}
draw --scale 1 lending.d2 "$tmp/natural.svg"
width=$(grep -o 'viewBox="[^"]*"' "$tmp/natural.svg" | head -1 | awk -F'[" ]' '{print $4}')
# D2 writes a PNG at twice its scale.
draw --scale "$(awk -v w="$width" 'BEGIN { printf "%.8f", 414.995 / w }')" lending.d2 lending.png
