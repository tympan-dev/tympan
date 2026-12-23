#!/bin/sh
# Regenerate the D2 and Typst baselines in gallery/baseline/ from gallery/d2/ and gallery/typst/.
#
#   gallery/render-baselines.sh                 # all figures
#   gallery/render-baselines.sh 04-parcel-lockers ...
#
# Pinned tools (checked below):
#   D2        0.12.0   (TALA, ELK and dagre are built in)
#             d2-v0.12.0-linux-amd64.tar.gz
#             sha256 8daa31858e841345798c8b1ab54ef815f07b3f4318f39e764784d23178124001
#   Typst     0.15.1,  with @preview/fletcher:0.5.8
#   fontTools 4.69.1, Pillow 12.0.0 (defect crops)
#   google/fonts at ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9 (DM Sans, Space Grotesk; OFL 1.1)
#
# Set D2=/path/to/d2 if the d2 on PATH is another version. Needs python3, curl and network on the
# first run (fonts, fontTools and the Fletcher package are cached). Nothing is installed globally.
set -eu
cd "$(dirname "$0")"

D2=${D2:-d2}
TYPST=${TYPST:-typst}
CACHE=${TYMPAN_GALLERY_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/tympan-gallery}
FONTS_COMMIT=ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9
FONTTOOLS=4.69.1
PILLOW=12.0.0

case $("$D2" version) in v0.12.0 | 0.12.0) ;; *) echo "need D2 0.12.0 (set D2=)" >&2; exit 1 ;; esac
case $("$TYPST" --version) in "typst 0.15.1"*) ;; *) echo "need Typst 0.15.1" >&2; exit 1 ;; esac

# Static instances of the two variable fonts: D2 takes one file per style.
if [ ! -f "$CACHE/fonts/.done-$FONTS_COMMIT-$FONTTOOLS-$PILLOW" ]; then
    mkdir -p "$CACHE/dl" "$CACHE/fonts"
    [ -x "$CACHE/venv/bin/python" ] || python3 -m venv "$CACHE/venv"
    "$CACHE/venv/bin/pip" install -q --disable-pip-version-check "fonttools==$FONTTOOLS" "pillow==$PILLOW"
    base=https://raw.githubusercontent.com/google/fonts/$FONTS_COMMIT/ofl
    curl -fsSLg -o "$CACHE/dl/DMSans.ttf" "$base/dmsans/DMSans%5Bopsz,wght%5D.ttf"
    curl -fsSLg -o "$CACHE/dl/SpaceGrotesk.ttf" "$base/spacegrotesk/SpaceGrotesk%5Bwght%5D.ttf"
    (cd "$CACHE/dl" && sha256sum -c --quiet) <<SUMS
8cd08d97e89c24d0aa92edd2f0f4c8ee6195eee9b7c9f154865a58b02f0c1c0d  DMSans.ttf
acad6de1fc93436f5c0f1f4137751ef04f1aea3063e7036535970ffcfbd79f72  SpaceGrotesk.ttf
SUMS
    "$CACHE/venv/bin/python" -I - "$CACHE/dl" "$CACHE/fonts" <<'PY'
import sys
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
src, out = sys.argv[1:]
for file, weights, pins in (("DMSans", (400, 500, 600), {"opsz": 14}), ("SpaceGrotesk", (600, 700), {})):
    for weight in weights:
        font = TTFont(f"{src}/{file}.ttf", recalcTimestamp=False)
        font = instancer.instantiateVariableFont(font, {"wght": weight, **pins})
        font["OS/2"].usWeightClass = weight
        # One family name per typeface, so that Typst picks instances by weight.
        family = "DM Sans" if file == "DMSans" else "Space Grotesk"
        for rec in font["name"].names:
            if rec.nameID in (1, 16):
                rec.string = family
        font.save(f"{out}/{file}-{weight}.ttf")
PY
    : >"$CACHE/fonts/.done-$FONTS_COMMIT-$FONTTOOLS-$PILLOW"
fi
F=$CACHE/fonts

