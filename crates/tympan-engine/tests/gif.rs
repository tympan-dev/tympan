//! The animated GIF of whole figures: the first frame, what a frame may paint, exact colours,
//! order, size and determinism.

use tympan_engine::{DataFiles, Options, Outcome, Want, run, run_frames};
use tympan_model::scale::Scale;

/// The figures here have their data in them.
struct Alone;

impl DataFiles for Alone {
    fn read(&self, _path: &str) -> Option<Vec<u8>> {
        None
    }
}

const PIPELINE: &str = include_str!("../../../examples/pipeline.toml");

fn made(source: &str, want: Want) -> Outcome {
    let options = Options {
        theme: "",
        want,
        geometry: false,
    };
    run("f.toml", source.as_bytes(), None, &options)
}

fn animation(source: &str, width: u32) -> Vec<u8> {
    let want = Want::Gif {
        width: Some(width),
        scale: Scale::ONE,
        upscale: true,
    };
    made(source, want).artifact.unwrap()
}

type Image = Vec<[u8; 3]>;

/// Every frame as it is seen, with its delay.
fn frames(bytes: &[u8]) -> (usize, Vec<(Image, u16)>) {
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = options.read_info(bytes).unwrap();
    let width = usize::from(decoder.width());
    let mut screen: Image = vec![[0; 3]; width * usize::from(decoder.height())];
    let mut seen = Vec::new();
    while let Some(frame) = decoder.read_next_frame().unwrap() {
        let across = usize::from(frame.width);
        for (n, p) in frame.buffer.as_chunks::<4>().0.iter().enumerate() {
            if p[3] != 0 {
                let x = usize::from(frame.left) + n % across;
                let y = usize::from(frame.top) + n / across;
                screen[y * width + x] = [p[0], p[1], p[2]];
            }
        }
        seen.push((screen.clone(), frame.delay));
    }
    (width, seen)
}

fn still(source: &str, width: u32) -> Image {
    let want = Want::Png {
        width: Some(width),
        scale: Scale::ONE,
        upscale: true,
    };
    let bytes = made(source, want).artifact.unwrap();
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .unwrap();
    let mut data = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut data).unwrap();
    data.as_chunks::<3>().0.to_vec()
}

#[test]
fn the_first_frame_is_the_still_and_no_frame_paints_outside_it() {
    let (width, frames) = frames(&animation(PIPELINE, 600));
    let still = still(PIPELINE, 600);
    let paper = still[0];
    let (first, delay) = &frames[0];
    assert_eq!(*delay, 200);
    assert_eq!(first.len(), still.len());
    for (n, (seen, drawn)) in first.iter().zip(&still).enumerate() {
        let far = seen.iter().zip(drawn).map(|(a, b)| a.abs_diff(*b)).max();
        assert!(far <= Some(16), "({}, {})", n % width, n / width);
        // Flat colour stays exact: so does the paper.
        if *drawn == paper {
            assert_eq!(*seen, paper, "({}, {})", n % width, n / width);
        }
    }
    for (at, (frame, _)) in frames.iter().enumerate() {
        for (n, (seen, under)) in frame.iter().zip(&still).enumerate() {
            assert!(
                *under != paper || *seen == paper,
                "frame {at}: ({}, {}) is painted outside the figure",
                n % width,
                n / width
            );
        }
    }
}

#[test]
fn the_edges_are_traced_one_at_a_time_in_the_order_of_the_source() {
    let coloured = PIPELINE.replacen("[figure]\n", "[figure]\nedge_color = \"target\"\n", 1);
    let (width, frames) = frames(&animation(&coloured, 600));
    // A finished edge is held: one frame for each of the four edges.
    let held: Vec<&Image> = frames
        .iter()
        .filter(|(_, delay)| *delay == 70)
        .map(|(image, _)| image)
        .collect();
    assert_eq!(held.len(), 4);
    let (first, _) = &frames[0];
    // Where the still has the kit's full colour of a line, a held frame keeps it for one edge:
    // the first three are left to right, so the mean column of what stays grows.
    let paper = first[0];
    let kept: Vec<usize> = held[..3]
        .iter()
        .map(|image| {
            let columns: Vec<usize> = (0..image.len())
                .filter(|&n| n / width > first.len() / width / 3)
                .filter(|&n| n / width < first.len() / width * 2 / 3)
                .filter(|&n| image[n] == first[n] && image[n] != paper)
                .filter(|&n| saturated(image[n]))
                .map(|n| n % width)
                .collect();
            columns.iter().sum::<usize>() / columns.len().max(1)
        })
        .collect();
    assert!(kept[0] < kept[2], "{kept:?}");
}

