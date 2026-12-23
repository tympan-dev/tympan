//! Light text on a dark ground ([type RFC, "Light text"]): it carries the weight of its outline
//! at the sizes a figure is designed at, and its letters stay apart there and when the figure
//! is shown small.
//!
//! [type RFC, "Light text"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-type-on-the-grid.md#light-text

use tympan_engine::{Options, Outcome, Want, run};

const FERRY: &str = include_str!("../../../gallery/tympan/10-ferry-terminal.toml");

/// "vehicle sizes", an edge label of 14 units.
const LABEL: &str = "edge[7].label";

/// The em of an edge label in units, and the height of its lowercase as a share of the em.
const EM: f64 = 14.0;
const LOWERCASE: f64 = 0.504;

fn made(theme: &str, width: Option<u32>, scale: u32) -> Outcome {
    let options = Options {
        theme,
        want: Want::Png { width, scale },
        geometry: true,
    };
    run("f.toml", FERRY.as_bytes(), None, &options)
}

struct Image {
    width: usize,
    data: Vec<u8>,
}

impl Image {
    fn of(outcome: &Outcome) -> Image {
        let bytes = outcome.artifact.as_deref().expect("a PNG");
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .unwrap();
        let mut data = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut data).unwrap();
        Image {
            width: info.width as usize,
            data,
        }
    }

    fn at(&self, x: usize, y: usize) -> [f64; 3] {
        let at = (y * self.width + x) * 3;
        [self.data[at], self.data[at + 1], self.data[at + 2]].map(f64::from)
    }
}

fn report(outcome: &Outcome) -> serde_json::Value {
    serde_json::from_slice(&tympan_engine::report::encode(&outcome.report)).unwrap()
}

/// The width of the figure in units.
fn canvas(outcome: &Outcome) -> f64 {
    report(outcome)["canvas"]["width"].as_f64().unwrap()
}

/// The pixels that hold a label, a pixel more each way: `(x0, y0, x1, y1)`.
fn region(outcome: &Outcome, image: &Image, id: &str) -> (usize, usize, usize, usize) {
    let report = report(outcome);
    let per_unit = image.width as f64 / canvas(outcome);
    let item = report["geometry"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == id)
        .expect("the label");
    let side = |key: &str| item["rect"][key].as_f64().unwrap();
    let low = |v: f64| (v * per_unit).floor() as usize - 1;
    let high = |v: f64| (v * per_unit).ceil() as usize + 1;
    (
        low(side("x")),
        low(side("y")),
        high(side("x") + side("width")),
        high(side("y") + side("height")),
    )
}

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

/// How far a pixel is from the ground towards the text's colour, from 0 to 1.
fn share(pixel: [f64; 3], ground: [f64; 3], text: [f64; 3]) -> f64 {
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let minus = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let way = minus(text, ground);
    (dot(minus(pixel, ground), way) / dot(way, way)).clamp(0.0, 1.0)
}

/// The ground of a region, its first pixel, and the colour in it furthest from that.
fn colours(image: &Image, (x0, y0, x1, y1): (usize, usize, usize, usize)) -> ([f64; 3], [f64; 3]) {
    let ground = image.at(x0, y0);
    let far = |p: [f64; 3]| (0..3).map(|n| (p[n] - ground[n]).abs()).sum::<f64>();
    let text = (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| (x, y)))
        .map(|(x, y)| image.at(x, y))
        .max_by(|a, b| far(*a).total_cmp(&far(*b)))
        .unwrap();
    (ground, text)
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
    let (pale, dark) = (made("light", None, 1), made("dark", None, 1));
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
        let outcome = made(theme, width, 1);
        let image = Image::of(&outcome);
        let em = EM * image.width as f64 / canvas(&outcome);
        apart(&image, region(&outcome, &image, LABEL), em)
    };
    // At 830 pixels the label is 8.9 pixels of em and the gaps between its letters are under a
    // pixel. Mixed as light they would fill; it is mixed as small type is, and at its own size,
    // as light. Either way its letters are nearly as far apart as the same letters on light,
    // at the same place: within 0.05, where 0.03 is measured for small type.
    for width in [Some(830), None] {
        let (on_light, on_dark) = (apart_at("light", width), apart_at("dark", width));
        assert!(
            on_dark >= on_light - 0.05,
            "{width:?}: {on_dark:.3} against {on_light:.3}"
        );
    }
}
