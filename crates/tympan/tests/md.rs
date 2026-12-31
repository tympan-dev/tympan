//! `md render`, `md check` and `render --themes` with the real binary.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

#[path = "../../tympan-engine/tests/report_schema_support/mod.rs"]
mod report_schema_support;
use report_schema_support::{validate, validate_with};

const MD_SCHEMA: &str = include_str!("../../../schema/md-report-v1.json");
const FIGURE: &str = "[figure]\nalt = \"A then B.\"\nareas = \"a b\"\n[box.a]\nlabel = \"A\"\n\
                      [box.b]\nlabel = \"B\"\n[[edge]]\nfrom = \"a\"\nto = \"b\"\n";
const OVERFLOW: &str =
    "[figure]\nalt = \"x\"\nareas = \"a\"\n[box.a]\nlabel = \"A label too long\"\nwidth = 40\n";
const PAGE: &str = "# Page\n\n<!-- tympan: figs/one.toml -->\n\nEnd.\n";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A directory with `page.md` naming `figs/one.toml`.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(dir.join("figs")).unwrap();
    fs::write(dir.join("figs/one.toml"), FIGURE).unwrap();
    fs::write(dir.join("page.md"), PAGE).unwrap();
    dir
}

fn tympan(dir: &Path, arguments: &[&str]) -> (i32, Vec<u8>) {
    let output = Command::new(env!("CARGO_BIN_EXE_tympan"))
        .args(arguments)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    (output.status.code().unwrap(), output.stdout)
}

/// Runs `md`, checks the report against the schemas and returns the status, the report and the
/// codes of every diagnostic.
fn md(dir: &Path, arguments: &[&str]) -> (i32, Value, Vec<String>) {
    let mut all = vec!["md"];
    all.extend(arguments);
    let (status, out) = tympan(dir, &all);
    let text = String::from_utf8(out).unwrap();
    validate_with(MD_SCHEMA, &text).unwrap();
    let report: Value = serde_json::from_str(&text).unwrap();
    let mut codes = Vec::new();
    for file in report["files"].as_array().unwrap() {
        let figures = file["figures"].as_array().unwrap();
        let inner = figures.iter().filter(|f| !f["report"].is_null()).map(|f| {
            validate(&f["report"].to_string()).unwrap();
            &f["report"]["diagnostics"]
        });
        for list in std::iter::once(&file["diagnostics"]).chain(inner) {
            codes.extend(
                list.as_array()
                    .unwrap()
                    .iter()
                    .map(|d| d["code"].as_str().unwrap().to_owned()),
            );
        }
    }
    assert_eq!(
        report["ok"] == true,
        codes.iter().all(|c| c.starts_with('W'))
    );
    (status, report, codes)
}

fn read(path: PathBuf) -> String {
    fs::read_to_string(path).unwrap()
}

