//! Reading the pixels of a label back from a PNG the engine wrote.

use tympan_engine::{Options, Outcome, Want, run};

/// `source` drawn as a PNG.
pub fn made(source: &str, theme: &str, width: Option<u32>, scale: u32) -> Outcome {
    let options = Options {
        theme,
        want: Want::Png {
            width,
            scale: tympan_engine::Scale::parse(&scale.to_string()).expect("a scale"),
            upscale: true,
        },
        geometry: true,
    };
    run("f.toml", source.as_bytes(), None, &options)
}

pub struct Image {
    pub width: usize,
    data: Vec<u8>,
}

impl Image {
    pub fn of(outcome: &Outcome) -> Image {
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

    pub fn at(&self, x: usize, y: usize) -> [f64; 3] {
        let at = (y * self.width + x) * 3;
        [self.data[at], self.data[at + 1], self.data[at + 2]].map(f64::from)
    }
}

fn report(outcome: &Outcome) -> serde_json::Value {
    serde_json::from_slice(&tympan_engine::report::encode(&outcome.report)).unwrap()
}

/// The width of the figure in units.
pub fn canvas(outcome: &Outcome) -> f64 {
    report(outcome)["canvas"]["width"].as_f64().unwrap()
}

/// The pixels that hold a label, a pixel more each way: `(x0, y0, x1, y1)`.
pub fn region(outcome: &Outcome, image: &Image, id: &str) -> (usize, usize, usize, usize) {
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

/// How far a pixel is from the ground towards the text's colour, from 0 to 1.
pub fn share(pixel: [f64; 3], ground: [f64; 3], text: [f64; 3]) -> f64 {
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let minus = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let way = minus(text, ground);
    (dot(minus(pixel, ground), way) / dot(way, way)).clamp(0.0, 1.0)
}

/// The ground of a region, its first pixel, and the colour in it furthest from that.
pub fn colours(
    image: &Image,
    (x0, y0, x1, y1): (usize, usize, usize, usize),
) -> ([f64; 3], [f64; 3]) {
    let ground = image.at(x0, y0);
    let far = |p: [f64; 3]| (0..3).map(|n| (p[n] - ground[n]).abs()).sum::<f64>();
    let text = (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| (x, y)))
        .map(|(x, y)| image.at(x, y))
        .max_by(|a, b| far(*a).total_cmp(&far(*b)))
        .unwrap();
    (ground, text)
}
