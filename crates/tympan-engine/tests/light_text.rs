//! Light text on a dark ground ([type RFC, "Light text"]): it carries the weight of its outline
//! at the sizes a figure is designed at, and its letters stay apart there and when the figure
//! is shown small.
//!
//! [type RFC, "Light text"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-type-on-the-grid.md#light-text

mod picture_support;

use picture_support::{Image, canvas, colours, made, region, share};

const FERRY: &str = include_str!("../../../gallery/tympan/10-ferry-terminal.toml");

/// "Timetable", a box label of 14 units.
const LABEL: &str = "timetable.label";

/// The em of a box label in units, and the height of its lowercase as a share of the em (Inter).
const EM: f64 = 14.0;
const LOWERCASE: f64 = 0.545;

/// The light of an sRGB value, from 0 to 1.
fn light(value: f64) -> f64 {
    let c = value / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        // To the power 2.4: the twelfth power of the fifth root, which Newton's steps find
        // with whole powers alone, the same on every machine.
        let base = (c + 0.055) / 1.055;
        let mut root = 1.0_f64;
        for _ in 0..40 {
            root -= (root.powi(5) - base) / (5.0 * root.powi(4));
        }
        root.powi(12)
    }
}

/// How much light a label adds to its ground or takes from it, in pixels of its full colour.
fn weight(image: &Image, region: (usize, usize, usize, usize)) -> f64 {
    let (ground, text) = colours(image, region);
    let (x0, y0, x1, y1) = region;
    (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| (x, y)))
        .map(|(x, y)| {
            share(
                image.at(x, y).map(light),
                ground.map(light),
                text.map(light),
            )
        })
        .sum()
}

/// How far apart the letters of a label stay: over the rows of its lowercase, the columns that
/// hold stems against those that hold the gaps between letters. 1 is clean gaps, 0 a bar.
fn apart(image: &Image, region: (usize, usize, usize, usize), em: f64) -> f64 {
    let (ground, text) = colours(image, region);
    let (x0, y0, x1, y1) = region;
    let at = |x, y| share(image.at(x, y), ground, text);
    // The label has no descender: its lowest row of ink stands on the baseline.
    let last = (y0..y1)
        .rev()
        .find(|&y| (x0..x1).any(|x| at(x, y) > 0.25))
        .unwrap();
    let rows = (em * LOWERCASE).round() as usize;
    let mut columns: Vec<f64> = (x0..x1)
        .map(|x| (0..rows).map(|n| at(x, last - n)).sum::<f64>() / rows as f64)
        .filter(|&mean| mean > 0.02)
        .collect();
    columns.sort_by(f64::total_cmp);
    let centile = |share: f64| {
        let place = share * (columns.len() - 1) as f64;
        let (below, part) = (place.floor() as usize, place.fract());
        columns[below] + (columns[(below + 1).min(columns.len() - 1)] - columns[below]) * part
    };
    (centile(0.9) - centile(0.1)) / centile(0.9)
}

#[test]
fn a_label_of_fourteen_pixels_keeps_its_weight_on_a_dark_ground() {
    let (pale, dark) = (made(FERRY, "light", None, 1), made(FERRY, "dark", None, 1));
    let (pale_image, dark_image) = (Image::of(&pale), Image::of(&dark));
    let on_light = weight(&pale_image, region(&pale, &pale_image, LABEL));
    let on_dark = weight(&dark_image, region(&dark, &dark_image, LABEL));
    // Mixed on the sRGB values it carries 0.67 of it, and 0.74 with the raise of small type.
    assert!(
        on_dark >= 0.85 * on_light,
        "{on_dark:.1} against {on_light:.1}"
    );
    // Not more than its outline covers either: dark text on light is the heavier of the two.
    assert!(on_dark < on_light);
}

#[test]
fn the_letters_of_a_label_stay_apart_on_a_dark_ground() {
    let apart_at = |theme: &str, width: Option<u32>| {
        let outcome = made(FERRY, theme, width, 1);
        let image = Image::of(&outcome);
        let em = EM * image.width as f64 / canvas(&outcome);
        apart(&image, region(&outcome, &image, LABEL), em)
    };
    // At 690 pixels the label is 8.9 pixels of em (canvas 1086 under Kit v2.1) and the gaps
    // between its letters are under a pixel. Mixed as light they would fill; it is mixed as
    // small type is, and at its own size, as light. Either way its letters are nearly as far
    // apart as the same letters on light, at the same place: within 0.05, where 0.03 is measured
    // for small type.
    for width in [Some(690), None] {
        let (on_light, on_dark) = (apart_at("light", width), apart_at("dark", width));
        assert!(
            on_dark >= on_light - 0.05,
            "{width:?}: {on_dark:.3} against {on_light:.3}"
        );
    }
}