[ $# -gt 0 ] || set -- $(cd d2 && ls [0-9]*.d2 | sed 's/\.d2$//')

# The natural width of an SVG, from its first viewBox.
svg_width() { grep -o 'viewBox="[^"]*"' "$1" | head -n 1 | awk -F'[" ]' '{ print $4 }'; }
ratio() { awk -v a="$1" -v b="$2" 'BEGIN { printf "%.8f", (a - 0.005) / b }'; }

# D2 0.12 writes PNGs at twice --scale, hence 415 and 830 for 830 and 1660 pixels.
# D2: font slots carry the kit's roles. bold = box labels (DM Sans 600), italic = edge labels
# (DM Sans 500, upright), regular = notes, mono-bold = title and container headings (Space Grotesk).
d2run() {
    "$D2" --pad 28 --omit-version --no-xml-tag \
        --font-regular "$F/DMSans-400.ttf" --font-italic "$F/DMSans-500.ttf" \
        --font-semibold "$F/DMSans-500.ttf" --font-bold "$F/DMSans-600.ttf" \
        --font-mono "$F/SpaceGrotesk-600.ttf" --font-mono-semibold "$F/SpaceGrotesk-600.ttf" \
        --font-mono-italic "$F/SpaceGrotesk-600.ttf" --font-mono-bold "$F/SpaceGrotesk-700.ttf" "$@"
}

for n in "$@"; do
    echo "== $n"
    d2run --scale 1 "d2/$n.d2" "baseline/$n.d2.svg" 2>/dev/null || { d2run --scale 1 "d2/$n.d2" "baseline/$n.d2.svg"; exit 1; }
    w=$(svg_width "baseline/$n.d2.svg")
    d2run --scale "$(ratio 415 "$w")" "d2/$n.d2" "baseline/$n.d2.830.png" >/dev/null 2>&1
    d2run --scale "$(ratio 830 "$w")" "d2/$n.d2" "baseline/$n.d2.1660.png" >/dev/null 2>&1
    # validate reports problems in the source; keep whatever it says, pass or fail.
    "$D2" validate --json "d2/$n.d2" >"baseline/$n.d2.validate.json" || true

    ty() { "$TYPST" compile --root typst --ignore-system-fonts --font-path "$F" "typst/$n.typ" "$@"; }
    ty "baseline/$n.typst.svg"
    w=$(svg_width "baseline/$n.typst.svg")
    ty --ppi "$(ratio 59760 "$w")" "baseline/$n.typst.830.png"
    ty --ppi "$(ratio 119520 "$w")" "baseline/$n.typst.1660.png"
    printf '   natural width: d2 %s, typst %s\n' "$(svg_width "baseline/$n.d2.svg")" "$w"
done

# The defect crops named in README.md: nearest-neighbour enlargements of the renders above. The
# boxes are pixel rectangles in the source render, so look at them again after changing a source.
mkdir -p baseline/defects
"$CACHE/venv/bin/python" -I - baseline <<'PY'
import sys
from PIL import Image
root = sys.argv[1]
for name, source, box, zoom in (
    ("d2-05-label-on-border", "05-school-timetable.d2.1660", (320, 190, 500, 270), 4),
    ("d2-06-label-patch", "06-greenhouse.d2.1660", (335, 360, 530, 420), 4),
    ("d2-08-label-breaks-line", "08-bike-hub.d2.1660", (380, 460, 660, 520), 3),
    ("d2-10-collapsed-edge", "10-ferry-terminal.d2.1660", (690, 480, 900, 600), 4),
    ("d2-10-soft-rule", "10-ferry-terminal.d2.830", (12, 40, 62, 70), 8),
    ("typst-01-label-baselines", "01-bakery-bread.typst.1660", (260, 135, 720, 195), 3),
    ("typst-05-label-touches", "05-school-timetable.typst.1660", (660, 250, 820, 320), 4),
    ("typst-07-loop", "07-book-loan-states.typst.1660", (880, 205, 1360, 400), 2),
    ("typst-10-head-on-corner", "10-ferry-terminal.typst.1660", (1110, 300, 1200, 360), 4),
    ("typst-10-soft-rule", "10-ferry-terminal.typst.830", (12, 45, 62, 75), 8),
):
    im = Image.open(f"{root}/{source}.png").crop(box)
    im = im.resize((im.width * zoom, im.height * zoom), Image.Resampling.NEAREST)
    im.save(f"{root}/defects/{name}.png", optimize=True)
PY
