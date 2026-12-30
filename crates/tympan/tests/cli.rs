//! The real binary: exit statuses, one JSON object on standard output, and files that are
//! written whole or not at all.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

#[path = "../../tympan-engine/tests/report_schema_support/mod.rs"]
mod report_schema_support;

const GOOD: &str = include_str!("../../../examples/boxes.toml");
/// A box fixed too narrow for its label.
const OVERFLOW: &str =
    "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"A label too long for it\"\nwidth = 40\n";
const EDGE: &str = "[figure]\nareas = \"a b\"\n[box.a]\nlabel = \"A\"\n[box.b]\nlabel = \"B\"\n\
                    [[edge]]\nfrom = \"a\"\nto = \"b\"\n";
/// An edge there is no route for.
const LOOP: &str = "[figure]\nareas = \"g\"\n[box.g]\nlabel = \"G\"\nareas = \"a\"\n[box.a]\nlabel = \"A\"\n\
     [[edge]]\nfrom = \"a\"\nto = \"g\"\n";
const BEFORE: &[u8] = b"what was there before";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// An empty directory for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(&dir).unwrap();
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

/// Standard output as the one report it must be.
fn report(stdout: &[u8]) -> Value {
    let text = std::str::from_utf8(stdout).unwrap();
    report_schema_support::validate(text).unwrap();
    serde_json::from_str(text).unwrap()
}

/// Runs and returns the exit status and the codes of the report.
fn codes(dir: &Path, arguments: &[&str]) -> (i32, Vec<String>) {
    let (status, stdout) = tympan(dir, arguments);
    let report = report(&stdout);
    let codes: Vec<String> = report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["code"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(report["ok"], Value::Bool(codes.is_empty()));
    if status != 0 {
        assert_eq!(report["artifacts"], Value::Array(Vec::new()));
    }
    (status, codes)
}

fn files_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn the_example_renders_to_the_golden_and_the_same_twice() {
    let dir = scratch("golden");
    let out = dir.join("boxes.svg");
    let arguments = ["render", "examples/boxes.toml", "-o", out.to_str().unwrap()];
    let (status, first) = tympan(&root(), &arguments);
    assert_eq!(status, 0);
    let parsed = report(&first);
    assert_eq!(parsed["ok"], Value::Bool(true));
    assert!(parsed.get("judged").is_none());
    assert_eq!(parsed["contrast"].as_array().unwrap().len(), 2);
    assert_eq!(parsed["contrast"][0]["theme"], "light");
    assert_eq!(parsed["contrast"][1]["theme"], "dark");
    assert_eq!(parsed["artifacts"][0]["format"], "svg");
    assert_eq!(parsed["artifacts"][0]["width"], parsed["canvas"]["width"]);
    let drawn = fs::read(&out).unwrap();
    let golden = include_bytes!("golden/boxes.svg");
    assert!(
        drawn == golden,
        "the SVG differs from the golden; read {} before replacing it",
        out.display()
    );
    let (_, second) = tympan(&root(), &arguments);
    assert_eq!(first, second);
    assert_eq!(fs::read(&out).unwrap(), drawn);
    assert_eq!(files_in(&dir), ["boxes.svg"]);

    // The built-in kit given as a directory draws the same bytes.
    let kit = root().join("kits/tympan");
    let mut with_kit = arguments.to_vec();
    with_kit.extend(["--kit", kit.to_str().unwrap()]);
    assert_eq!(tympan(&root(), &with_kit).0, 0);
    assert_eq!(fs::read(&out).unwrap(), drawn);
}

#[test]
fn a_failed_render_leaves_the_output_as_it_was() {
    let dir = scratch("failed");
    fs::write(dir.join("overflow.toml"), OVERFLOW).unwrap();
    fs::write(dir.join("broken.toml"), "[figure\n").unwrap();
    fs::write(dir.join("loop.toml"), LOOP).unwrap();
    fs::write(dir.join("good.toml"), EDGE).unwrap();
    fs::write(dir.join("out.svg"), BEFORE).unwrap();
    for (figure, status, code) in [
        ("overflow.toml", 1, "G004"),
        ("broken.toml", 2, "S002"),
        ("missing.toml", 2, "S018"),
        ("loop.toml", 1, "G012"),
    ] {
        let (got, found) = codes(&dir, &["render", figure, "-o", "out.svg"]);
        assert_eq!(got, status, "{figure}");
        assert!(found.iter().any(|c| c == code), "{figure}: {found:?}");
        assert_eq!(fs::read(dir.join("out.svg")).unwrap(), BEFORE, "{figure}");
        assert_eq!(codes(&dir, &["check", figure]).0, status, "{figure}");
    }
    let sepia = ["render", "good.toml", "-o", "out.svg", "--theme", "sepia"];
    assert_eq!(codes(&dir, &sepia), (2, vec!["K006".to_owned()]));
    assert_eq!(fs::read(dir.join("out.svg")).unwrap(), BEFORE);
    assert_eq!(codes(&dir, &["check", "good.toml"]), (0, Vec::new()));
    assert_eq!(
        files_in(&dir),
        [
            "broken.toml",
            "good.toml",
            "loop.toml",
            "out.svg",
            "overflow.toml"
        ]
    );
}

#[test]
fn the_output_is_never_the_source() {
    let dir = scratch("same");
    // Named so that it could be an output.
    fs::write(dir.join("figure.svg"), GOOD).unwrap();
    fs::create_dir(dir.join("sub")).unwrap();
    symlink("figure.svg", dir.join("link.svg")).unwrap();
    fs::hard_link(dir.join("figure.svg"), dir.join("hard.svg")).unwrap();
    let absolute = dir.join("figure.svg");
    for (source, out) in [
        ("figure.svg", "figure.svg"),
        ("figure.svg", "./sub/../figure.svg"),
        ("figure.svg", absolute.to_str().unwrap()),
        ("figure.svg", "link.svg"),
        ("figure.svg", "hard.svg"),
        ("link.svg", "figure.svg"),
    ] {
        let (status, found) = codes(&dir, &["render", source, "-o", out]);
        assert_eq!((status, found[0].as_str()), (2, "S019"), "{source} {out}");
        assert_eq!(fs::read_to_string(&absolute).unwrap(), GOOD);
    }
    assert!(dir.join("link.svg").is_symlink());
}

#[test]
fn an_output_that_cannot_be_written_is_a_report() {
    let dir = scratch("unwritable");
    fs::write(dir.join("good.toml"), GOOD).unwrap();
    fs::create_dir(dir.join("taken.svg")).unwrap();
    for out in ["taken.svg", "nowhere/out.svg"] {
        let (status, found) = codes(&dir, &["render", "good.toml", "-o", out]);
        assert_eq!((status, found[0].as_str()), (2, "S018"), "{out}");
    }
    assert_eq!(files_in(&dir), ["good.toml", "taken.svg"]);
}

#[test]
fn bad_arguments_are_a_report() {
    let dir = scratch("arguments");
    for arguments in [
        &[][..],
        &["draw"],
        &["render", "a.toml"],
        &["check", "a.toml", "--nope"],
        &["explain", "G999"],
    ] {
        let (status, found) = codes(&dir, arguments);
        assert_eq!(
            (status, found),
            (2, vec!["S019".to_owned()]),
            "{arguments:?}"
        );
    }
}

#[test]
fn explain_version_geometry_and_text() {
    let (status, out) = tympan(&root(), &["explain", "G004"]);
    let out = String::from_utf8(out).unwrap();
    assert_eq!(status, 0);
    assert!(out.starts_with("G004 label-overflow\n\n") && out.contains("never shortens a label"));

    let (status, out) = tympan(&root(), &["--version"]);
    // The version, then the commit when the build knew one.
    let version = format!("tympan {}", env!("CARGO_PKG_VERSION"));
    assert_eq!((status, out.starts_with(version.as_bytes())), (0, true));

    let arguments = ["check", "examples/boxes.toml", "--geometry"];
    let (status, out) = tympan(&root(), &arguments);
    assert_eq!(status, 0);
    let items = report(&out)["geometry"]["items"].clone();
    assert!(items.as_array().unwrap().iter().any(|i| i["id"] == "vault"));

    let arguments = ["check", "examples/boxes.toml", "--format", "text"];
    let (status, out) = tympan(&root(), &arguments);
    assert_eq!(status, 0);
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "examples/boxes.toml: ok, not clean, 0 error(s), 1 warning(s), canvas 558 x 245\n\
         contrast, light: text on a fill Lc 87.3 at the least ('drying.note'; needs Lc 80), \
         text on the paper Lc 103.3 ('figure.title'; needs Lc 50), \
         lines Lc 57.7 ('vegetables'; needs Lc 30)\n\
         contrast, dark: text on a fill Lc 83.4 at the least ('gardeners.note'; needs Lc 80), \
         text on the paper Lc 96.1 ('figure.title'; needs Lc 50), \
         lines Lc 37.2 ('flowers'; needs Lc 30)\n\
         reading:\n\
         \x20\x20row 1, left to right: Seed swaps, Drying and sorting, Seed vault (spans 2 rows)\n\
         \x20\x20row 2, left to right: Gardeners, Lending desk\n\
         \x20\x20Seed vault holds: Vegetables, Flowers\n\
         \x20\x20alone: Seed swaps, Drying and sorting, Gardeners, Lending desk, Vegetables, Flowers\n\n\
         warning W034 hollow-box at examples/boxes.toml:40:1\n\
         \x20\x20Box 'flowers' (112 by 42 units) is 85% empty (15% filled, limit 80% empty). No cure was found.\n"
    );
}

