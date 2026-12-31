//! The comparison images in `gallery/sheet/`, which set the Tympan renders beside the D2 and
//! Typst baselines. `gallery/render.sh` writes them, all or those of the figures named. This
//! test, without it, renders each Tympan figure as the sheet shows it and compares a digest of the
//! pixels with `sheet/inputs.txt`, and so for the D2 and Typst sources, their tool versions and
//! the images. A change that leaves a figure's pixels alone asks for nothing.
//!
//! Everything else it renders (SVG and PNG in both themes, the sheet at 2x) goes to
//! `gallery/out/`, which is not committed.
//!
//! The figures of `gallery/showcase/` are committed with their renders, which
//! `gallery/showcase/render.sh` writes; a test here says when one is out of date.

use std::fs;
use std::path::PathBuf;
use tympan_engine::Scale;

use tympan_engine::{DataFiles, Options, Want, run_with};

/// What is cropped from one figure: the top left corner of one box and the middle of one edge
/// label. Tympan's points come from its own geometry; the other tools' are read off their
/// committed 830 px renders, so look again when a baseline changes.
struct Figure {
    name: &'static str,
    /// The box and the label, by their ids in `--geometry`.
    ids: [&'static str; 2],
    d2: [(u32, u32); 2],
    typst: [(u32, u32); 2],
}

const fn figure(
    name: &'static str,
    ids: [&'static str; 2],
    d2: [(u32, u32); 2],
    typst: [(u32, u32); 2],
) -> Figure {
    Figure {
        name,
        ids,
        d2,
        typst,
    }
}

const FIGURES: [Figure; 11] = [
    figure(
        "01-bakery-bread",
        ["orders", "orders>mixer.label"],
        [(25, 66), (164, 79)],
        [(27, 64), (164, 78)],
    ),
    figure(
        "02-library-return",
        ["slot", "slot>scan.label"],
        [(23, 118), (142, 126)],
        [(24, 137), (155, 147)],
    ),
    figure(
        "03-museum-ticket",
        ["ticket", "ticket>receipt.label"],
        [(49, 335), (267, 150)],
        [(43, 266), (498, 117)],
    ),
    figure(
        "04-parcel-lockers",
        ["depot", "depot>courier.label"],
        [(24, 122), (162, 135)],
        [(25, 61), (161, 74)],
    ),
    figure(
        "05-school-timetable",
        ["staff", "staff>collect.label"],
        [(58, 89), (186, 120)],
        [(38, 67), (221, 75)],
    ),
    figure(
        "06-greenhouse",
        ["tank", "tank>valve.label"],
        [(65, 185), (191, 193)],
        [(49, 132), (177, 141)],
    ),
    figure(
        "07-book-loan-states",
        ["available", "overdue>available.label"],
        [(25, 67), (414, 75)],
        [(28, 172), (406, 287)],
    ),
    figure(
        "08-bike-hub",
        ["stations", "stations>control.label"],
        [(27, 73), (258, 101)],
        [(30, 72), (258, 90)],
    ),
    figure(
        "09-seed-library",
        ["desk", "desk>clean.label"],
        [(22, 74), (181, 86)],
        [(21, 70), (188, 81)],
    ),
    figure(
        "10-ferry-terminal",
        ["web", "web>bookings.label"],
        [(18, 48), (173, 52)],
        [(18, 57), (136, 64)],
    ),
    figure(
        "11-kayak-out",
        ["ask", "swim>lesson.label"],
        [(293, 76), (545, 204)],
        [(293, 76), (545, 197)],
    ),
];

/// Pixels of white between two renders on the sheet, with a rule down their middle.
const GUTTER: u32 = 32;
const RULE: [u8; 3] = [0x9a, 0x9a, 0x9a];
const WHITE: [u8; 3] = [0xff, 0xff, 0xff];

/// The size of a crop in the 2x render, and how far it is enlarged: 800%.
const CROP: (u32, u32) = (64, 32);
const ZOOM: u32 = 8;

fn gallery() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../gallery")
}

/// An image of opaque pixels.
struct Image {
    width: u32,
    height: u32,
    rgb: Vec<u8>,
}

impl Image {
    fn blank(width: u32, height: u32) -> Image {
        let rgb = WHITE.repeat((width * height) as usize);
        Image { width, height, rgb }
    }