#[test]
fn render_then_check_then_stale_then_repair() {
    let dir = scratch("md-cycle");
    let (status, report, codes) = md(&dir, &["check", "page.md"]);
    assert_eq!((status, codes), (1, vec!["X003".to_owned()]));
    let subject = &report["files"][0]["diagnostics"][0]["subjects"][0];
    assert_eq!(
        (&subject["file"], &subject["line"]),
        (&"page.md".into(), &3.into())
    );
    let message = report["files"][0]["diagnostics"][0]["message"]
        .as_str()
        .unwrap();
    assert!(
        message.ends_with("Run: tympan md render page.md"),
        "{message}"
    );
    assert_eq!(read(dir.join("page.md")), PAGE);

    let (status, report, _) = md(&dir, &["render", "page.md"]);
    assert_eq!(status, 0);
    assert_eq!(report["files"][0]["figures"][0]["markup"], "written");
    let page = read(dir.join("page.md"));
    assert!(page.starts_with("# Page\n\n<!-- tympan: figs/one.toml -->\n<picture>\n"));
    assert!(page.contains("<img alt=\"A then B.\" src=\"figs/one.light.svg\">"));
    assert!(page.ends_with("<!-- /tympan -->\n\nEnd.\n"));
    let light = read(dir.join("figs/one.light.svg"));
    assert_ne!(light, read(dir.join("figs/one.dark.svg")));
    assert!(light.contains("<metadata>tympan-digest: fnv1a128:"));

    let (status, report, _) = md(&dir, &["render", "page.md"]);
    assert_eq!(status, 0);
    assert_eq!(
        report["files"][0]["figures"][0]["images"][0]["state"],
        "current"
    );
    assert_eq!(read(dir.join("page.md")), page);
    assert_eq!(md(&dir, &["check", "page.md"]).0, 0);

    // A comment changes no pixel, but the source is not the one that was drawn.
    fs::write(dir.join("figs/one.toml"), format!("{FIGURE}# more\n")).unwrap();
    let (status, report, codes) = md(&dir, &["check", "page.md"]);
    assert_eq!((status, codes), (1, vec!["X003".to_owned()]));
    assert_eq!(
        report["files"][0]["figures"][0]["images"][1]["state"],
        "stale"
    );
    assert_eq!(md(&dir, &["render", "page.md"]).0, 0);
    assert_eq!(md(&dir, &["check", "page.md"]).0, 0);

    // An image edited by hand, its digest kept, is stale; a checkout's CRLF is not.
    let light = read(dir.join("figs/one.light.svg"));
    fs::write(dir.join("figs/one.light.svg"), light.replace('\n', "\r\n")).unwrap();
    assert_eq!(md(&dir, &["check", "page.md"]).0, 0);
    fs::write(
        dir.join("figs/one.light.svg"),
        light.replace("</svg>", "<g/></svg>"),
    )
    .unwrap();
    assert_eq!(md(&dir, &["check", "page.md"]).0, 1);

    // `render --themes` writes what `md render` does.
    let themed = [
        "render",
        "figs/one.toml",
        "-o",
        "figs/one.svg",
        "--themes",
        "light,dark",
    ];
    let (status, out) = tympan(&dir, &themed);
    validate(&String::from_utf8(out).unwrap()).unwrap();
    assert_eq!(status, 0);
    assert_eq!(md(&dir, &["check", "page.md"]).0, 0);
    let text = ["md", "check", "page.md", "--format", "text"];
    assert!(tympan(&dir, &text).1.starts_with(b"ok, 0 error(s)"));
}

#[test]
fn a_figure_that_fails_keeps_its_image_and_the_others_are_written() {
    let dir = scratch("md-failed");
    assert_eq!(md(&dir, &["render", "page.md"]).0, 0);
    let before = read(dir.join("figs/one.dark.svg"));
    fs::write(dir.join("figs/one.toml"), OVERFLOW).unwrap();
    fs::write(dir.join("two.toml"), FIGURE).unwrap();
    let second = "<!-- tympan: two.toml -->\n";
    fs::write(dir.join("other.md"), second).unwrap();
    let page = read(dir.join("page.md"));
    let (status, report, codes) = md(&dir, &["render", "page.md", "other.md"]);
    assert_eq!(status, 1);
    assert!(codes.iter().all(|c| c.starts_with('G')), "{codes:?}");
    assert_eq!(report["files"][0]["figures"][0]["line"], 3);
    assert_eq!(read(dir.join("page.md")), page);
    assert_eq!(read(dir.join("figs/one.dark.svg")), before);
    assert!(read(dir.join("other.md")).contains("two.light.svg"));
    let (status, _, codes) = md(&dir, &["check", "page.md", "other.md"]);
    assert_eq!(status, 1);
    assert!(codes.iter().any(|c| c == "X003") && codes.iter().any(|c| c.starts_with('G')));
}

#[test]
fn nothing_tympan_did_not_write_is_overwritten() {
    let dir = scratch("md-foreign");
    fs::write(dir.join("figs/one.dark.svg"), "<svg>mine</svg>").unwrap();
    let (status, _, codes) = md(&dir, &["render", "page.md"]);
    assert_eq!((status, codes), (2, vec!["M003".to_owned()]));
    assert_eq!(read(dir.join("figs/one.dark.svg")), "<svg>mine</svg>");
    assert_eq!(read(dir.join("page.md")), PAGE);
    assert!(!dir.join("figs/one.light.svg").exists());

    fs::remove_file(dir.join("figs/one.dark.svg")).unwrap();
    let prose = "<!-- tympan: figs/one.toml -->\nMy words.\n<!-- /tympan -->\n";
    fs::write(dir.join("page.md"), prose).unwrap();
    let (status, _, codes) = md(&dir, &["render", "page.md"]);
    assert_eq!((status, codes), (2, vec!["M003".to_owned()]));
    assert_eq!(read(dir.join("page.md")), prose);
}