#[test]
fn an_edge_is_drawn_and_its_route_listed() {
    let dir = scratch("edge");
    fs::write(dir.join("edge.toml"), EDGE).unwrap();
    let arguments = ["render", "edge.toml", "-o", "edge.svg", "--geometry"];
    let (status, out) = tympan(&dir, &arguments);
    assert_eq!(status, 0);
    let geometry = report(&out)["geometry"].clone();
    // The route runs from border to border, on one level, though the drawn line stops under
    // its head.
    let routes = geometry["routes"].as_array().unwrap();
    assert_eq!(routes.len(), 1);
    assert_eq!(routes[0]["id"], "a>b");
    let points = routes[0]["points"].as_array().unwrap();
    assert_eq!(points.len(), 2);
    assert_eq!(points[0][1], points[1][1]);
    let items = geometry["items"].as_array().unwrap();
    let of = |id: &str| items.iter().filter(|i| i["id"] == id).count();
    assert_eq!((of("a>b"), of("a>b.mark")), (1, 1));
    let rect = |id: &str, field: &str| {
        let item = items.iter().find(|i| i["id"] == id).unwrap();
        item["rect"][field].as_f64().unwrap()
    };
    let x = |point: usize| points[point][0].as_f64().unwrap();
    assert_eq!(x(0), rect("a", "x") + rect("a", "width"));
    assert_eq!(x(1), rect("b", "x"));
}

/// A route is reported from border to border, whatever heads its line has: one straight, one
/// with bends, one from below, and one with a head only where it leaves.
#[test]
fn a_route_with_a_head_at_each_end_is_listed_from_border_to_border() {
    let fixture = "crates/tympan-engine/tests/fixtures/heads-at-both-ends.toml";
    let (status, out) = tympan(&root(), &["check", fixture, "--geometry"]);
    let report = report(&out);
    assert_eq!(status, 0, "{report}");
    let geometry = &report["geometry"];
    let number = |v: &serde_json::Value| v.as_f64().unwrap();
    let on_border = |id: &str, point: &serde_json::Value| {
        let items = geometry["items"].as_array().unwrap();
        let rect = &items.iter().find(|i| i["id"] == id).unwrap()["rect"];
        let (x, y) = (number(&point[0]), number(&point[1]));
        let (x0, y0) = (number(&rect["x"]), number(&rect["y"]));
        let (x1, y1) = (x0 + number(&rect["width"]), y0 + number(&rect["height"]));
        let across = x0 <= x && x <= x1 && (y == y0 || y == y1);
        across || y0 <= y && y <= y1 && (x == x0 || x == x1)
    };
    let ends = [
        ("straight", "desk", "shelf"),
        ("bent", "desk", "store"),
        ("upright", "store", "shelf"),
        ("leaving", "desk", "hall"),
    ];
    let routes = geometry["routes"].as_array().unwrap();
    assert_eq!(routes.len(), ends.len());
    for (id, from, to) in ends {
        let route = routes.iter().find(|r| r["id"] == id).unwrap();
        let points = route["points"].as_array().unwrap();
        assert!(on_border(from, &points[0]), "{id} leaves at {}", points[0]);
        let last = points.last().unwrap();
        assert!(on_border(to, last), "{id} arrives at {last}");
    }
}

