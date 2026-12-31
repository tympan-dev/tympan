//! The diverging ramp of a heat map, the decimals of its values and the ranges of its key (#522).

use tympan_model::id::{ChartPart, ItemRef};
use tympan_model::kit::{Kit, Rgb8};

/// A colour in `OKLab`, as seen through a matrix on linear sRGB.
fn seen(c: Rgb8, sight: &[[f64; 3]; 3]) -> [f64; 3] {
    let linear = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            libm::pow((v + 0.055) / 1.055, 2.4)
        }
    };
    let rgb = [linear(c.r), linear(c.g), linear(c.b)];
    let [r, g, b] = sight.map(|row| {
        let sum: f64 = row.iter().zip(rgb).map(|(m, v)| m * v).sum();
        sum.clamp(0.0, 1.0)
    });
    let l = libm::cbrt(0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b);
    let m = libm::cbrt(0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b);
    let s = libm::cbrt(0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b);
    [
        0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s,
    ]
}

/// Normal vision, then protanopia, deuteranopia and tritanopia at severity 1.0 (Machado,
/// Oliveira and Fernandes, 2009).
const SIGHTS: [(&str, [[f64; 3]; 3]); 4] = [
    (
        "normal",
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    ),
    (
        "protan",
        [
            [0.152_286, 1.052_583, -0.204_868],
            [0.114_503, 0.786_281, 0.099_216],
            [-0.003_882, -0.048_116, 1.051_998],
        ],
    ),
    (
        "deutan",
        [
            [0.367_322, 0.860_646, -0.227_968],
            [0.280_085, 0.672_501, 0.047_413],
            [-0.011_820, 0.042_940, 0.968_881],
        ],
    ),
    (
        "tritan",
        [
            [1.255_528, -0.076_749, -0.178_779],
            [-0.078_411, 0.930_809, 0.147_602],
            [0.004_733, 0.691_367, 0.303_900],
        ],
    ),
];

/// How far apart two colours are as one sight has them: distance in `OKLab` times 100.
fn apart(a: Rgb8, b: Rgb8, sight: &[[f64; 3]; 3]) -> f64 {
    let (p, q) = (seen(a, sight), seen(b, sight));
    100.0
        * p.iter()
            .zip(q)
            .map(|(p, q)| (p - q).powi(2))
            .sum::<f64>()
            .sqrt()
}

fn ramp(kit: &Kit, low: &str, high: &str, steps: usize) -> Vec<Rgb8> {
    let role = |name: &str| {
        let found = kit.palette.colors.iter().find(|(n, _)| n.as_str() == name);
        found.expect("a role").1
    };
    tympan_chart::diverging_ramp(kit, *role(low), *role(high), steps, true).expect("steps apart")
}

#[test]
fn both_sides_deepen_away_from_a_pale_middle() {
    let normal = &SIGHTS[0].1;
    for theme in ["light", "dark"] {
        let kit = tympan_kit::builtin(theme).expect("a kit");
        for high in ["red", "orange"] {
            for steps in 2..=6 {
                let colors = ramp(&kit, "blue", high, steps);
                let half = steps / 2;
                // Each side from the middle outwards: every step stands further from the paper.
                let low_side: Vec<Rgb8> = colors.iter().take(half).rev().copied().collect();
                let high_side: Vec<Rgb8> = colors.iter().skip(steps - half).copied().collect();
                for side in [&low_side, &high_side] {
                    let away: Vec<f64> = side
                        .iter()
                        .map(|&c| (seen(c, normal)[0] - seen(kit.palette.paper, normal)[0]).abs())
                        .collect();
                    assert!(
                        away.windows(2).all(|w| w[0] < w[1]),
                        "{theme} {high} {steps}: {away:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_step_and_its_mirror_stay_apart_for_each_kind_of_colour_blindness() {
    for theme in ["light", "dark"] {
        let kit = tympan_kit::builtin(theme).expect("a kit");
        for high in ["red", "orange"] {
            for steps in 2..=6 {
                let colors = ramp(&kit, "blue", high, steps);
                for (low, mirrored) in colors.iter().zip(colors.iter().rev()).take(steps / 2) {
                    for (sight, matrix) in SIGHTS {
                        let got = apart(*low, *mirrored, &matrix);
                        let floor = if sight == "normal" { 8.0 } else { 4.0 };
                        assert!(got >= floor, "{theme} {high} {steps} {sight}: {got:.1}");
                    }
                }
            }
        }
    }
}

/// A map that goes below zero, with a whole value beside a value of one decimal.
const MAP: &str = "[figure]\ntitle = \"Harbour\"\nalt = \"Anomaly by month and decade.\"\n\n\
[chart.sea]\nkind = \"heatmap\"\nx = \"month\"\ny = \"decade\"\nvalue = \"v\"\n\
low_color = \"blue\"\nhigh_color = \"red\"\nmid = 0\nsteps = 6\nvalues = true\nunit = \"°C\"\n\
data = [\n  { decade = \"old\", month = \"Jan\", v = -1.8 },\n  \
{ decade = \"old\", month = \"Feb\", v = -1 },\n  \
{ decade = \"new\", month = \"Jan\", v = 0 },\n  \
{ decade = \"new\", month = \"Feb\", v = 1.2 },\n]\n";

#[test]
fn values_share_their_decimals_and_a_range_below_zero_says_to() {
    for theme in ["light", "dark"] {
        let kit = tympan_kit::builtin(theme).expect("a kit");
        let fonts = tympan_text::Fonts::new(&kit.typography.fonts);
        let figure = tympan_source::parse("m.toml", MAP.as_bytes()).expect("parses");
        let chart = figure.charts().standalone().expect("a chart");
        let placed = tympan_chart::place(&figure, chart, &kit, &fonts).expect("placed");
        let glyphs = |part: fn(&ChartPart) -> bool| -> Vec<usize> {
            let ops = placed.drawing().ops.iter();
            ops.filter_map(|op| match (&op.kind, placed.items().iter().nth(op.item)) {
                (
                    tympan_model::drawing::OpKind::Glyphs { line, .. },
                    Some(ItemRef::Chart(_, p)),
                ) if part(p) => Some(line.runs().map(|run| run.glyphs.len()).sum()),
                _ => None,
            })
            .collect()
        };
        // "−1.8", "−1.0", "0.0", "1.2".
        assert_eq!(
            glyphs(|p| matches!(p, ChartPart::CellValue(_))),
            [4, 4, 3, 3],
            "{theme}"
        );
        // "−1.8 to −1.2" first, "1.2 to 1.8°C" last.
        let key = glyphs(|p| matches!(p, ChartPart::KeyLabel(_)));
        assert_eq!(
            (key.first(), key.last()),
            (Some(&12), Some(&12)),
            "{theme}: {key:?}"
        );
        let source = MAP.as_bytes();
        let options = tympan_engine::Options {
            theme,
            want: tympan_engine::Want::Svg,
            geometry: false,
        };
        let outcome = tympan_engine::run("m.toml", source, None, &options);
        assert!(outcome.report.ok(), "{theme}");
    }
}