    /// Reads a PNG, laid over white where it is transparent.
    fn read(bytes: &[u8]) -> Image {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().expect("a PNG");
        let mut buffer = vec![0; reader.output_buffer_size().expect("a size")];
        let info = reader.next_frame(&mut buffer).expect("a frame");
        let channels = info.color_type.samples();
        assert!(channels >= 3, "a colour PNG");
        let mut image = Image::blank(info.width, info.height);
        let (pixels, _) = image.rgb.as_chunks_mut::<3>();
        for (to, from) in pixels.iter_mut().zip(buffer.chunks_exact(channels)) {
            let alpha = u32::from(from.get(3).copied().unwrap_or(0xff));
            for (to, &from) in to.iter_mut().zip(from) {
                let over = u32::from(from) * alpha + 0xff * (0xff - alpha);
                *to = u8::try_from((over + 127) / 0xff).expect("a byte");
            }
        }
        image
    }

    fn pixel(&self, x: u32, y: u32) -> [u8; 3] {
        if x >= self.width || y >= self.height {
            return WHITE;
        }
        let at = 3 * (y * self.width + x) as usize;
        self.rgb[at..at + 3].try_into().expect("three bytes")
    }

    fn set(&mut self, x: u32, y: u32, color: [u8; 3]) {
        let at = 3 * (y * self.width + x) as usize;
        self.rgb[at..at + 3].copy_from_slice(&color);
    }

    fn paste(&mut self, part: &Image, left: u32, top: u32) {
        for y in 0..part.height {
            for x in 0..part.width {
                self.set(left + x, top + y, part.pixel(x, y));
            }
        }
    }

    /// The parts side by side, tops level, a rule between each two.
    fn row(parts: &[Image]) -> Image {
        let gaps = GUTTER * u32::try_from(parts.len() - 1).expect("few parts");
        let width = parts.iter().map(|p| p.width).sum::<u32>() + gaps;
        let height = parts.iter().map(|p| p.height).max().expect("a part");
        let mut row = Image::blank(width, height);
        let mut left = 0;
        for (n, part) in parts.iter().enumerate() {
            if n > 0 {
                for y in 0..height {
                    row.set(left + GUTTER / 2, y, RULE);
                }
                left += GUTTER;
            }
            row.paste(part, left, 0);
            left += part.width;
        }
        row
    }

    /// The pixels around a point, each drawn `ZOOM` wide and high.
    fn crop(&self, (x, y): (u32, u32)) -> Image {
        let (left, top) = (x.saturating_sub(CROP.0 / 2), y.saturating_sub(CROP.1 / 2));
        let mut crop = Image::blank(CROP.0 * ZOOM, CROP.1 * ZOOM);
        for y in 0..crop.height {
            for x in 0..crop.width {
                crop.set(x, y, self.pixel(left + x / ZOOM, top + y / ZOOM));
            }
        }
        crop
    }

    fn png(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, self.width, self.height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Balanced);
        let mut writer = encoder.write_header().expect("a header");
        writer.write_image_data(&self.rgb).expect("the pixels");
        writer.finish().expect("the end");
        bytes
    }
}

/// The data files that stand beside the showcase figures.
struct Beside;

impl DataFiles for Beside {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        fs::read(gallery().join("showcase").join(path)).ok()
    }
}

/// One Tympan render and, when asked, its geometry as the report gives it.
fn render(name: &str, source: &[u8], theme: &str, want: Want) -> (Vec<u8>, serde_json::Value) {
    let options = Options {
        theme,
        want,
        geometry: true,
    };
    let outcome = run_with(&format!("{name}.toml"), source, None, &Beside, &options);
    let report = serde_json::to_value(&outcome.report).expect("a report");
    assert!(outcome.report.ok(), "{name} {theme}: {report}");
    (outcome.artifact.expect("a file"), report)
}

