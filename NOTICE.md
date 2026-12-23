# Notices

Third-party material in this repository, with its licence. Add a line here in the same change
that adds the material.

| Material | Where | Licence |
|---|---|---|
| Space Grotesk glyph outlines (the wordmark; titles in the design study) | `assets/tympan-logo*.svg`, `docs/studies/*.svg` | SIL Open Font License 1.1, `assets/SpaceGrotesk-OFL.txt` |
| DM Sans glyph outlines (labels in the design study) | `docs/studies/*.svg` | SIL Open Font License 1.1, `assets/DMSans-OFL.txt` |
| DM Sans and Space Grotesk, as glyph outlines and as font subsets embedded by D2 | `gallery/baseline/` | SIL Open Font License 1.1, `assets/DMSans-OFL.txt`, `assets/SpaceGrotesk-OFL.txt` |
| DM Sans variable font file (test fixture, not shipped) | `crates/tympan-text/tests/fonts/DMSans-Variable.ttf` | SIL Open Font License 1.1, `crates/tympan-text/tests/fonts/DMSans-OFL.txt` |
| Noto Sans Math, a subset made with fontTools' `pyftsubset` (test fixture, not shipped) | `crates/tympan-text/tests/fonts/NotoSansMath-subset.ttf` | SIL Open Font License 1.1, `crates/tympan-text/tests/fonts/NotoSansMath-OFL.txt` |
| DM Sans, variable font file (`DMSans[opsz,wght].ttf`), unmodified; compiled into the binary | `kits/tympan/fonts/DMSans-Variable.ttf` | SIL Open Font License 1.1, `kits/tympan/fonts/DMSans-OFL.txt` |
| Space Grotesk, variable font file (`SpaceGrotesk[wght].ttf`), unmodified; compiled into the binary | `kits/tympan/fonts/SpaceGrotesk-Variable.ttf` | SIL Open Font License 1.1, `kits/tympan/fonts/SpaceGrotesk-OFL.txt` |

The font files are those of the [google/fonts](https://github.com/google/fonts) repository at
commit `ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9` (`ofl/dmsans`, `ofl/spacegrotesk`), renamed.
Their SHA-256 digests are in `kits/tympan/kit.toml` and a test checks them:

```text
8cd08d97e89c24d0aa92edd2f0f4c8ee6195eee9b7c9f154865a58b02f0c1c0d  kits/tympan/fonts/DMSans-Variable.ttf
acad6de1fc93436f5c0f1f4137751ef04f1aea3063e7036535970ffcfbd79f72  kits/tympan/fonts/SpaceGrotesk-Variable.ttf
```

The OKLab conversion in `crates/tympan-kit/src/color.rs` uses the matrices Björn Ottosson
published in "A perceptual color space for image processing" (2020), which he placed in the
public domain.

The symbols in `kits/tympan/symbols/` were drawn for Tympan and are not taken from any icon set.
They are under the repository's licence (`LICENSE`).
