//! Pictures without their paper: laid over the theme's paper they are the opaque ones, and
//! nothing but a box, or words on a solid, is painted in the paper's colour. On another ground
//! such paint shows as a patch: it has to be a parting ([`tympan_model::drawing::Op::parts`]).

use std::io::Cursor;

use crate::support::overlap::Subject;
use crate::support::{parallel, passing, root};
use tympan_engine::{Bare, DataFiles, Options, Outcome, Want, run_with};
use tympan_export::{png_bare, size, snapped, snapped_scene};
use tympan_kernel::{Rect, Role};
use tympan_kit::Builtin;
use tympan_model::drawing::{Drawing, OpKind};
use tympan_model::kit::Rgb8;
use tympan_text::Fonts;

const PIXEL: i32 = 1024;

/// The most a channel may differ: rounding, and in the soft edges of light type on a dark paper
/// one alpha for three channels.
const MOST: [(&str, u8); 2] = [("light", 3), ("dark", 12)];

/// Paint this faint may leave a pixel as the paper is.
const FAINT: u8 = 8;

/// A line that paper parts from the layers of a stack, and runs on past them.
const LEVEL: &str = r#"
[figure]
alt = "Tools lent a month: hand tools stay level, power tools rise past the shelf's 90 in May."
[chart.lent]
kind = "area"
stack = true
x = "month"
series = [
  { column = "hand", label = "Hand tools", color = "blue" },
  { column = "power", label = "Power tools", color = "orange" },
]
lines = [{ y = 90, label = "Shelf space, {y}", color = "red" }]
[chart.lent.data]
month = [1, 2, 3, 4, 5, 6]
hand = [30, 34, 31, 36, 33, 38]
power = [20, 26, 40, 52, 66, 70]
"#;

/// The data files of the showcase.
struct Showcase;

impl DataFiles for Showcase {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        std::fs::read(root().join("gallery/showcase").join(path)).ok()
    }
}

/// The corpus, the showcase and the level over a stack.
fn figures() -> Vec<(String, Vec<u8>)> {
    let mut all = passing();
    let showcase = std::fs::read_dir(root().join("gallery/showcase")).expect("the showcase");
    let mut more: Vec<(String, Vec<u8>)> = showcase
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "toml"))
        .map(|path| {
            let source = std::fs::read(&path).expect("a figure");
            (path.file_name().unwrap().to_string_lossy().into(), source)
        })
        .collect();
    more.sort();
    all.extend(more);
    all.push(("a level over a stack".to_owned(), LEVEL.into()));
    all
}

fn subject(source: &[u8]) -> Subject {
    Subject::reading(source, &Builtin, &Showcase).expect("placed")
}

fn drawn(source: &[u8], theme: &str, want: Want) -> Outcome {
    let options = Options {
        theme,
        want,
        geometry: false,
    };
    run_with("figure.toml", source, None, &Showcase, &options)
}

/// The pixels of a PNG, with an alpha of 255 where it has none.
fn pixels(bytes: &[u8]) -> (usize, Vec<[u8; 4]>) {
    let mut reader = png::Decoder::new(Cursor::new(bytes))
        .read_info()
        .expect("a PNG");
    let mut data = vec![0; reader.output_buffer_size().expect("a size")];
    let info = reader.next_frame(&mut data).expect("a frame");
    let all = match info.color_type {
        png::ColorType::Rgba => data.as_chunks::<4>().0.to_vec(),
        png::ColorType::Rgb => {
            let (rgb, _) = data.as_chunks::<3>();
            rgb.iter().map(|&[r, g, b]| [r, g, b, 255]).collect()
        }
        other => panic!("{other:?}"),
    };
    (info.width as usize, all)
}

/// How far a picture is from the opaque one once it is laid over the paper, as a viewer does.
fn furthest(bare: &[[u8; 4]], opaque: &[[u8; 4]], paper: [u8; 3]) -> u8 {
    let mut most = 0;
    for (over, whole) in bare.iter().zip(opaque) {
        let alpha = u32::from(over[3]);
        for channel in 0..3 {
            let mixed =
                u32::from(over[channel]) * alpha + u32::from(paper[channel]) * (255 - alpha);
            let seen = u8::try_from((mixed + 127) / 255).expect("a byte");
            most = most.max(seen.abs_diff(whole[channel]));
        }
    }
    most
}

/// The pixels painted in the paper's colour outside a filled box and outside words of that colour, which
/// stand on a solid. What a chart or a sequence stands on is no box: it is the canvas.
fn patches(
    subject: &Subject,
    on_grid: &Drawing,
    bare: &[[u8; 4]],
    wide: usize,
) -> Vec<(usize, usize)> {
    let paper = on_grid.background;
    let drawing = subject.placed.drawing();
    let scene = snapped_scene(
        subject.placed.scene(),
        drawing,
        on_grid,
        on_grid.width / PIXEL,
    )
    .expect("snaps");
    let on_canvas = subject.figure.charts().standalone().is_some()
        || subject.figure.timeline().is_some()
        || subject.figure.sequence().is_some();
    // One with an inside: the frame of a group in a sequence is only its line.
    let filled = |n: usize, whole: Rect| {
        on_grid.ops.iter().any(|op| match &op.kind {
            OpKind::Rect { rect, fill, .. } => op.item == n && *rect == whole && fill.is_some(),
            OpKind::Outline { .. } => op.item == n,
            _ => false,
        })
    };
    let boxes = scene
        .items
        .iter()
        .enumerate()
        .filter(|(n, item)| item.role == Role::Box && !(on_canvas && *n == 0))
        .filter(|(n, item)| filled(*n, item.rect))
        .map(|(_, item)| item.rect);
    let words = on_grid.ops.iter().filter_map(|op| match &op.kind {
        OpKind::Glyphs { color, .. } if *color == paper => Some(scene.items[op.item].rect),
        _ => None,
    });
    let allowed: Vec<[usize; 4]> = boxes
        .chain(words)
        .map(|r| {
            let at = |v: i32| usize::try_from(v.max(0) / PIXEL).expect("on the canvas");
            [
                at(r.x0),
                at(r.y0),
                at(r.x1 + PIXEL - 1),
                at(r.y1 + PIXEL - 1),
            ]
        })
        .collect();
    let mut found = Vec::new();
    for (n, &[r, g, b, a]) in bare.iter().enumerate() {
        if a <= FAINT || [r, g, b] != [paper.r, paper.g, paper.b] {
            continue;
        }
        let (x, y) = (n % wide, n / wide);
        if !allowed
            .iter()
            .any(|&[x0, y0, x1, y1]| x0 <= x && x < x1 && y0 <= y && y < y1)
        {
            found.push((x, y));
        }
    }
    found
}