#[test]
fn paths_stay_inside_the_repository_and_bad_markers_are_reported() {
    let dir = scratch("md-paths");
    fs::create_dir_all(dir.join("repo/docs")).unwrap();
    fs::create_dir(dir.join("repo/.git")).unwrap();
    fs::write(dir.join("repo/in.toml"), FIGURE).unwrap();
    symlink("../../figs/one.toml", dir.join("repo/docs/link.toml")).unwrap();
    let md_of = |body: &str| fs::write(dir.join("repo/docs/p.md"), body).unwrap();
    for (source, code) in [
        ("../../figs/one.toml", "M002"),
        ("link.toml", "M002"),
        ("/etc/a.toml", "M002"),
        ("gone.toml", "M002"),
        ("../in.txt", "M002"),
        ("../in.toml kit=../../figs", "M002"),
        ("../in.toml depth=3", "M001"),
    ] {
        md_of(&format!("<!-- tympan: {source} -->\n"));
        let (status, _, codes) = md(&dir, &["render", "repo/docs/p.md"]);
        assert_eq!((status, codes), (2, vec![code.to_owned()]), "{source}");
    }
    // Up and still inside the repository.
    md_of("<!-- tympan: ../in.toml -->\n");
    assert_eq!(md(&dir, &["render", "repo/docs/p.md"]).0, 0);
    assert!(dir.join("repo/in.dark.svg").is_file());
    // A figure with no text for its image.
    fs::write(
        dir.join("repo/in.toml"),
        FIGURE.replace("alt = \"A then B.\"\n", ""),
    )
    .unwrap();
    let (status, _, codes) = md(&dir, &["render", "repo/docs/p.md"]);
    assert_eq!((status, codes), (2, vec!["M002".to_owned()]));
    let (status, _, codes) = md(&dir, &["check", "repo/nowhere.md"]);
    assert_eq!((status, codes), (2, vec!["S018".to_owned()]));
}

#[test]
fn a_marker_can_ask_for_png() {
    let dir = scratch("md-png");
    let page = "<!-- tympan: figs/one.toml format=png width=300 scale=2 upscale=true -->\n";
    fs::write(dir.join("page.md"), page).unwrap();
    let (status, report, _) = md(&dir, &["render", "page.md"]);
    assert_eq!(status, 0, "{report:#}");
    let artifact = &report["files"][0]["figures"][0]["report"]["artifacts"][0];
    assert_eq!(
        (&artifact["format"], &artifact["width"]),
        (&"png".into(), &600.into())
    );
    assert!(read(dir.join("page.md")).contains("width=\"300\" src=\"figs/one.light.png\""));
    assert_eq!(md(&dir, &["check", "page.md"]).0, 0);
    // The same pair from `render --themes`.
    let dark = fs::read(dir.join("figs/one.dark.png")).unwrap();
    let line = [
        "render",
        "figs/one.toml",
        "-o",
        "figs/one.png",
        "--themes",
        "light,dark",
        "--width",
        "300",
        "--scale",
        "2",
        "--upscale",
    ];
    assert_eq!(tympan(&dir, &line).0, 0);
    assert_eq!(fs::read(dir.join("figs/one.dark.png")).unwrap(), dark);
    // Another width is another image.
    fs::write(
        dir.join("page.md"),
        read(dir.join("page.md")).replace("width=300 ", "width=320 "),
    )
    .unwrap();
    let (status, _, codes) = md(&dir, &["check", "page.md"]);
    assert_eq!((status, codes), (1, vec!["X003".to_owned()]));
}