/// The top left corner of a box, or the middle of a label, at the width actually drawn.
fn point(report: &serde_json::Value, width: u32, id: &str, centre: bool) -> (u32, u32) {
    let number = |v: &serde_json::Value| v.as_f64().expect("a number");
    let scale = f64::from(width) / number(&report["canvas"]["width"]);
    let items = report["geometry"]["items"].as_array().expect("items");
    let item = items.iter().find(|i| i["id"] == id).expect("the item");
    let part = if centre { 0.5 } else { 0.0 };
    let at = |from: &str, size: &str| {
        let rect = &item["rect"];
        ((number(&rect[from]) + part * number(&rect[size])) * scale).round() as u32
    };
    (at("x", "width"), at("y", "height"))
}

/// Every file of one figure, by its path under `gallery/`.
fn made(figure: &Figure) -> Vec<(String, Vec<u8>)> {
    let name = figure.name;
    let gallery = gallery();
    let source = fs::read(gallery.join(format!("tympan/{name}.toml"))).expect("a source");
    let mut files = Vec::new();
    let mut shown: Vec<Vec<u8>> = Vec::new();
    let mut at = None;
    for theme in ["light", "dark"] {
        let (svg, _) = render(name, &source, theme, Want::Svg);
        files.push((format!("out/{name}.{theme}.svg"), svg));
        for (scale, times) in [(Scale::ONE, 1), (Scale::TWO, 2)] {
            let want = Want::Png {
                width: Some(830),
                scale,
                upscale: false,
            };
            let (png, report) = render(name, &source, theme, want);
            if theme == "light" {
                shown.push(png.clone());
                at = Some(report);
            }
            files.push((format!("out/{name}.{theme}.{}.png", 830 * times), png));
        }
    }
    let baseline = |tool: &str, width: u32| {
        let path = gallery.join(format!("baseline/{name}.{tool}.{width}.png"));
        Image::read(&fs::read(path).expect("a baseline"))
    };
    for (width, own) in [830, 1660].into_iter().zip(&shown) {
        let parts = [
            Image::read(own),
            baseline("d2", width),
            baseline("typst", width),
        ];
        // Only the smaller is committed.
        let to = if width == 830 { "sheet" } else { "out" };
        files.push((format!("{to}/{name}.{width}.png"), Image::row(&parts).png()));
    }
    let report = at.expect("a light render");
    let own = Image::read(shown.last().expect("the 2x render"));
    let twice = |(x, y): (u32, u32)| (2 * x, 2 * y);
    // The rule's row, then the label's; the tools in the order of the renders above.
    let rows: Vec<Image> = [false, true]
        .into_iter()
        .enumerate()
        .map(|(row, label)| {
            let mine = point(&report, own.width, figure.ids[row], label);
            Image::row(&[
                own.crop(mine),
                baseline("d2", 1660).crop(twice(figure.d2[row])),
                baseline("typst", 1660).crop(twice(figure.typst[row])),
            ])
        })
        .collect();
    let mut crops = Image::blank(rows[0].width, rows[0].height + GUTTER + rows[1].height);
    crops.paste(&rows[0], 0, 0);
    crops.paste(&rows[1], 0, rows[0].height + GUTTER);
    files.push((format!("sheet/{name}.crops.png"), crops.png()));
    files
}