fn saturated(c: [u8; 3]) -> bool {
    let (low, high) = (c.iter().min().unwrap(), c.iter().max().unwrap());
    high - low > 90
}

#[test]
fn a_gif_is_small_the_same_every_time_and_still_without_edges() {
    let bytes = animation(PIPELINE, 830);
    assert_eq!(bytes, animation(PIPELINE, 830));
    assert!(bytes.len() < 60_000, "{}", bytes.len());
    let alone = "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"A\"\n";
    assert_eq!(frames(&animation(alone, 300)).1.len(), 1);
}

#[test]
fn a_gif_is_refused_as_a_png_is() {
    for (width, code) in [(20_000, "X001"), (40, "X002")] {
        let want = Want::Gif {
            width: Some(width),
            scale: Scale::ONE,
            upscale: true,
        };
        let outcome = made(PIPELINE, want);
        assert!(outcome.artifact.is_none());
        assert_eq!(
            outcome.report.findings().diagnostics[0].code().to_string(),
            code
        );
    }
}

const STEPPED: &str = include_str!("../../../examples/frames.toml");

/// The PNG of each frame, as `render --frames` writes them.
fn stills(source: &str, width: u32) -> Vec<Image> {
    let options = Options {
        theme: "",
        want: Want::Png {
            width: Some(width),
            scale: Scale::ONE,
            upscale: true,
        },
        geometry: false,
    };
    let outcome = run_frames("f.toml", source.as_bytes(), None, &Alone, &options);
    let last = outcome.artifact.iter();
    let pixels = |bytes: &Vec<u8>| {
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .unwrap();
        let mut data = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut data).unwrap();
        data.as_chunks::<3>().0.to_vec()
    };
    outcome.earlier.iter().chain(last).map(pixels).collect()
}

/// A remark in words alone, seen from the second frame, with its line.
const REMARK: &str = r#"[figure]
title = "Filling a jug"
alt = "A tap fills a jug; a remark says the water is cold."
areas = """
tap    jug
.      remark
"""
[box.tap]
label = "Tap"
[box.jug]
label = "Jug"
[box.remark]
shape = "text"
symbol = "store"
label = "Cold water"
note = "from the well"
reveal = 2
[[edge]]
from = "tap"
to = "jug"
[[edge]]
from = "remark"
to = "jug"
"#;

#[test]
fn a_stepped_figure_holds_each_frame_and_fades_only_what_is_new() {
    for (source, count) in [(STEPPED, 5), (REMARK, 2)] {
        held_and_faded(source, count);
    }
}

fn held_and_faded(source: &str, count: usize) {
    let bytes = animation(source, 600);
    assert_eq!(bytes, animation(source, 600));
    let (width, seen) = frames(&bytes);
    let stills = stills(source, 600);
    assert_eq!(stills.len(), count);
    // Each frame held, and four blends from each to the next.
    let delays: Vec<u16> = seen.iter().map(|(_, delay)| *delay).collect();
    let fade = [150, 10, 10, 10, 10];
    let faded = fade.iter().cycle().take(5 * (count - 1)).copied();
    let expected: Vec<u16> = faded.chain([300]).collect();
    assert_eq!(delays, expected);
    let paper = stills[0][0];
    for (k, still) in stills.iter().enumerate() {
        let (held, _) = &seen[5 * k];
        for (n, (seen, drawn)) in held.iter().zip(still).enumerate() {
            let at = (k + 1, n % width, n / width);
            let far = seen.iter().zip(drawn).map(|(a, b)| a.abs_diff(*b)).max();
            assert!(far <= Some(16), "{at:?}");
            assert!(*drawn != paper || *seen == paper, "{at:?}");
        }
    }
    // In a fade, a pixel that the frames on both sides share does not change.
    for (k, pair) in stills.windows(2).enumerate() {
        let (held, _) = &seen[5 * k];
        for (step, (blend, _)) in seen[5 * k + 1..5 * k + 5].iter().enumerate() {
            let moved = (0..blend.len()).find(|&n| pair[0][n] == pair[1][n] && blend[n] != held[n]);
            assert_eq!(moved, None, "fade {}, blend {step}", k + 1);
            assert_ne!(blend, held);
        }
    }
}

#[test]
fn a_stepped_gif_past_the_limit_of_all_its_frames_is_refused() {
    let want = Want::Gif {
        width: Some(10_000),
        scale: Scale::ONE,
        upscale: true,
    };
    let outcome = made(STEPPED, want);
    assert!(outcome.artifact.is_none());
    let found = &outcome.report.findings().diagnostics[0];
    assert_eq!(found.code().to_string(), "X001");
    assert!(found.message.contains("21 frames"), "{}", found.message);
}