#[test]
fn a_marker_with_several_scales_writes_an_image_of_each_and_names_them() {
    let dir = scratch("md-png-scales");
    let page = "<!-- tympan: figs/one.toml format=png width=236 scale=1,1.5,2 -->\n";
    fs::write(dir.join("page.md"), page).unwrap();
    let (status, report, codes) = md(&dir, &["render", "page.md", "--deny-warnings"]);
    assert_eq!((status, codes), (0, vec![]), "{report:#}");
    let written = read(dir.join("page.md"));
    assert!(written.contains(
        "width=\"236\" src=\"figs/one.light.png\" \
         srcset=\"figs/one@1.5x.light.png 1.5x, figs/one@2x.light.png 2x\""
    ));
    for theme in ["light", "dark"] {
        for (name, across) in [("one", 236), ("one@1.5x", 354), ("one@2x", 472)] {
            let file = fs::File::open(dir.join(format!("figs/{name}.{theme}.png"))).unwrap();
            let decoder = png::Decoder::new(std::io::BufReader::new(file));
            assert_eq!(decoder.read_info().unwrap().info().width, across, "{name}");
        }
    }
    let inner = &report["files"][0]["figures"][0]["report"];
    assert_eq!(inner["judged"][2]["scale"], 1.5);
    assert_eq!(md(&dir, &["check", "page.md"]).0, 0);
    // One image that is gone is out of date.
    fs::remove_file(dir.join("figs/one@1.5x.dark.png")).unwrap();
    let (status, _, codes) = md(&dir, &["check", "page.md"]);
    assert_eq!((status, codes), (1, vec!["X003".to_owned()]));
}

#[test]
fn a_png_is_shown_at_its_judged_width_with_or_without_upscale() {
    let dir = scratch("md-png-width");
    let page = "<!-- tympan: figs/one.toml format=png width=300 scale=2 -->\n";
    fs::write(dir.join("page.md"), page).unwrap();
    let (status, report, codes) = md(&dir, &["render", "page.md", "--deny-warnings"]);
    assert_eq!((status, codes), (0, vec![]), "{report:#}");
    let inner = &report["files"][0]["figures"][0]["report"];
    assert_eq!(inner["canvas"]["width"], 236);
    for index in [0, 1] {
        assert_eq!(inner["judged"][index]["width_px"], 236);
        assert_eq!(inner["artifacts"][index]["width"], 472);
        assert_eq!(inner["artifacts"][index]["clamped_from"], 300);
    }
    let clamped = read(dir.join("page.md"));
    assert!(clamped.contains("width=\"236\" src=\"figs/one.light.png\""));
    assert_eq!(md(&dir, &["check", "page.md"]).0, 0);

    let (status, report, codes) = md(&dir, &["check", "--upscale", "page.md"]);
    assert_eq!((status, codes), (1, vec!["X003".to_owned()]));
    let file = &report["files"][0];
    assert!(
        file["diagnostics"][0]["message"]
            .as_str()
            .unwrap()
            .ends_with("Run: tympan md render --upscale page.md")
    );
    assert_eq!(file["figures"][0]["markup"], "stale");
    for index in [0, 1] {
        assert_eq!(file["figures"][0]["images"][index]["state"], "stale");
    }
    assert_eq!(read(dir.join("page.md")), clamped);
    assert_eq!(md(&dir, &["render", "--upscale", "page.md"]).0, 0);
    let enlarged = read(dir.join("page.md"));
    assert!(enlarged.contains("width=\"300\" src=\"figs/one.light.png\""));
    assert_eq!(md(&dir, &["check", "--upscale", "page.md"]).0, 0);
    assert_eq!(md(&dir, &["check", "page.md"]).0, 1);

    // An explicit marker overrides the command line for both checking and rendering.
    fs::write(
        dir.join("page.md"),
        enlarged.replace("scale=2", "scale=2 upscale=false"),
    )
    .unwrap();
    assert_eq!(md(&dir, &["check", "--upscale", "page.md"]).0, 1);
    let (status, text) = tympan(
        &dir,
        &["md", "render", "--upscale", "page.md", "--format", "text"],
    );
    assert_eq!(status, 0);
    let text = String::from_utf8(text).unwrap();
    assert!(
        text.contains("not enlarged to 300: set upscale=true in the marker"),
        "{text}"
    );
    assert_eq!(
        read(dir.join("page.md")),
        clamped.replace("scale=2", "scale=2 upscale=false")
    );
    assert_eq!(md(&dir, &["check", "--upscale", "page.md"]).0, 0);
    assert_eq!(md(&dir, &["check", "page.md"]).0, 0);
}

