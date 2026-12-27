//! Fitted heights: the lines of a cut are those of its outlines, only small letters take the
//! lowercase line, and the ink of a run holds every point of its fitted outlines.

use std::collections::BTreeMap;

use skrifa::{FontRef, MetadataProvider};
use tympan_model::geom::PathCommand;
use tympan_model::kit::{FontData, FontId, TextStyle};
use tympan_model::text::{Heights, Lines, Outlines, Run, fit};
use tympan_text::Fonts;

const SANS: &[u8] = include_bytes!("../../../kits/tympan/fonts/DMSans-Variable.ttf");
const GROTESK: &[u8] = include_bytes!("../../../kits/tympan/fonts/SpaceGrotesk-Variable.ttf");
const FACES: [(FontId, &[u8]); 2] = [(FontId(0), SANS), (FontId(1), GROTESK)];

fn fonts() -> Fonts {
    let data = FACES.map(|(id, bytes)| FontData {
        id,
        bytes: bytes.to_vec(),
    });
    Fonts::new(&data)
}

/// `size` in sub-units.
fn style(font: FontId, size: i32, weight: u16) -> TextStyle {
    TextStyle {
        font,
        size,
        weight,
        optical_size: None,
        tracking: 0,
        features: Vec::new(),
        line_height: size,
        uppercase: false,
        wrap_width: None,
        fallbacks: Vec::new(),
        mono: None,
        italic: None,
    }
}

fn run(fonts: &Fonts, text: &str, font: FontId, size: i32, weight: u16) -> Run {
    fonts.run(text, &style(font, size, weight)).expect("set")
}

/// The heights of the points of each glyph of a run, over its baseline.
fn heights(fonts: &Fonts, run: &Run) -> Vec<Vec<i32>> {
    let of = |glyph: &tympan_model::text::Glyph| {
        let outline = fonts.outline(run.instance, glyph.id).expect("an outline");
        let mut all = Vec::new();
        for command in outline.commands {
            match command {
                PathCommand::MoveTo(p) | PathCommand::LineTo(p) => all.push(p.y + glyph.y),
                PathCommand::QuadTo(a, p) => all.extend([a.y + glyph.y, p.y + glyph.y]),
                PathCommand::CubicTo(a, b, p) => {
                    all.extend([a.y + glyph.y, b.y + glyph.y, p.y + glyph.y]);
                }
                PathCommand::Close => {}
            }
        }
        all
    };
    run.glyphs.iter().map(of).collect()
}

#[test]
fn the_lines_are_those_of_the_cut_in_use() {
    let fonts = fonts();
    let lines = |font, size: i32, weight| {
        let run = run(&fonts, "a", FontId(font), size * 1024, weight);
        run.heights.expect("lines").lines
    };
    let (cap, over) = (700, 12);
    assert_eq!(lines(0, 14, 500), Lines { x: 504, cap, over });
    // The lowercase is higher in a cut for small sizes.
    assert_eq!(lines(0, 12, 500).x, 513);
    for weight in [400, 500, 700] {
        let Lines { x, cap, over } = lines(1, 14, weight);
        assert!((489..=496).contains(&x), "{x}");
        assert_eq!((cap, over), (700, 14));
    }
}

#[test]
fn small_letters_take_the_lowercase_line_and_nothing_else_does() {
    let fonts = fonts();
    for (font, _) in FACES {
        for (size, weight) in [(12, 600), (14, 500), (17, 600), (28, 700)] {
            let taking = |text: &str| -> String {
                let run = run(&fonts, text, font, size * 1024, weight);
                assert_eq!(run.glyphs.len(), text.len());
                let taking = run.glyphs.iter().filter(|g| g.takes.x);
                taking
                    .filter_map(|g| text[g.cluster..].chars().next())
                    .collect()
            };
            assert_eq!(
                taking("a b c d e g h i j k l m n o p q r s t u v w x y z f"),
                "abcdeghijkmnopqrstuvwxyzf",
                "{size} {weight}"
            );
            let rest = "ABCDEFGHIJKLMNOPQRSTUVWXYZ 0123456789 ()[]&?!%$#@*+=<>-/.,";
            assert_eq!(taking(rest), "", "{size} {weight}");
            assert_eq!(taking("::;"), "::;", "{size} {weight}");
        }
    }
}