/// The gallery figures draw completely, and no route steps by less than its bends can show.
#[test]
fn every_gallery_figure_is_drawn_without_tiny_jogs() {
    let mut files: Vec<_> = fs::read_dir(root().join("gallery/tympan"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    assert_eq!(files.len(), 11);
    for file in files {
        let path = format!("gallery/tympan/{file}");
        let (status, out) = tympan(&root(), &["check", &path, "--geometry"]);
        assert_eq!(status, 0, "{file}");
        for route in report(&out)["geometry"]["routes"].as_array().unwrap() {
            let points: Vec<(f64, f64)> = route["points"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap()))
                .collect();
            let inner = points
                .windows(2)
                .skip(1)
                .take(points.len().saturating_sub(3));
            for leg in inner {
                let length = (leg[0].0 - leg[1].0).abs() + (leg[0].1 - leg[1].1).abs();
                assert!(length >= 16.0, "{file}: {} steps {length}", route["id"]);
            }
        }
    }
}

/// At the page stated in the source, the check must give the PNG's exact finding and advice.
#[test]
fn carpark_fails_at_its_page_and_passes_at_the_width_named_or_at_twice_the_scale() {
    let dir = scratch("carpark");
    let name = "carpark.toml";
    let source = include_str!("../../tympan-engine/tests/fixtures/carpark.toml");
    fs::write(dir.join(name), source).unwrap();
    let checked = tympan(&dir, &["check", name]);
    assert_eq!(checked.0, 1);
    assert_eq!(
        checked,
        tympan(&dir, &["render", name, "-o", "f.png", "--width", "150"])
    );
    let failed = report(&checked.1);
    assert_eq!(
        failed["judged"],
        serde_json::json!([
            {"width_px":150,"scale":1,"theme":"light","ok":false},
            {"width_px":150,"scale":1,"theme":"dark","ok":false}
        ])
    );
    let diagnostics = failed["diagnostics"].as_array().unwrap();
    let finding = diagnostics
        .iter()
        .find(|d| d["code"] == "X002")
        .expect("X002 finding");
    assert!(
        finding["message"]
            .as_str()
            .unwrap()
            .ends_with("It passes 238 pixels wide."),
        "{finding}"
    );
    for (args, width, scale) in [(["--width", "238"], 238, 1), (["--scale", "2"], 150, 2)] {
        let (status, out) = tympan(&dir, &["check", name, args[0], args[1], "--theme", "dark"]);
        assert_eq!(status, 0);
        let passed = report(&out);
        assert_eq!(
            passed["judged"],
            serde_json::json!([
                {"width_px":width,"scale":scale,"theme":"dark","ok":true},
                {"width_px":width,"scale":scale,"theme":"light","ok":true}
            ])
        );
        assert_eq!(passed["contrast"][0]["theme"], "dark");
        assert_eq!(passed["contrast"][1]["theme"], "light");
        assert_eq!(passed["artifacts"], serde_json::json!([]));
    }
    assert_eq!(files_in(&dir), [name]);

    // Repairing a typo uncovers the same X002: the fix must not promise a passing run.
    fs::write(dir.join(name), source.replace("title =", "titl =")).unwrap();
    for (scale, passes) in [("1", false), ("2", true)] {
        let (status, out) = tympan(&dir, &["check", name, "--scale", scale]);
        assert_eq!(status, 2);
        let bad = report(&out);
        assert!(bad.get("judged").is_none());
        let fix = &bad["diagnostics"][0]["fixes"][0];
        assert_eq!(fix["result"]["ok"], passes, "{bad}");
        assert_eq!(fix["result"]["errors"], usize::from(!passes));
    }
}

#[test]
fn check_uses_the_default_page_or_rounds_the_target_as_a_png_width() {
    let dir = scratch("check-page");
    for (target, width) in [
        ("", 830),
        ("target = { width_px = 300.375 }", 300),
        ("target = { width_px = 300.5 }", 301),
    ] {
        let source = GOOD.replace("[figure]", &format!("[figure]\n{target}"));
        fs::write(dir.join("f.toml"), source).unwrap();
        let (status, out) = tympan(
            &dir,
            &["check", "f.toml", "--scale", "2", "--plan", "--upscale"],
        );
        let checked = report(&out);
        assert_eq!(status, 0, "{checked}");
        assert_eq!(checked["judged"][0]["width_px"], width);
        assert_eq!(checked["judged"][0]["scale"], 2);
        assert!(checked["plan"].is_object());
    }
}

#[test]
fn museum_ticket_fits_the_page_before_scaling_unless_asked_to_fill_it() {
    let dir = scratch("museum-ticket");
    fs::copy(
        root().join("gallery/tympan/03-museum-ticket.toml"),
        dir.join("f.toml"),
    )
    .unwrap();
    let run = |args: &[&str]| {
        let (status, out) = tympan(&dir, args);
        assert_eq!(status, 0, "{}", String::from_utf8_lossy(&out));
        report(&out)
    };
    let checked = run(&["check", "f.toml"]);
    assert_eq!(checked["canvas"]["width"], 485);
    assert_eq!(checked["judged"][0]["width_px"], 485);
    for (file, flag) in [
        ("f.png", "--width"),
        ("f.gif", "--width"),
        ("f.svg", "--snap-width"),
    ] {
        let mut args = vec!["render", "f.toml", "-o", file, flag, "830"];
        let fitted = run(&args);
        assert_eq!(fitted["artifacts"][0]["clamped_from"], 830);
        assert_eq!(fitted["artifacts"][0]["width"], 485);
        assert_eq!(fitted["judged"], checked["judged"]);
        args.push("--upscale");
        let filled = run(&args);
        assert_eq!(filled["artifacts"][0]["width"], 830);
        assert!(filled["artifacts"][0].get("clamped_from").is_none());
    }
    let mut args = vec![
        "render",
        "f.toml",
        "-o",
        "f.png",
        "--width",
        "830",
        "--scale",
        "2",
        "--transparent",
        "--themes",
        "light,dark",
    ];
    let both = run(&args);
    assert_eq!(
        both["judged"],
        serde_json::json!([
            {"width_px":485,"scale":2,"theme":"light","ok":true},
            {"width_px":485,"scale":2,"theme":"dark","ok":true}
        ])
    );
    assert_eq!(both["contrast"], checked["contrast"]);
    assert_eq!(both["artifacts"].as_array().unwrap().len(), 2);
    for a in both["artifacts"].as_array().unwrap() {
        assert_eq!(a["clamped_from"], 830);
        assert_eq!(a["width"], 970);
        let png = fs::read(dir.join(a["path"].as_str().unwrap())).unwrap();
        assert_eq!(png[16..20], 970_u32.to_be_bytes());
    }
    args.extend(["--format", "text"]);
    let (status, out) = tympan(&dir, &args);
    assert_eq!(status, 0);
    let text = String::from_utf8(out).unwrap();
    assert_eq!(
        text.matches("the figure is 485 wide; it was not enlarged to 830: add --upscale")
            .count(),
        1
    );
}

/// Apart from the file, a PNG and a check at the same width give identical reports,
/// including warnings, fixes, and any finding introduced by snapping.
fn parity(width: &str) {
    let dir = scratch(&format!("parity-{width}"));
    for folder in [
        "gallery/tympan",
        "gallery/showcase",
        "crates/tympan-engine/tests/fixtures",
        "crates/tympan-engine/tests/fixtures/accept",
        "crates/tympan-source/tests/fixtures/valid",
        "crates/tympan-source/tests/fixtures/sequence",
    ] {
        let mut judged = 0;
        for entry in fs::read_dir(root().join(folder)).unwrap() {
            let path = entry.unwrap().path();
            if !path.extension().is_some_and(|ext| ext == "toml") {
                continue;
            }
            let name = path.to_str().unwrap();
            let (status, out) = tympan(&dir, &["check", name, "--width", width, "--upscale"]);
            let checked = report(&out);
            let (drawn, out) = tympan(
                &dir,
                &["render", name, "--width", width, "-o", "f.png", "--upscale"],
            );
            let mut png = report(&out);
            assert_eq!(status, drawn, "{name} at {width}");
            assert_eq!(
                png["artifacts"].as_array().unwrap().len(),
                usize::from(status == 0)
            );
            png["artifacts"] = serde_json::json!([]);
            assert_eq!(checked, png, "{name} at {width}");
            if checked["judged"].is_array() {
                judged += 1;
                assert_eq!(checked["judged"][0]["width_px"].to_string(), width);
            } else {
                assert_ne!(status, 0, "{name} at {width}");
            }
        }
        assert!(judged > 0, "no figure snapped in {folder}");
    }
}

#[test]
fn check_and_render_agree_at_600() {
    parity("600");
}

#[test]
fn check_and_render_agree_at_830() {
    parity("830");
}

#[test]
fn check_and_render_agree_at_1200() {
    parity("1200");
}

#[test]
fn a_png_that_cannot_be_snapped_leaves_the_file_as_it_was() {
    let dir = scratch("png");
    fs::write(dir.join("f.toml"), GOOD).unwrap();
    fs::write(dir.join("f.png"), BEFORE).unwrap();
    for (width, code) in [("20000", "X001"), ("60", "X002")] {
        let (status, stdout) = tympan(
            &dir,
            &[
                "render",
                "f.toml",
                "-o",
                "f.png",
                "--width",
                width,
                "--upscale",
            ],
        );
        assert_eq!(status, 1, "{width}");
        assert_eq!(
            tympan(&dir, &["check", "f.toml", "--width", width, "--upscale"]).1,
            stdout
        );
        assert_eq!(report(&stdout)["diagnostics"][0]["code"], code, "{width}");
        assert_eq!(fs::read(dir.join("f.png")).unwrap(), BEFORE, "{width}");
    }
    let (status, stdout) = tympan(&dir, &["render", "f.toml", "-o", "f.png", "--width", "830"]);
    assert_eq!(status, 0);
    assert_eq!(report(&stdout)["ok"], true);
    assert!(fs::read(dir.join("f.png")).unwrap().starts_with(b"\x89PNG"));
}

#[test]
fn a_gif_is_written_and_listed_in_the_report() {
    let dir = scratch("gif");
    fs::write(dir.join("f.toml"), GOOD).unwrap();
    let (status, stdout) = tympan(&dir, &["render", "f.toml", "-o", "f.gif"]);
    assert_eq!(status, 0);
    let artifacts = report(&stdout)["artifacts"].clone();
    assert_eq!(artifacts.as_array().map(Vec::len), Some(1));
    assert_eq!(artifacts[0]["path"], "f.gif");
    assert_eq!(artifacts[0]["format"], "gif");
    assert!(fs::read(dir.join("f.gif")).unwrap().starts_with(b"GIF89a"));
}

/// The same file without the one line that paints the paper, and the report says so.
#[test]
fn a_picture_without_its_paper() {
    let dir = scratch("transparent");
    let out = dir.join("boxes.svg");
    let mut arguments = vec!["render", "examples/boxes.toml", "-o", out.to_str().unwrap()];
    arguments.push("--transparent");
    let (status, stdout) = tympan(&root(), &arguments);
    assert_eq!(status, 0);
    let entry = &report(&stdout)["artifacts"][0];
    assert_eq!(entry["paper"], "none");
    assert_eq!(entry["theme_paper"], "#ffffff");
    let golden = include_str!("golden/boxes.svg");
    let papers: Vec<&str> = golden
        .lines()
        .filter(|line| line.starts_with("<rect width="))
        .collect();
    assert_eq!(papers.len(), 1);
    let without = golden.replace(&format!("{}\n", papers[0]), "");
    assert_eq!(fs::read_to_string(&out).unwrap(), without);

    // With its paper a file says nothing of it.
    fs::write(dir.join("f.toml"), GOOD).unwrap();
    let (_, stdout) = tympan(&dir, &["render", "f.toml", "-o", "f.png"]);
    assert_eq!(report(&stdout)["artifacts"][0].get("paper"), None);
    let plain = fs::read(dir.join("f.png")).unwrap();

    // Each theme has its own paper to name. The colour type of a PNG is its byte 25.
    let themes = ["render", "f.toml", "-o", "f.png", "--themes", "light,dark"];
    let (status, stdout) = tympan(&dir, &[&themes[..], &["--transparent"]].concat());
    assert_eq!(status, 0);
    let artifacts = report(&stdout)["artifacts"].clone();
    let papers: Vec<_> = artifacts.as_array().unwrap().iter().collect();
    assert_eq!(papers.len(), 2);
    assert!(papers.iter().all(|a| a["paper"] == "none"));
    assert_ne!(papers[0]["theme_paper"], papers[1]["theme_paper"]);
    let clear = fs::read(dir.join("f.dark.png")).unwrap();
    assert_eq!((plain[25], clear[25]), (2, 6));

    // A GIF has no soft edges to give, and `md render` and `check` do not take the option.
    for refused in [
        &["render", "f.toml", "-o", "f.gif", "--transparent"][..],
        &["check", "f.toml", "--transparent"],
        &["md", "render", "f.md", "--transparent"],
    ] {
        let (status, found) = codes(&dir, refused);
        assert_eq!((status, found), (2, vec!["S019".to_owned()]), "{refused:?}");
    }
    assert!(!dir.join("f.gif").exists());
}

#[test]
fn check_compares_with_an_earlier_version_from_a_file_or_standard_input() {
    let dir = scratch("before");
    fs::write(dir.join("old.toml"), EDGE).unwrap();
    fs::write(
        dir.join("new.toml"),
        EDGE.replace("\"B\"", "\"Longer than B\""),
    )
    .unwrap();

    let (status, stdout) = tympan(&dir, &["check", "new.toml", "--before", "old.toml"]);
    let found = report(&stdout);
    assert_eq!(
        (status, &found["changes"]["same"]),
        (0, &Value::Bool(false))
    );
    assert_eq!(found["changes"]["source"][0]["path"], "box.b.label");

    let output = Command::new(env!("CARGO_BIN_EXE_tympan"))
        .args(["check", "old.toml", "--before", "-", "--format", "text"])
        .current_dir(&dir)
        .stdin(fs::File::open(dir.join("old.toml")).unwrap())
        .output()
        .unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("no changes against -"), "{text}");

    let (status, text) = tympan(
        &dir,
        &[
            "check", "new.toml", "--before", "old.toml", "--format", "text",
        ],
    );
    let text = String::from_utf8(text).unwrap();
    assert!(
        status == 0 && text.contains("source: box.b.label \"B\" -> "),
        "{text}"
    );

    assert_eq!(
        codes(&dir, &["check", "new.toml", "--before", "none.toml"]),
        (2, vec!["S023".to_owned()])
    );
}