/// The drawing on the grid of its natural size.
fn on_grid(subject: &Subject) -> Drawing {
    let drawing = subject.placed.drawing();
    let natural = u64::try_from((drawing.width + PIXEL / 2) / PIXEL).expect("a width");
    let (across, _) = size(drawing.width, drawing.height, natural).expect("a size");
    snapped(
        drawing,
        drawing.width,
        i32::try_from(across).expect("a width"),
    )
    .expect("snaps")
}

fn fonts(subject: &Subject) -> Fonts {
    let math = subject
        .kit
        .typography
        .math
        .filter(|_| subject.figure.settings.math);
    Fonts::new(&subject.kit.typography.fonts).with_math(math)
}

fn channels(c: Rgb8) -> [u8; 3] {
    [c.r, c.g, c.b]
}

#[test]
fn over_its_paper_a_picture_is_the_opaque_one_and_no_patch_of_paper_is_in_it() {
    let figures = figures();
    let png = Want::Png {
        width: None,
        scale: tympan_engine::Scale::ONE,
        upscale: false,
    };
    let bare = Want::Bare(Bare::Png {
        width: None,
        scale: tympan_engine::Scale::ONE,
        upscale: false,
    });
    let looked = parallel(figures.len(), |n| {
        let (name, source) = &figures[n];
        let subject = subject(source);
        let grid = on_grid(&subject);
        let mut faults = Vec::new();
        let mut furthest_of = [0; 2];
        for (at, (theme, most)) in MOST.into_iter().enumerate() {
            let (whole, without) = (drawn(source, theme, png), drawn(source, theme, bare));
            assert_eq!(whole.report, without.report, "{name}: one check for both");
            let paper = without.left_out.expect("it is said").theme_paper;
            let mut grid = grid.clone();
            grid.background = {
                let part = |n: usize| u8::from_str_radix(&paper[n..n + 2], 16).expect("hex");
                Rgb8 {
                    r: part(1),
                    g: part(3),
                    b: part(5),
                }
            };
            // The layout is the same in every theme; the colours of paper follow it.
            let light = subject.placed.drawing().background;
            for op in &mut grid.ops {
                if let OpKind::Glyphs { color, .. } = &mut op.kind
                    && *color == light
                {
                    *color = grid.background;
                }
            }
            let (wide, opaque) = pixels(&whole.artifact.expect("a PNG"));
            let (_, clear) = pixels(&without.artifact.expect("a PNG"));
            let off = furthest(&clear, &opaque, channels(grid.background));
            furthest_of[at] = off;
            if off > most {
                faults.push(format!("{name} {theme}: {off} from the opaque picture"));
            }
            let found = patches(&subject, &grid, &clear, wide);
            if let Some(first) = found.first() {
                faults.push(format!(
                    "{name} {theme}: {} pixels of paper on the bare canvas, the first at {first:?}",
                    found.len()
                ));
            }
        }
        // A mask only where something is parted.
        let file = drawn(source, "light", Want::Bare(Bare::Svg)).artifact;
        let text = String::from_utf8(file.expect("an SVG")).expect("UTF-8");
        let parts = subject.placed.drawing().ops.iter().any(|op| op.parts);
        if text.contains("<mask") && !parts {
            faults.push(format!("{name}: a mask that parts nothing"));
        }
        (faults, furthest_of, parts)
    });
    let faults: Vec<&String> = looked.iter().flat_map(|l| &l.0).collect();
    let furthest = |at: usize| looked.iter().map(|l| l.1[at]).max();
    let parted = looked.iter().filter(|l| l.2).count();
    println!(
        "{} figures, {parted} with partings; furthest {:?} light, {:?} dark",
        looked.len(),
        furthest(0),
        furthest(1)
    );
    assert!(faults.is_empty(), "{faults:#?}");
    assert!(parted > 2, "only {parted} figures part anything");
}

/// The search above sees a patch: the same figures, with what parts painted as paper.
#[test]
fn a_parting_that_is_painted_is_found() {
    let mut found = 0;
    for (name, source) in figures() {
        let subject = subject(&source);
        let mut grid = on_grid(&subject);
        if !grid.ops.iter().any(|op| op.parts) {
            continue;
        }
        for op in &mut grid.ops {
            op.parts = false;
        }
        let file = png_bare(&grid, &fonts(&subject), None).expect("a PNG");
        let (wide, clear) = pixels(&file);
        assert!(
            !patches(&subject, &grid, &clear, wide).is_empty(),
            "{name}: its patches are not seen"
        );
        found += 1;
    }
    assert!(found > 2, "no figure parts anything");
}