#[test]
fn an_accent_takes_the_lines_of_its_letter() {
    let fonts = fonts();
    for (font, _) in FACES {
        let run = run(&fonts, "x\u{301}X\u{301}", font, 17 * 1024, 500);
        let mut lines: BTreeMap<usize, Vec<bool>> = BTreeMap::new();
        for glyph in &run.glyphs {
            lines.entry(glyph.cluster).or_default().push(glyph.takes.x);
        }
        let lines: Vec<Vec<bool>> = lines.into_values().collect();
        assert_eq!(lines, [vec![true, true], vec![false, false]]);
    }
}

/// Every character of both faces, at sizes from under what is fitted to a large title's, as
/// written in an SVG and as painted in a raster: no point of the painted outline is outside the
/// ink the kernel is told of, and at one size at least the ink is not the unfitted.
#[test]
fn the_ink_holds_every_fitted_point_of_every_glyph() {
    let fonts = fonts();
    let (mut looked, mut fitted, mut differ) = (0, 0, 0);
    for (font, bytes) in FACES {
        let characters: Vec<char> = FontRef::new(bytes)
            .expect("a font")
            .charmap()
            .mappings()
            .filter_map(|(c, _)| char::from_u32(c))
            .collect();
        for c in characters {
            let Ok(made) = fonts.run(&c.to_string(), &style(font, 14 * 1024, 500)) else {
                continue;
            };
            let points = heights(&fonts, &made);
            // Sizes in pixels, some of them no whole number of 1024ths of one.
            for size in [5 * 1024, 7851, 9114, 14 * 1024, 17_409, 28 * 1024, 60_001] {
                for level in [false, true] {
                    let mut run = made.clone();
                    run.size = size;
                    run.heights = run.heights.map(|h| Heights { level, ..h });
                    // The unfitted ink at this size, rounded outward.
                    let scaled = |v: i32| {
                        let v = i64::from(v) * i64::from(size);
                        i32::try_from(v.div_euclid(14 * 1024)).expect("small")
                    };
                    run.unfitted.y0 = scaled(run.unfitted.y0);
                    run.unfitted.y1 = -scaled(-run.unfitted.y1);
                    let ink = run.painted();
                    looked += 1;
                    let Some(on) = run.fit() else {
                        assert_eq!(ink, run.unfitted);
                        continue;
                    };
                    fitted += 1;
                    differ += usize::from(ink != run.unfitted);
                    for (glyph, heights) in run.glyphs.iter().zip(&points) {
                        for &height in heights {
                            let y = -fit(height, &on, glyph.takes);
                            assert!(
                                ink.y0 <= y && y <= ink.y1,
                                "{c:?} at {size}: {y} outside {ink:?}"
                            );
                        }
                    }
                }
            }
        }
    }
    assert!(looked > 5000 && fitted > looked / 2 && differ > fitted / 2);
}

#[test]
fn type_whose_capitals_are_under_four_pixels_is_not_fitted() {
    let fonts = fonts();
    // Capitals are 0.7 of the em: 4 pixels of them are 5.714 of em.
    let under = run(&fonts, "Hx", FontId(0), 5851, 500);
    let over = run(&fonts, "Hx", FontId(0), 5852, 500);
    assert!(under.fit().is_none() && over.fit().is_some());
    assert_eq!(under.painted(), under.unfitted);
    assert!(
        under.ink.x0 <= under.unfitted.x0
            && under.ink.y0 <= under.unfitted.y0
            && under.ink.x1 >= under.unfitted.x1
            && under.ink.y1 >= under.unfitted.y1
    );
}

/// The flat tops of small letters, in every face and at every size, end on a whole pixel, or
/// within the unit or two of the font by which they differ from `x`.
#[test]
fn flat_tops_are_drawn_on_a_pixel_edge() {
    let fonts = fonts();
    for (font, _) in FACES {
        for (size, weight) in [(12, 600), (14, 500), (17, 600), (26, 700)] {
            let run = run(&fonts, "xzvwu\u{131}", font, size * 1024, weight);
            let points = heights(&fonts, &run);
            for tenths in [7, 10, 12, 15, 20, 30] {
                let mut run = run.clone();
                run.size = size * 1024 * tenths / 10;
                run.heights = run.heights.map(|h| Heights { level: true, ..h });
                let on = run.fit().expect("fitted");
                for (glyph, points) in run.glyphs.iter().zip(&points) {
                    let top = *points.iter().max().expect("points");
                    let y = fit(top, &on, glyph.takes);
                    let off = (y - (y + 512).div_euclid(1024) * 1024).abs();
                    let unit = run.size.div_euclid(i32::from(run.upem)) + 1;
                    assert!(off <= 3 * unit, "{font:?} {size}: {top} at {y}");
                }
            }
        }
    }
}