/// A chart whose data is in `data.csv` beside it.
const CHARTED: &str = "[figure]\ntitle = \"T\"\nalt = \"A.\"\n[chart.c]\nx = \"m\"\n\
                       series = [{ column = \"v\" }]\ndata = \"data.csv\"\n";

fn text(dir: &Path, arguments: &[&str]) -> String {
    let (status, out) = tympan(dir, arguments);
    let out = String::from_utf8(out).unwrap();
    assert_eq!(status, 0, "{out}");
    out
}

#[test]
fn an_earlier_version_reads_the_data_and_the_kit_beside_it() {
    let dir = scratch("before-beside");
    for (folder, values, size) in [("old", "4", 14), ("new", "9", 18)] {
        let folder = dir.join(folder);
        fs::create_dir_all(folder.join("house")).unwrap();
        fs::create_dir_all(folder.join(".git")).unwrap();
        let csv = format!("m,v\n2026-01,3\n2026-02,{values}\n");
        fs::write(folder.join("data.csv"), csv).unwrap();
        let kit = format!(
            "kit = 1\nname = \"house\"\nextends = \"tympan\"\n[text.note]\nsize = {size}\n"
        );
        fs::write(folder.join("house/kit.toml"), kit).unwrap();
        let figure = CHARTED.replace("[figure]\n", "[figure]\nkit = \"house\"\n");
        fs::write(folder.join("figure.toml"), figure).unwrap();
    }
    let arguments = ["check", "new/figure.toml", "--before", "old/figure.toml"];
    let found = report(&tympan(&dir, &arguments).1);
    let chart = &found["changes"]["chart"];
    assert_eq!(chart["values"][0]["largest"]["before"], "4", "{found}");
    assert_eq!(chart["shared_files"], Value::Array(Vec::new()));
    // The ticks are set in each kit's own size.
    assert!(!found["changes"]["resized"].as_array().unwrap().is_empty());
}