#[test]
fn changing_upscale_at_natural_width_stales_only_the_png_files() {
    let dir = scratch("md-png-stamp");
    let page = "<!-- tympan: figs/one.toml format=png width=150 -->\n";
    fs::write(dir.join("page.md"), page).unwrap();
    assert_eq!(md(&dir, &["render", "page.md"]).0, 0);
    let (status, report, codes) = md(&dir, &["check", "page.md", "--upscale"]);
    assert_eq!((status, codes), (1, vec!["X003".to_owned()]));
    let figure = &report["files"][0]["figures"][0];
    assert_eq!(figure["markup"], "current");
    for index in [0, 1] {
        assert_eq!(figure["images"][index]["state"], "stale");
    }
}

#[test]
fn themes_also_name_a_png_of_each() {
    let dir = scratch("md-themes-png");
    let line = [
        "render",
        "figs/one.toml",
        "-o",
        "one.png",
        "--themes",
        "light,dark",
    ];
    let (status, out) = tympan(&dir, &line);
    let text = String::from_utf8(out).unwrap();
    validate(&text).unwrap();
    assert_eq!(status, 0, "{text}");
    for theme in ["light", "dark"] {
        let bytes = fs::read(dir.join(format!("one.{theme}.png"))).unwrap();
        assert!(bytes.starts_with(b"\x89PNG"), "{theme}");
    }
    assert!(text.contains("\"format\": \"png\""));
}

/// The committed example is up to date: its images are goldens.
#[test]
fn the_markdown_example_is_current() {
    let (status, report, _) = md(&root(), &["check", "examples/markdown/README.md"]);
    assert_eq!(status, 0, "{report:#}");
    assert_eq!(report["files"][0]["figures"].as_array().unwrap().len(), 2);
}

#[test]
fn a_chart_reads_its_data_and_is_stale_when_the_data_changes() {
    let dir = scratch("md-chart");
    let figure = "[figure]\ntitle = \"Visits\"\nalt = \"Visits by day.\"\n\n[chart.c]\ndata = \
                  \"visits.csv\"\nx = \"day\"\nseries = [{ column = \"visits\" }]\n";
    fs::write(dir.join("figs/one.toml"), figure).unwrap();
    fs::write(dir.join("figs/visits.csv"), "day,visits\n1,10\n2,12\n").unwrap();
    assert_eq!(md(&dir, &["render", "page.md"]).0, 0);
    assert!(read(dir.join("figs/one.light.svg")).contains("tympan-digest"));
    assert_eq!(md(&dir, &["check", "page.md"]).0, 0);
    let themes = [
        "render",
        "figs/one.toml",
        "-o",
        "both.svg",
        "--themes",
        "light,dark",
    ];
    assert_eq!(tympan(&dir, &themes).0, 0);

    fs::write(dir.join("figs/visits.csv"), "day,visits\n1,10\n2,13\n").unwrap();
    let (status, _, codes) = md(&dir, &["check", "page.md"]);
    assert_eq!((status, codes), (1, vec!["X003".to_owned()]));

    // A link that leads outside the tree is not followed.
    fs::remove_file(dir.join("figs/visits.csv")).unwrap();
    let outside = Path::new(env!("CARGO_TARGET_TMPDIR")).join("md-chart-outside.csv");
    fs::write(&outside, "day,visits\n1,10\n2,12\n").unwrap();
    std::os::unix::fs::symlink(&outside, dir.join("figs/visits.csv")).unwrap();
    fs::create_dir_all(dir.join(".git")).unwrap();
    let (_, _, codes) = md(&dir, &["check", "page.md"]);
    assert!(codes.contains(&"S020".to_owned()), "{codes:?}");
}
