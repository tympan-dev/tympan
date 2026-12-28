# Notices

Third-party material in this repository, with its licence. Add a line here in the same change
that adds the material.

| Material | Where | Licence |
|---|---|---|
| Space Grotesk glyph outlines (the wordmark) | `assets/tympan-logo*.svg` | SIL Open Font License 1.1, `assets/SpaceGrotesk-OFL.txt` |
| DM Sans and Space Grotesk, as glyph outlines and as font subsets embedded by D2 | `gallery/baseline/` | SIL Open Font License 1.1, `assets/DMSans-OFL.txt`, `assets/SpaceGrotesk-OFL.txt` |
| DM Sans variable font file (test fixture, not shipped) | `crates/tympan-text/tests/fonts/DMSans-Variable.ttf` | SIL Open Font License 1.1, `crates/tympan-text/tests/fonts/DMSans-OFL.txt` |
| Noto Sans Math, a subset made with fontTools' `pyftsubset`; compiled into the binary | `kits/tympan/fonts/NotoSansMath-subset.ttf` | SIL Open Font License 1.1, `kits/tympan/fonts/NotoSansMath-OFL.txt` |
| Inter, variable font file (`Inter[opsz,wght].ttf`), unmodified; compiled into the binary | `kits/tympan/fonts/Inter-Variable.ttf` | SIL Open Font License 1.1, `kits/tympan/fonts/Inter-OFL.txt` |
| Inter Italic, variable font file (`Inter-Italic[opsz,wght].ttf`), unmodified; compiled into the binary | `kits/tympan/fonts/Inter-Italic-Variable.ttf` | SIL Open Font License 1.1, `kits/tympan/fonts/Inter-OFL.txt` |
| JetBrains Mono, variable font file (`JetBrainsMono[wght].ttf`), unmodified; compiled into the binary | `kits/tympan/fonts/JetBrainsMono-Variable.ttf` | SIL Open Font License 1.1, `kits/tympan/fonts/JetBrainsMono-OFL.txt` |
| Arimo, variable font file (`Arimo[wght].ttf`), unmodified, from google/fonts at `d7b3b07`; in the repository only, not in the binary | `kits/arimo/fonts/Arimo-Variable.ttf` | SIL Open Font License 1.1, `kits/arimo/fonts/Arimo-OFL.txt` |
| musl's copyright notice; musl is linked into the released static binary | `licenses/musl-COPYRIGHT` | MIT, `licenses/musl-COPYRIGHT` |
| `dlmalloc`, the Rust port of Doug Lea's public-domain allocator; linked into the released static binary | `licenses/dlmalloc-LICENSE-MIT` | MIT or Apache-2.0, taken under MIT, `licenses/dlmalloc-LICENSE-MIT` |

The release archive carries in `licenses/` this file's font licences, musl's notice, the Rust
standard library's notices and the licence files of every third-party crate linked into the
binary (`scripts/release.py` collects them).

The font files are those of the [google/fonts](https://github.com/google/fonts) repository at
commit `d50d12f162efc7bde4ce60f64b03949c56c9f317` (`ofl/inter`, `ofl/jetbrainsmono`), renamed.
Their SHA-256 digests are in `kits/tympan/kit.toml` and a test checks them:

```text
29160a80ff49ddcab2c97711247e08b1fab27a484a329ce8b813d820dc559031  kits/tympan/fonts/Inter-Variable.ttf
acd98e64795781b2058f07b18475e0ecee2a0fe2b42a49e2f9e37d0d6bf66ce6  kits/tympan/fonts/Inter-Italic-Variable.ttf
48715a42ec242c21e9f02692891e147d022299a52e48d5e413e1a942193ffeda  kits/tympan/fonts/JetBrainsMono-Variable.ttf
```

The Noto Sans Math subset is `ofl/notosansmath/NotoSansMath-Regular.ttf` of the same repository at
commit `823468bd7825152bce2b8fd2cf740432ad2fce8d`, cut with fontTools 4.69.1:

```text
pyftsubset NotoSansMath-Regular.ttf --layout-features=ssty,dtls --no-hinting --desubroutinize \
  --drop-tables+=GPOS,GDEF --unicodes=0020-007E,00A0-00FF,0300-036F,0391-03F6,2010-2027,\
2032-2037,20D0-20F0,2102-214B,2190-21FF,2200-22FF,2308-230B,2320-2321,2329-232A,239B-23B7,27E8-27FF,\
2A00-2A06,1D400-1D7FF
3f495fe933c06786e4d5f6d86b8ee70b6753a68ee3b9d87528726de0f6e2c47d  NotoSansMath-Regular.ttf
7026fb4a7b277bb1694b151ffec3c3c574c03ce88b628d7ece78d6ff7809c3e6  NotoSansMath-subset.ttf
```

The OKLab conversion in `crates/tympan-kit/src/color.rs` uses the matrices Björn Ottosson
published in "A perceptual color space for image processing" (2020), which he placed in the
public domain.

The symbols in `kits/tympan/symbols/` were drawn for Tympan and are not taken from any icon set.
They are under the repository's licence (`LICENSE`).