#[test]
fn a_data_file_of_both_versions_is_said_to_be_one() {
    let dir = scratch("before-shared");
    fs::write(dir.join("data.csv"), "m,v\n2026-01,3\n2026-02,4\n").unwrap();
    fs::write(dir.join("figure.toml"), CHARTED).unwrap();
    fs::write(dir.join("old.toml"), CHARTED).unwrap();
    let line = "data: data.csv is the same file for both versions, as it is now";
    let arguments = ["check", "figure.toml", "--before", "old.toml"];
    let found = report(&tympan(&dir, &arguments).1);
    assert_eq!(found["changes"]["chart"]["shared_files"][0], "data.csv");
    let said = text(&dir, &[&arguments[..], &["--format", "text"]].concat());
    assert!(
        said.contains("no changes against old.toml") && said.contains(line),
        "{said}"
    );
    // A link to the file is the same file; a copy of it is another.
    fs::create_dir_all(dir.join("linked")).unwrap();
    fs::create_dir_all(dir.join("copied")).unwrap();
    symlink("../data.csv", dir.join("linked/data.csv")).unwrap();
    fs::copy(dir.join("data.csv"), dir.join("copied/data.csv")).unwrap();
    for (folder, shared) in [("linked", true), ("copied", false)] {
        fs::write(dir.join(folder).join("old.toml"), CHARTED).unwrap();
        let before = format!("{folder}/old.toml");
        let said = text(
            &dir,
            &[
                "check",
                "figure.toml",
                "--before",
                &before,
                "--format",
                "text",
            ],
        );
        assert_eq!(said.contains(line), shared, "{folder}: {said}");
    }
    // Data written in the figure is no file.
    let written = CHARTED.replace(
        "data = \"data.csv\"",
        "[chart.c.data]\nm = [\"2026-01\"]\nv = [3]",
    );
    fs::write(dir.join("written.toml"), written).unwrap();
    let said = text(
        &dir,
        &[
            "check",
            "written.toml",
            "--before",
            "written.toml",
            "--format",
            "text",
        ],
    );
    assert!(!said.contains("same file"), "{said}");
}

#[test]
fn a_command_prints_its_help_and_succeeds() {
    let (status, out) = tympan(&root(), &["render", "--help"]);
    let out = String::from_utf8(out).unwrap();
    assert_eq!(status, 0);
    assert!(out.starts_with("usage: tympan render FIGURE"), "{out}");
    let (status, out) = tympan(&root(), &["check", "--help"]);
    let out = String::from_utf8(out).unwrap();
    assert_eq!(status, 0);
    assert!(
        out.contains("--width PX") && out.contains("--scale N"),
        "{out}"
    );
    let (status, out) = tympan(&root(), &["check", "--snap-width", "830"]);
    let report = report(&out);
    assert_eq!(status, 2);
    let message = report["diagnostics"][0]["message"].as_str().unwrap();
    assert!(message.contains("an option of render"), "{message}");
}