/// FNV-1a, 64 bits: enough to notice a change.
fn fnv(bytes: &[u8]) -> String {
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

fn digest(path: &str) -> String {
    let found = fs::read(gallery().join(path)).map(|bytes| fnv(&bytes));
    format!("{} {path}\n", found.as_deref().unwrap_or("missing"))
}

/// What all figures share: how they are cut out, and what drew the baselines.
fn shared() -> String {
    let script = fs::read_to_string(gallery().join("render-baselines.sh")).expect("the script");
    // The versions its header pins.
    let versions: Vec<String> = script
        .lines()
        .filter_map(|line| {
            let mut words = line.strip_prefix('#')?.split_whitespace();
            let tool = words.next().filter(|w| ["D2", "Typst"].contains(w))?;
            let rest = words.collect::<Vec<_>>().join(" ");
            let pinned = rest.starts_with(|c: char| c.is_ascii_digit()) && !rest.contains("writes");
            pinned.then(|| format!("{tool} {rest}"))
        })
        .collect();
    assert_eq!(versions.len(), 2, "{versions:?}");
    let mut lines = format!("crops {CROP:?} x{ZOOM}, gutter {GUTTER}\n");
    for version in versions {
        lines += &format!("{version}\n");
    }
    lines + &digest("d2/kit.d2") + &digest("typst/kit.typ")
}

/// What one figure's images were made from, and the images themselves. Each line names the
/// figure.
fn block(figure: &Figure) -> String {
    let name = figure.name;
    let source = fs::read(gallery().join(format!("tympan/{name}.toml"))).expect("a source");
    let want = Want::Png {
        width: Some(830),
        scale: Scale::ONE,
        upscale: false,
    };
    let (png, _) = render(name, &source, "light", want);
    let shown = Image::read(&png);
    let mut lines = format!(
        "{name}: points {:?} {:?} {:?}\n",
        figure.ids, figure.d2, figure.typst
    );
    lines += &format!(
        "{} {name} pixels {}x{}\n",
        fnv(&shown.rgb),
        shown.width,
        shown.height
    );
    lines += &digest(&format!("d2/{name}.d2"));
    lines += &digest(&format!("typst/{name}.typ"));
    for tool in ["d2", "typst"] {
        for width in [830, 1660] {
            lines += &digest(&format!("baseline/{name}.{tool}.{width}.png"));
        }
    }
    lines += &digest(&format!("sheet/{name}.830.png"));
    lines + &digest(&format!("sheet/{name}.crops.png"))
}

/// Runs `of` for each figure, all at once.
fn each<T: Send>(figures: &[&Figure], of: impl Fn(&Figure) -> T + Sync) -> Vec<T> {
    std::thread::scope(|scope| {
        let of = &of;
        let running: Vec<_> = figures
            .iter()
            .map(|&figure| scope.spawn(move || of(figure)))
            .collect();
        running
            .into_iter()
            .map(|one| one.join().expect("a figure"))
            .collect()
    })
}

/// Renders the figures named, or all, writes their files and records them.
fn write(names: &[&str]) {
    for name in names {
        assert!(FIGURES.iter().any(|f| f.name == *name), "no figure {name}");
    }
    let named: Vec<&Figure> = FIGURES
        .iter()
        .filter(|f| names.is_empty() || names.contains(&f.name))
        .collect();
    for (path, bytes) in each(&named, made).into_iter().flatten() {
        let to = gallery().join(path);
        fs::create_dir_all(to.parent().expect("a directory")).expect("a directory");
        fs::write(to, bytes).expect("written");
    }
    // The figures not named keep their recorded lines.
    let recorded = fs::read_to_string(gallery().join("sheet/inputs.txt")).unwrap_or_default();
    let mut manifest = shared();
    for figure in &FIGURES {
        if named.iter().any(|f| f.name == figure.name) {
            manifest += &block(figure);
        } else {
            for line in recorded.lines().filter(|l| l.contains(figure.name)) {
                manifest += &format!("{line}\n");
            }
        }
    }
    fs::write(gallery().join("sheet/inputs.txt"), manifest).expect("written");
}

#[test]
fn the_committed_sheet_is_current() {
    let asked = std::env::var("TYMPAN_GALLERY").unwrap_or_default();
    let mut words = asked.split_whitespace();
    if words.next() == Some("write") {
        write(&words.collect::<Vec<_>>());
    }
    let recorded = fs::read_to_string(gallery().join("sheet/inputs.txt")).unwrap_or_default();
    let has = |line: &str| recorded.lines().any(|r| r == line);
    let shared = shared();
    let all: Vec<&Figure> = FIGURES.iter().collect();
    let blocks = each(&all, block);
    let stale: Vec<&str> = if shared.lines().all(has) {
        let changed = |b: &&String| !b.lines().all(has);
        let pairs = all.iter().zip(&blocks);
        pairs
            .filter(|(_, b)| changed(b))
            .map(|(f, _)| f.name)
            .collect()
    } else {
        all.iter().map(|f| f.name).collect()
    };
    assert!(
        stale.is_empty(),
        "these figures changed since their images were made; run: gallery/render.sh {}",
        stale.join(" ")
    );
    // Nothing is left from a figure that is gone.
    let made = shared + &blocks.concat();
    assert_eq!(recorded, made, "sheet/inputs.txt has lines of no figure");
    for entry in fs::read_dir(gallery().join("sheet")).expect("rendered once") {
        let file = entry.expect("an entry").file_name();
        let path = format!("sheet/{}", file.to_string_lossy());
        let known = path.ends_with(".md") || path.ends_with("inputs.txt");
        assert!(
            known || made.contains(&path),
            "gallery/{path} belongs to no figure; remove it"
        );
    }
}

/// A file as the CLI wrote it, without the line that records what an SVG was made from: the
/// engine's own bytes have none.
fn unstamped(bytes: Vec<u8>) -> Vec<u8> {
    if !bytes.starts_with(b"<svg") {
        return bytes;
    }
    bytes
        .split_inclusive(|&b| b == b'\n')
        .filter(|line| !line.starts_with(b"<metadata>tympan-digest:"))
        .flatten()
        .copied()
        .collect()
}

/// Whether the figure is built up in steps, and so has a GIF beside its stills.
fn stepped(source: &[u8]) -> bool {
    String::from_utf8_lossy(source)
        .lines()
        .any(|line| line.starts_with("reveal"))
}

/// The committed renders of one showcase figure that no longer match its source: both SVGs, which
/// hold everything drawn, and the small light PNG, which also sees a change of the rasteriser.
fn outdated(name: &str) -> Vec<String> {
    let showcase = gallery().join("showcase");
    let source = fs::read(showcase.join(format!("{name}.toml"))).expect("a source");
    let small = Want::Png {
        width: Some(830),
        scale: Scale::ONE,
        upscale: false,
    };
    let mut made = vec![
        ("light.svg", "light", Want::Svg),
        ("dark.svg", "dark", Want::Svg),
        ("light.png", "light", small),
    ];
    if stepped(&source) {
        let gif = Want::Gif {
            width: Some(830),
            scale: Scale::ONE,
            upscale: false,
        };
        made.push(("light.gif", "light", gif));
    }
    made.into_iter()
        .filter_map(|(end, theme, want)| {
            let file = format!("{name}.{end}");
            let (bytes, _) = render(name, &source, theme, want);
            let kept = fs::read(showcase.join("renders").join(&file)).ok();
            (kept.map(unstamped) != Some(bytes)).then_some(file)
        })
        .collect()
}

#[test]
fn the_committed_showcase_is_current() {
    let showcase = gallery().join("showcase");
    let files = |dir: &PathBuf| -> Vec<String> {
        let entries = fs::read_dir(dir).expect("a directory");
        let mut names: Vec<String> = entries
            .map(|e| {
                e.expect("an entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    };
    let sources = files(&showcase);
    let names: Vec<&str> = sources
        .iter()
        .filter_map(|f| f.strip_suffix(".toml"))
        .collect();
    assert!(!names.is_empty(), "no showcase figure");
    let stale: Vec<String> = std::thread::scope(|scope| {
        let running: Vec<_> = names
            .iter()
            .map(|&name| scope.spawn(move || outdated(name)))
            .collect();
        running
            .into_iter()
            .flat_map(|one| one.join().expect("a figure"))
            .collect()
    });
    assert!(
        stale.is_empty(),
        "these renders are out of date; run gallery/showcase/render.sh: {stale:?}"
    );
    // Each figure has all its sizes, and nothing is left from one that is gone.
    let mut expected: Vec<String> = names
        .iter()
        .flat_map(|name| {
            let source = fs::read(showcase.join(format!("{name}.toml"))).expect("a source");
            let gif = stepped(&source).then_some(".gif");
            ["light", "dark"].into_iter().flat_map(move |theme| {
                let ends = [".svg", ".png", "@2x.png"].into_iter().chain(gif);
                ends.map(move |end| format!("{name}.{theme}{end}"))
            })
        })
        .collect();
    expected.sort();
    assert_eq!(files(&showcase.join("renders")), expected);
}