/// What an exception excuses is in the text report: in its first line and in its body.
#[test]
fn the_text_report_says_what_was_excused() {
    let arguments = ["check", "examples/overrides/allow.toml", "--format", "text"];
    let said = text(&root(), &arguments);
    let first =
        "examples/overrides/allow.toml: ok, not clean, 0 error(s), 1 warning(s), 1 excused, canvas";
    assert!(said.starts_with(first), "{said}");
    let entry = "\nexcused G003 box-overlap at examples/overrides/allow.toml:8:10\n  Box 'till'";
    assert!(said.contains(entry), "{said}");
    assert!(
        said.ends_with("\n  reason: The two counters stand close on purpose.\n"),
        "{said}"
    );

    let dir = scratch("excused-md");
    let figure = fs::read_to_string(root().join("examples/overrides/allow.toml")).unwrap();
    fs::write(dir.join("close.toml"), figure).unwrap();
    fs::write(dir.join("page.md"), "<!-- tympan: close.toml -->\n").unwrap();
    text(&dir, &["md", "render", "page.md"]);
    let said = text(&dir, &["md", "check", "page.md", "--format", "text"]);
    assert!(
        said.starts_with("ok, 0 error(s), 1 warning(s), 1 excused\n"),
        "{said}"
    );
    assert!(said.contains("\nexcused G003 box-overlap at "), "{said}");
    assert!(
        said.contains("reason: The two counters stand close on purpose."),
        "{said}"
    );
}

/// A figure with a meant crossing passes `--deny-warnings`, says so, and fails again when the
/// crossing goes away.
#[test]
fn an_accepted_warning_passes_deny_warnings_until_it_goes_away() {
    let dir = scratch("accepted");
    let source = "\
[figure]
areas = \"\"\"
. n .
w . e
. s .
\"\"\"
[box.n]
label = \"North\"
[box.s]
label = \"South\"
[box.w]
label = \"West\"
[box.e]
label = \"East\"
[[edge]]
from = \"n\"
to = \"s\"
[[edge]]
from = \"w\"
to = \"e\"
[[allow]]
code = \"W001\"
items = [\"n>s\", \"w>e\"]
reason = \"Meant, for this test.\"
";
    let (without, _) = source.split_once("[[allow]]").unwrap();
    let parted = source
        .replace("to = \"s\"", "to = \"e\"")
        .replace("to = \"e\"\n[[allow]]", "to = \"s\"\n[[allow]]");
    let arguments = ["check", "f.toml", "--deny-warnings", "--format", "text"];
    for (figure, status, first) in [
        (
            source,
            0,
            "f.toml: ok, 0 error(s), 0 warning(s), 1 excused, ",
        ),
        (without, 1, "f.toml: ok, 0 error(s), 1 warning(s), "),
        (
            parted.as_str(),
            1,
            "f.toml: failed, 1 error(s), 0 warning(s), ",
        ),
    ] {
        fs::write(dir.join("f.toml"), figure).unwrap();
        let (had, out) = tympan(&dir, &arguments);
        let out = String::from_utf8(out).unwrap();
        assert_eq!(had, status, "{out}");
        assert!(out.starts_with(first), "{out}");
    }
}

/// `check` says how many frames a figure with `reveal` has.
#[test]
fn check_says_how_many_frames() {
    let dir = scratch("frames");
    fs::write(
        dir.join("f.toml"),
        include_str!("../../../examples/frames.toml"),
    )
    .unwrap();
    let (status, out) = tympan(&dir, &["check", "f.toml", "--format", "text"]);
    let out = String::from_utf8(out).unwrap();
    assert_eq!(status, 0, "{out}");
    assert!(
        out.starts_with("f.toml: ok, not clean, 0 error(s), 1 warning(s), 5 frame(s), canvas "),
        "{out}"
    );
}

/// `--frames` writes `f.1.png` on and no `f.png`; the last is the plain render, byte for byte,
/// for a PNG, an SVG and a snapped SVG, in one theme and in two.
#[test]
fn render_frames_writes_one_file_to_each() {
    let dir = scratch("render-frames");
    fs::write(
        dir.join("f.toml"),
        include_str!("../../../examples/frames.toml"),
    )
    .unwrap();
    let ran = |arguments: &str| {
        let arguments: Vec<&str> = arguments.split(' ').collect();
        let (status, out) = tympan(&dir, &arguments);
        (status, String::from_utf8(out).unwrap())
    };
    let read = |name: &str| fs::read(dir.join(name)).unwrap();
    for (kind, more) in [
        ("png", ""),
        ("svg", ""),
        ("svg", " --snap-width 700"),
        ("png", " --transparent"),
    ] {
        let (status, out) = ran(&format!("render f.toml -o a.{kind} --frames{more}"));
        assert_eq!(status, 0, "{out}");
        for n in 1..=5 {
            assert!(out.contains(&format!("\"a.{n}.{kind}\"")), "{out}");
        }
        assert!(!dir.join(format!("a.{kind}")).exists(), "{kind}{more}");
        assert_eq!(ran(&format!("render f.toml -o b.{kind}{more}")).0, 0);
        assert_eq!(read(&format!("a.5.{kind}")), read(&format!("b.{kind}")));
        assert_ne!(read(&format!("a.4.{kind}")), read(&format!("a.5.{kind}")));
    }

    let (status, out) = ran("render f.toml -o t.svg --frames --themes light,dark --format text");
    assert_eq!(status, 0, "{out}");
    assert_eq!(ran("render f.toml -o u.svg --themes light,dark").0, 0);
    for theme in ["light", "dark"] {
        for n in 1..=5 {
            assert!(out.contains(&format!("wrote t.{theme}.{n}.svg\n")), "{out}");
        }
        let (stepped, plain) = (format!("t.{theme}.5.svg"), format!("u.{theme}.svg"));
        assert_eq!(read(&stepped), read(&plain), "{theme}");
    }
}

/// A figure without `reveal` has one frame. A run that fails writes none of them, and frames go
/// to SVG and PNG only.
#[test]
fn render_frames_of_one_frame_and_of_none() {
    let dir = scratch("render-one-frame");
    let stepped = include_str!("../../../examples/frames.toml");
    let plain: String = stepped
        .lines()
        .filter(|line| !line.starts_with("reveal"))
        .map(|line| format!("{line}\n"))
        .collect();
    fs::write(dir.join("p.toml"), &plain).unwrap();
    fs::write(
        dir.join("f.toml"),
        stepped.replace("reveal = 5", "reveal = 9"),
    )
    .unwrap();
    let ran = |arguments: &str| {
        let arguments: Vec<&str> = arguments.split(' ').collect();
        let (status, out) = tympan(&dir, &arguments);
        (status, String::from_utf8(out).unwrap())
    };
    let written = || {
        let entries = fs::read_dir(&dir).unwrap();
        let mut names: Vec<String> = entries
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    };
    assert_eq!(ran("render f.toml -o a.png --frames").0, 2);
    for refused in [
        "render p.toml -o a.gif --frames",
        "render p.toml -o a.png --frames --before p.toml",
    ] {
        let (status, out) = ran(refused);
        assert!(status == 2 && out.contains("S019"), "{out}");
    }
    assert_eq!(written(), ["f.toml", "p.toml"]);
    assert_eq!(ran("render p.toml -o a.png --frames").0, 0);
    assert_eq!(written(), ["a.1.png", "f.toml", "p.toml"]);
    // A directory in the way of the second file: none is written.
    fs::write(dir.join("f.toml"), stepped).unwrap();
    fs::create_dir(dir.join("c.2.png")).unwrap();
    let (status, out) = ran("render f.toml -o c.png --frames");
    assert!(status == 2 && out.contains("S018"), "{out}");
    assert_eq!(written(), ["a.1.png", "c.2.png", "f.toml", "p.toml"]);
}

#[test]
fn reading_text_matches_fixtures_and_respects_twelve_line_cap() {
    let reading_block = |path: &str| {
        let out = text(&root(), &["check", path, "--format", "text"]);
        let (_, rest) = out.split_once("reading:\n").expect(&out);
        let lines: Vec<&str> = rest
            .lines()
            .take_while(|line| line.starts_with("  "))
            .collect();
        lines.join("\n")
    };

    let print = reading_block("crates/tympan-engine/tests/fixtures/reading-print.toml");
    assert_eq!(
        print,
        "  row 1, left to right: Orders, Proof, Press\n\
         \x20\x20row 2: Paper, under Press\n\
         \x20\x20Orders -> Proof \"files\", straight\n\
         \x20\x20Proof -> Press, straight\n\
         \x20\x20Paper -> Press, straight up\n\
         \x20\x20Proof -> Orders \"needs changes\", round below\n\
         \x20\x202 of 4 lines run right or down; 0 cross"
    );

    let rev = reading_block("crates/tympan-engine/tests/fixtures/reading-print-reversed.toml");
    assert_eq!(
        rev,
        "  row 1, left to right: Orders, Proof, Press\n\
         \x20\x20row 2: Paper, under Press\n\
         \x20\x20Orders -> Proof \"files\", straight\n\
         \x20\x20Proof -> Press, straight\n\
         \x20\x20Paper -> Press, straight up\n\
         \x20\x20Orders -> Proof \"needs changes\", round below\n\
         \x20\x203 of 4 lines run right or down; 0 cross"
    );

    let container = reading_block("crates/tympan-engine/tests/fixtures/reading-container.toml");
    assert!(
        container.contains("  Bee yard holds: Hives, Full frames"),
        "{container}"
    );
    assert!(
        container.contains("  row 1, left to right: Bee yard, Honey shed"),
        "{container}"
    );

    let thirty = reading_block("crates/tympan-engine/tests/fixtures/reading-30-lines.toml");
    let count = thirty.lines().count();
    assert!(
        count <= 12,
        "reading exceeded 12 lines ({count}):\n{thirty}"
    );
    assert!(
        thirty.contains("30 lines;") && thirty.contains("--format json lists them"),
        "{thirty}"
    );
}

#[test]
fn timeline_check_before_reports_self_moved_and_unnamed_changes() {
    let base = "crates/tympan-engine/tests/fixtures/timeline-before-base.toml";
    let moved = "crates/tympan-engine/tests/fixtures/timeline-before-moved.toml";
    let added = "crates/tympan-engine/tests/fixtures/timeline-before-added-removed.toml";

    let self_out = text(
        &root(),
        &["check", base, "--before", base, "--format", "text"],
    );
    assert!(
        self_out.contains("reading:\n  timeline; lanes: Bakers, Fitters, Shop;"),
        "{self_out}"
    );
    assert!(
        self_out.contains(&format!("no changes against {base}")),
        "{self_out}"
    );

    let moved_out = text(
        &root(),
        &["check", moved, "--before", base, "--format", "text"],
    );
    assert!(
        moved_out.contains("second: to 2027-03-12 -> 2027-03-19"),
        "{moved_out}"
    );
    assert!(
        moved_out.contains("(matched by lane, label and order)"),
        "{moved_out}"
    );

    let added_out = text(
        &root(),
        &["check", added, "--before", base, "--format", "text"],
    );
    assert!(added_out.contains("new items: clean"), "{added_out}");
    assert!(added_out.contains("items gone: first"), "{added_out}");
    assert!(
        added_out.contains("matched without id (by lane, label and order):"),
        "{added_out}"
    );
}

#[test]
fn reading_rules_text_verdict_and_exit_status_for_check_and_markdown() {
    let dir = scratch("reading-rules-cli");

    // Promoted reading rule (W022): exit status 1, `failed, not clean`.
    let dup = include_str!("../../tympan-engine/tests/fixtures/w022-duplicate-edge.toml");
    fs::write(dir.join("dup.toml"), dup).unwrap();
    let (status, out) = tympan(&dir, &["check", "dup.toml", "--format", "text"]);
    let out = String::from_utf8(out).unwrap();
    assert_eq!(status, 1, "{out}");
    assert!(
        out.starts_with("dup.toml: failed, not clean, 0 error(s), 1 warning(s), canvas "),
        "{out}"
    );

    // Promoted reading rule excused with `max`: exit status 0, `ok, not clean, ..., 1 excused`.
    let excused = include_str!("../../tympan-engine/tests/fixtures/accept/w022.toml");
    fs::write(dir.join("excused.toml"), excused).unwrap();
    let (status, out) = tympan(&dir, &["check", "excused.toml", "--format", "text"]);
    let out = String::from_utf8(out).unwrap();
    assert_eq!(status, 0, "{out}");
    assert!(
        out.starts_with(
            "excused.toml: ok, not clean, 0 error(s), 0 warning(s), 1 excused, canvas "
        ),
        "{out}"
    );

    // Unpromoted reading rule (W025): exit status 0, `ok, not clean`.
    let crowded = include_str!("../../tympan-engine/tests/fixtures/w025-crowded-side.toml");
    fs::write(dir.join("crowded.toml"), crowded).unwrap();
    let (status, out) = tympan(&dir, &["check", "crowded.toml", "--format", "text"]);
    let out = String::from_utf8(out).unwrap();
    assert_eq!(status, 0, "{out}");
    assert!(
        out.starts_with("crowded.toml: ok, not clean, 0 error(s), ")
            && out.contains("warning W025 crowded-side"),
        "{out}"
    );

    // Markdown check with a figure blocked by W022: exit status 1 (not 2) and ok = false.
    let dup_with_alt = format!(
        "[figure]\nalt = \"Dup\"\n{}",
        dup.trim_start_matches("[figure]\n")
    );
    fs::write(dir.join("md-dup.toml"), dup_with_alt).unwrap();
    fs::write(dir.join("page.md"), "<!-- tympan: md-dup.toml -->\n").unwrap();
    let (status, out) = tympan(&dir, &["md", "render", "page.md"]);
    let parsed: Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(status, 1, "{parsed}");
    assert_eq!(parsed["ok"], Value::Bool(false), "{parsed}");
}

#[test]
fn selectable_text_writes_real_text_with_embedded_woff2_and_refuses_raster() {
    let dir = scratch("selectable-text");
    let source = r#"[figure]
title = "Pipeline with `code` and **bold**"
alt = "Two boxes connected by an edge."
areas = "a b"

[box.a]
label = "Parse `src/main.rs`\n*strict* mode"

[box.b]
label = "**Emit** `WOFF2`"

[[edge]]
from = "a"
to = "b"
label = "`ok`"
"#;
    fs::write(dir.join("f.toml"), source).unwrap();

    let (status, out) = tympan(
        &dir,
        &["render", "f.toml", "-o", "a.svg", "--selectable-text"],
    );
    assert_eq!(status, 0, "{}", String::from_utf8_lossy(&out));
    let (status2, out2) = tympan(
        &dir,
        &["render", "f.toml", "-o", "b.svg", "--selectable-text"],
    );
    assert_eq!(status2, 0, "{}", String::from_utf8_lossy(&out2));
    let svg_a = fs::read_to_string(dir.join("a.svg")).unwrap();
    let svg_b = fs::read_to_string(dir.join("b.svg")).unwrap();
    assert_eq!(svg_a, svg_b, "selectable SVG must be deterministic");
    assert!(svg_a.contains("<style>\n@font-face{"), "{svg_a}");
    assert!(svg_a.contains("data:font/woff2;base64,"), "{svg_a}");
    assert!(svg_a.contains("<text "), "{svg_a}");
    assert!(!svg_a.contains("<use "), "{svg_a}");
    assert!(svg_a.contains("src/main.rs"), "{svg_a}");
    assert!(svg_a.contains("WOFF2"), "{svg_a}");

    // Works with --snap-width, --transparent, and --themes light,dark.
    for args in [
        &[
            "render",
            "f.toml",
            "-o",
            "snapped.svg",
            "--selectable-text",
            "--snap-width",
            "830",
        ][..],
        &[
            "render",
            "f.toml",
            "-o",
            "bare.svg",
            "--selectable-text",
            "--transparent",
        ][..],
        &[
            "render",
            "f.toml",
            "-o",
            "pair.svg",
            "--selectable-text",
            "--themes",
            "light,dark",
        ][..],
    ] {
        let (st, stdout) = tympan(&dir, args);
        assert_eq!(st, 0, "{args:?}: {}", String::from_utf8_lossy(&stdout));
    }
    assert!(
        fs::read_to_string(dir.join("pair.dark.svg"))
            .unwrap()
            .contains("data:font/woff2;base64,")
    );

    // Refused with S019 on raster outputs.
    for args in [
        &["render", "f.toml", "-o", "out.png", "--selectable-text"][..],
        &["render", "f.toml", "-o", "out.gif", "--selectable-text"][..],
    ] {
        let (st, stdout) = tympan(&dir, args);
        let text = String::from_utf8_lossy(&stdout);
        assert!(st == 2 && text.contains("S019"), "{args:?}: {text}");
    }
}

#[test]
fn check_emits_texts_on_parsed_figures_and_omits_on_parse_error() {
    let dir = scratch("texts_cli");
    let source = r#"[figure]
title = "Seed curation"
alt = "Incoming packets are checked and filed into vault A."
areas = "pipeline vault_a"

edges = '''
pipeline.verify -> vault_a : "curate"
'''

[box.pipeline]
label = "Intake"
footer = "daily batch"
slots = '''
validate: "Schema check" [meta = "sync"]
verify: "Germination test"
... 2 more stages
'''

[box.vault_a]
"#;
    fs::write(dir.join("pipeline.toml"), source).unwrap();
    let (status, out) = tympan(&dir, &["check", "pipeline.toml"]);
    assert_eq!(status, 0, "{}", String::from_utf8_lossy(&out));
    let report: serde_json::Value = serde_json::from_slice(&out).unwrap();
    let texts = report["texts"].as_array().expect("texts array");
    assert!(texts.iter().any(|t| {
        t["text"] == "Schema check"
            && t["role"] == "slot.label"
            && t["subject"] == "pipeline.validate"
            && t["path"] == "box.pipeline.slots"
            && t["line"] == 14
            && t["column"] == 11
    }));
    assert!(texts.iter().any(|t| {
        t["text"] == "Vault a"
            && t["role"] == "box.label"
            && t["subject"] == "vault_a"
            && t["path"] == "box.vault_a"
            && t["fallback"] == true
    }));

    // Geometry error (G004) still includes `texts`.
    let broken =
        "[figure]\nareas = \"a\"\n\n[box.a]\nlabel = \"Much too wide for fixed box\"\nwidth = 30\n";
    fs::write(dir.join("broken.toml"), broken).unwrap();
    let (st_g, out_g) = tympan(&dir, &["check", "broken.toml"]);
    assert_eq!(st_g, 1);
    let rep_g: serde_json::Value = serde_json::from_slice(&out_g).unwrap();
    assert!(rep_g["texts"].as_array().is_some_and(|a| !a.is_empty()));

    // Parse error (S002) omits `texts`.
    fs::write(dir.join("syntax.toml"), "[figure\n").unwrap();
    let (st_s, out_s) = tympan(&dir, &["check", "syntax.toml"]);
    assert_eq!(st_s, 2);
    let rep_s: serde_json::Value = serde_json::from_slice(&out_s).unwrap();
    assert!(rep_s.get("texts").is_none());
}
