//! `schema/figure-v1.json` and `schema/kit-v1.json` say what the readers read.
//!
//! The keys of each table are asked of the binary: a key it does not know is answered with the
//! ones it does, and those must be the schema's, no more and no fewer. So a key added to a
//! reader fails here until it has its line in the schema, and every table of a schema must be
//! asked about. Every figure and kit in the repository that reads is validated as well.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

#[path = "../../tympan-engine/tests/report_schema_support/mod.rs"]
#[expect(
    dead_code,
    reason = "the report's own schema and validator are not asked here"
)]
mod report_schema_support;

const FIGURE: &str = include_str!("../../../schema/figure-v1.json");
const KIT: &str = include_str!("../../../schema/kit-v1.json");

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn tympan(dir: &Path, arguments: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_tympan"))
        .args(arguments)
        .current_dir(dir)
        .output()
        .unwrap();
    String::from_utf8(output.stdout).unwrap()
}

/// The keys the reader lists at the unknown key `zz` of the table at `path`.
fn read_keys(report: &str, path: &str) -> BTreeSet<String> {
    let report: Value = serde_json::from_str(report).unwrap();
    let wanted = format!("{path}{}zz", if path.is_empty() { "" } else { "." });
    let found = report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["subjects"][0]["path"] == wanted.as_str())
        .unwrap_or_else(|| panic!("nothing at {wanted}: {report}"));
    let message = found["message"].as_str().unwrap();
    let (_, keys) = message.split_once("Valid keys: ").expect(message);
    assert!(!keys.contains(" more"), "the list is cut short: {message}");
    keys.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// The keys of the table a schema gives at `pointer`.
fn schema_keys(schema: &Value, pointer: &str) -> BTreeSet<String> {
    let table = schema.pointer(pointer).expect(pointer);
    assert_eq!(
        table["additionalProperties"],
        Value::Bool(false),
        "{pointer}"
    );
    let properties = table["properties"].as_object().expect(pointer);
    properties.keys().cloned().collect()
}

/// Every table of a schema that has a fixed set of keys, by its pointer.
fn tables(value: &Value, at: &str, out: &mut BTreeSet<String>) {
    if value["additionalProperties"] == Value::Bool(false) {
        out.insert(at.to_owned());
    }
    match value {
        Value::Object(map) => {
            for (key, inner) in map {
                tables(inner, &format!("{at}/{}", key.replace('~', "~0")), out);
            }
        }
        Value::Array(items) => {
            for (i, inner) in items.iter().enumerate() {
                tables(inner, &format!("{at}/{i}"), out);
            }
        }
        _ => {}
    }
}

#[test]
fn the_figure_schema_has_the_keys_the_reader_reads() {
    let dir = scratch("schema-figure");
    let boxes = "zz = 1\n[figure]\nareas = \"g b\"\nzz = 1\ntarget = { zz = 1 }\n\
                 [box.g]\nlabel = \"G\"\nareas = \"a\"\nzz = 1\n[box.a]\nlabel = \"A\"\n\
                 [box.b]\nlabel = \"B\"\nalign_with = { zz = 1 }\n[[edge]]\nfrom = \"a\"\nto = \"b\"\nzz = 1\n\
                 [zone.z]\nover = [\"a\"]\nzz = 1\n\
                 [callout.c]\nto = \"a\"\nside = \"s\"\nlabel = \"C\"\nzz = 1\n\
                 [[key]]\nlabel = \"K\"\ncolor = \"blue\"\nzz = 1\n\
                 [[allow]]\nzz = 1\n";
    let key_card = "[figure]\nareas = \"a key\"\n[box.a]\nlabel = \"A\"\n\
                    [key]\ntitle = \"K\"\nzz = 1\n[[key.entry]]\nlabel = \"E\"\ncolor = \"blue\"\n";
    fs::write(dir.join("key_card.toml"), key_card).unwrap();
    let chart = "[figure]\ntitle = \"T\"\nzz = 1\n[chart.c]\nkind = \"KIND\"\nzz = 1\n\
                 x = { column = \"k\", zz = 1 }\ny = { zz = 1 }\n\
                 series = [{ column = \"v\", zz = 1 }]\nlines = [{ y = 1, zz = 1 }]\n\
                 bands = [{ y = [0, 1], zz = 1 }]\nmarks = [{ x = 1, label = \"m\", zz = 1 }]\n\
                 [chart.c.data]\nk = [1, 2]\nv = [1, 2]\n";
    fs::write(dir.join("boxes.toml"), boxes).unwrap();
    fs::write(dir.join("line.toml"), chart.replace("KIND", "line")).unwrap();
    fs::write(dir.join("bar.toml"), chart.replace("KIND", "bar")).unwrap();
    fs::write(dir.join("area.toml"), chart.replace("KIND", "area")).unwrap();
    fs::write(dir.join("scatter.toml"), chart.replace("KIND", "scatter")).unwrap();
    let sequence =
        "zz = 1\n[figure]\nzz = 1\n[sequence]\nlifelines = [\"a\"]\nsteps = \"\"\nzz = 1\n";
    fs::write(dir.join("sequence.toml"), sequence).unwrap();
    let timeline = "[figure]\ntitle = \"T\"\nzz = 1\n[chart.c]\nkind = \"timeline\"\nzz = 1\n\
                    lanes = [{ name = \"a\", zz = 1 }]\nx = { zz = 1 }\n\
                    spans = [{ zz = 1 }]\npoints = [{ zz = 1 }]\n\
                    lines = [{ x = 1, zz = 1 }]\nbands = [{ x = [1, 2], zz = 1 }]\n";
    fs::write(dir.join("timeline.toml"), timeline).unwrap();
    let heatmap = "[figure]\ntitle = \"T\"\nzz = 1\n[chart.c]\nkind = \"heatmap\"\nzz = 1\n\
                   x = \"h\"\ny = \"d\"\nvalue = \"v\"\n\
                   data = [{ d = \"Mon\", h = \"06:00\", v = 1 }]\n";
    fs::write(dir.join("heatmap.toml"), heatmap).unwrap();
    let waffle = "[figure]\ntitle = \"T\"\nzz = 1\n[chart.c]\nkind = \"waffle\"\nzz = 1\n\
                  parts = [{ label = \"A\", count = 10, zz = 1 }]\n";
    fs::write(dir.join("waffle.toml"), waffle).unwrap();
    // The tables of an import, of a heading, and of what a figure or a pack declares.
    let declared = "[figure]\nareas = \"a\"\nimports = [{ path = \"editorial\", zz = 1 }]\n\
                    [box.a]\nareas = \"b\"\nheading = { zz = 1 }\n[box.b]\n\
                    [preset.p]\nzz = 1\n[shape.s]\nzz = 1\nports = { zz = 1 }\n\
                    path = \"M 0 0 L {W} 0 L {W} {H} Z\"\n";
    fs::write(dir.join("declared.toml"), declared).unwrap();
    for kind in ["nine_slice", "extruded", "proportional"] {
        let sized = format!(
            "[figure]\nareas = \"a\"\n[box.a]\n[shape.s]\nsizing = {{ kind = \"{kind}\", zz = 1 }}\n\
             path = \"M 0 0 L {{W}} 0 L {{W}} {{H}} Z\"\n"
        );
        fs::write(dir.join(format!("{kind}.toml")), sized).unwrap();
    }
    fs::write(dir.join("pack.toml"), "pack = 1\nzz = 1\n").unwrap();
    let packed = "[figure]\nareas = \"a\"\nimports = [\"pack.toml\"]\n[box.a]\n";
    fs::write(dir.join("packed.toml"), packed).unwrap();
    let declared = tympan(&dir, &["check", "declared.toml"]);
    let packed = tympan(&dir, &["check", "packed.toml"]);
    let timeline = tympan(&dir, &["check", "timeline.toml"]);
    let heatmap = tympan(&dir, &["check", "heatmap.toml"]);
    let waffle = tympan(&dir, &["check", "waffle.toml"]);
    let key_card = tympan(&dir, &["check", "key_card.toml"]);
    let [boxes, line, bar, area, scatter, sequence] =
        ["boxes", "line", "bar", "area", "scatter", "sequence"]
            .map(|f| tympan(&dir, &["check", &format!("{f}.toml")]));
    let schema: Value = serde_json::from_str(FIGURE).unwrap();
    let keys = |pointer: &str| schema_keys(&schema, pointer);

    // The top of a figure of each kind is one table of the schema.
    let mut top = read_keys(&boxes, "");
    let charts = "[figure]\ntitle = \"T\"\nzz = 1\n[chart.c]\n";
    fs::write(dir.join("top.toml"), format!("zz = 1\n{charts}")).unwrap();
    top.extend(read_keys(&tympan(&dir, &["check", "top.toml"]), ""));
    top.extend(read_keys(&sequence, ""));
    assert_eq!(top, keys(""));
    assert_eq!(read_keys(&sequence, "sequence"), keys("/$defs/sequence"));
    let mut figure = read_keys(&boxes, "figure");
    figure.extend(read_keys(&line, "figure"));
    assert_eq!(figure, keys("/$defs/figure"));
    assert_eq!(
        read_keys(&boxes, "figure.target"),
        keys("/$defs/figure/properties/target")
    );
    assert_eq!(read_keys(&boxes, "box.g"), keys("/$defs/box"));
    assert_eq!(
        read_keys(&boxes, "box.b.align_with"),
        keys("/$defs/box/properties/align_with")
    );
    assert_eq!(read_keys(&boxes, "edge[0]"), keys("/$defs/edge"));
    assert_eq!(read_keys(&boxes, "zone.z"), keys("/$defs/zone"));
    assert_eq!(read_keys(&boxes, "callout.c"), keys("/$defs/callout"));
    assert_eq!(read_keys(&boxes, "key[0]"), keys("/$defs/key"));
    assert_eq!(read_keys(&key_card, "key"), keys("/$defs/key_card"));
    assert_eq!(
        read_keys(&boxes, "allow[0]"),
        keys("/properties/allow/items")
    );
    let mut chart = read_keys(&line, "chart.c");
    let bars = read_keys(&bar, "chart.c");
    let areas = read_keys(&area, "chart.c");
    assert!(areas.is_subset(&bars.union(&chart).cloned().collect()));
    for only_bars in bars.difference(&chart) {
        let note = &schema["$defs"]["chart"]["properties"][only_bars]["description"];
        let said = if areas.contains(only_bars) {
            "Bar and area charts only"
        } else {
            "Bar charts only"
        };
        assert_eq!(note, said, "{only_bars}");
    }
    let points = read_keys(&scatter, "chart.c");
    let only: Vec<_> = points.difference(&chart).collect();
    assert_eq!(only, ["names"]);
    let note = |pointer: &str| schema.pointer(pointer).unwrap()["description"].clone();
    for only_points in [
        "/$defs/chart/properties/names",
        "/$defs/chart/properties/x/properties/scale",
        "/$defs/chart/properties/marks/items/properties/name",
    ] {
        assert_eq!(note(only_points), "Scatter charts only", "{only_points}");
    }
    chart.extend(points);
    chart.extend(bars);
    assert_eq!(chart, keys("/$defs/chart"));
    let inner = [
        ("chart.c.x", "/$defs/chart/properties/x"),
        ("chart.c.y", "/$defs/chart/properties/y"),
        ("chart.c.series[0]", "/$defs/chart/properties/series/items"),
        ("chart.c.lines[0]", "/$defs/chart/properties/lines/items"),
        ("chart.c.bands[0]", "/$defs/chart/properties/bands/items"),
        ("chart.c.marks[0]", "/$defs/chart/properties/marks/items"),
    ];
    for (path, pointer) in inner {
        // A scatter chart takes a key more in x and in a mark, and none less.
        let mut read = read_keys(&line, path);
        read.extend(read_keys(&scatter, path));
        assert_eq!(read, keys(pointer), "{path}");
    }

    let timelines = [
        ("chart.c", "/$defs/timeline"),
        ("chart.c.lanes[0]", "/$defs/timeline/properties/lanes/items"),
        ("chart.c.x", "/$defs/timeline/properties/x"),
        ("chart.c.spans[0]", "/$defs/timeline/properties/spans/items"),
        (
            "chart.c.points[0]",
            "/$defs/timeline/properties/points/items",
        ),
        ("chart.c.lines[0]", "/$defs/timeline/properties/lines/items"),
        ("chart.c.bands[0]", "/$defs/timeline/properties/bands/items"),
    ];
    for (path, pointer) in timelines {
        assert_eq!(read_keys(&timeline, path), keys(pointer), "{path}");
    }

    assert_eq!(
        read_keys(&heatmap, "chart.c"),
        keys("/$defs/heatmap"),
        "heatmap"
    );
    assert_eq!(
        read_keys(&waffle, "chart.c"),
        keys("/$defs/waffle"),
        "waffle"
    );
    assert_eq!(
        read_keys(&waffle, "chart.c.parts[0]"),
        keys("/$defs/waffle/properties/parts/items"),
        "waffle.parts[0]"
    );

    let declarations = [
        (
            "figure.imports[0]",
            "/$defs/figure/properties/imports/items/anyOf/1",
        ),
        ("box.a.heading", "/$defs/box/properties/heading/anyOf/1"),
        ("preset.p", "/$defs/preset"),
        ("shape.s", "/$defs/shape"),
        ("shape.s.ports", "/$defs/shape/properties/ports"),
    ];
    for (path, pointer) in declarations {
        assert_eq!(read_keys(&declared, path), keys(pointer), "{path}");
    }
    let sizing: BTreeSet<String> = ["nine_slice", "extruded", "proportional"]
        .iter()
        .flat_map(|kind| {
            let report = tympan(&dir, &["check", &format!("{kind}.toml")]);
            read_keys(&report, "shape.s.sizing")
        })
        .collect();
    assert_eq!(sizing, keys("/$defs/shape/properties/sizing"));
    assert_eq!(read_keys(&packed, ""), keys("/$defs/pack"));

    let mut asked: BTreeSet<String> = inner.iter().map(|(_, p)| (*p).to_owned()).collect();
    asked.extend(declarations.map(|(_, p)| p.to_owned()));
    asked.extend(["/$defs/shape/properties/sizing", "/$defs/pack"].map(str::to_owned));
    asked.extend(timelines.map(|(_, p)| p.to_owned()));
    asked.extend(
        [
            "",
            "/$defs/figure",
            "/$defs/figure/properties/target",
            "/$defs/box",
            "/$defs/box/properties/align_with",
            "/$defs/edge",
            "/$defs/zone",
            "/$defs/callout",
            "/$defs/key",
            "/$defs/key_card",
            "/$defs/chart",
            "/$defs/heatmap",
            "/$defs/waffle",
            "/$defs/waffle/properties/parts/items",
            "/$defs/sequence",
            "/properties/allow/items",
        ]
        .map(str::to_owned),
    );
    let mut all = BTreeSet::new();
    tables(&schema, "", &mut all);
    assert_eq!(all, asked, "every table of the schema is asked about");
}

/// The words a key may be, for the keys that take one of a list.
#[test]
fn the_figure_schema_has_the_shapes_and_heads_the_reader_takes() {
    let dir = scratch("schema-words");
    let figure = "[figure]\nareas = \"a b\"\n[box.a]\nlabel = \"A\"\nshape = \"zz\"\n\
                  [box.b]\nlabel = \"B\"\n[[edge]]\nfrom = \"a\"\nto = \"b\"\nto_head = \"zz\"\n";
    fs::write(dir.join("f.toml"), figure).unwrap();
    let report = tympan(&dir, &["check", "f.toml"]);
    let report: Value = serde_json::from_str(&report).unwrap();
    let schema: Value = serde_json::from_str(FIGURE).unwrap();
    for (path, pointer) in [
        ("box.a.shape", "/$defs/box/properties/shape/anyOf/0/enum"),
        ("edge[0].to_head", "/$defs/edge/properties/to_head/enum"),
    ] {
        let found = report["diagnostics"].as_array().unwrap();
        let message = found
            .iter()
            .find(|d| d["subjects"][0]["path"] == path)
            .and_then(|d| d["message"].as_str())
            .unwrap_or_else(|| panic!("{path}: {report}"));
        let (_, words) = message.split_once("write ").expect(message);
        let words: BTreeSet<&str> = words
            .split(['.', ';'])
            .next()
            .unwrap()
            .split([',', ' '])
            .filter(|w| !w.is_empty() && *w != "or")
            .collect();
        let listed: BTreeSet<&str> = schema
            .pointer(pointer)
            .and_then(Value::as_array)
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert_eq!(words, listed, "{path}: {message}");
    }
}

#[test]
fn the_kit_schema_has_the_keys_the_reader_reads() {
    let dir = scratch("schema-kit");
    let kit = "kit = 1\nname = \"k\"\nextends = \"tympan\"\nzz = 1\n[font.sans]\nzz = 1\n\
               [text.box]\nzz = 1\n[box.plain]\nzz = 1\n[edge.default]\nzz = 1\n\
               [border.fine]\nzz = 1\n[role]\nzz = 1\n[role.primary]\nzz = 1\n\
               [spacing]\nzz = 1\n[theme.light]\nzz = 1\n[theme.light.derive]\nzz = 1\n\
               [theme.light.derive.fill]\nzz = 1\n[theme.light.panel_depth]\nzz = 1\n\
               [theme.light.color.blue]\nzz = 1\n\
               [symbol.store]\nzz = 1\nports = { zz = 1 }\n\
               [math]\nzz = 1\n[sequence]\nzz = 1\n[timeline]\nzz = 1\n[table]\nzz = 1\n";
    fs::create_dir_all(dir.join("k")).unwrap();
    fs::write(dir.join("k/kit.toml"), kit).unwrap();
    fs::write(
        dir.join("f.toml"),
        "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"A\"\n",
    )
    .unwrap();
    let report = tympan(&dir, &["check", "f.toml", "--kit", "k"]);
    let schema: Value = serde_json::from_str(KIT).unwrap();
    let named = [
        ("", ""),
        ("font.sans", "/properties/font/additionalProperties"),
        ("text.box", "/properties/text/additionalProperties"),
        ("box.plain", "/properties/box/additionalProperties"),
        ("edge.default", "/properties/edge/additionalProperties"),
        ("border.fine", "/properties/border/additionalProperties"),
        ("role", "/properties/role"),
        ("role.primary", "/properties/role/properties/primary"),
        ("spacing", "/properties/spacing"),
        ("math", "/properties/math"),
        ("sequence", "/properties/sequence"),
        ("table", "/properties/table"),
        ("timeline", "/properties/timeline"),
        ("theme.light", "/properties/theme/additionalProperties"),
        (
            "theme.light.derive",
            "/properties/theme/additionalProperties/properties/derive",
        ),
        (
            "theme.light.derive.fill",
            "/properties/theme/additionalProperties/properties/derive/properties/fill",
        ),
        (
            "theme.light.panel_depth",
            "/properties/theme/additionalProperties/properties/panel_depth",
        ),
        (
            "theme.light.color.blue",
            "/properties/theme/additionalProperties/properties/color/additionalProperties",
        ),
        ("symbol.store", "/properties/symbol/additionalProperties"),
        (
            "symbol.store.ports",
            "/properties/symbol/additionalProperties/properties/ports",
        ),
    ];
    for (path, pointer) in named {
        assert_eq!(
            read_keys(&report, path),
            schema_keys(&schema, pointer),
            "{path}"
        );
    }
    let mut asked: BTreeSet<String> = named.iter().map(|(_, p)| (*p).to_owned()).collect();
    // The four derivation rules of a theme are one reader, and both role styles are one reader.
    for rule in ["line", "text", "border"] {
        let base = "/properties/theme/additionalProperties/properties/derive/properties";
        assert_eq!(
            schema.pointer(&format!("{base}/{rule}")),
            schema.pointer(&format!("{base}/fill"))
        );
        asked.insert(format!("{base}/{rule}"));
    }
    assert_eq!(
        schema.pointer("/properties/role/properties/quiet"),
        schema.pointer("/properties/role/properties/primary")
    );
    asked.insert("/properties/role/properties/quiet".to_owned());
    let mut all = BTreeSet::new();
    tables(&schema, "", &mut all);
    assert_eq!(all, asked, "every table of the schema is asked about");
}

/// Whether the report has a finding of the codes that begin so: the source or the kit is not
/// accepted.
fn refused(report: &str, codes: &str) -> bool {
    let report: Value = serde_json::from_str(report).unwrap();
    report["diagnostics"].as_array().unwrap().iter().any(|d| {
        d["severity"] == "error" && d["code"].as_str().is_some_and(|c| c.starts_with(codes))
    })
}

/// A TOML document as JSON; a date stays the text it was written as.
fn json(value: &toml::Value) -> Value {
    match value {
        toml::Value::String(s) => Value::from(s.as_str()),
        toml::Value::Integer(n) => Value::from(*n),
        toml::Value::Float(n) => {
            serde_json::Number::from_f64(*n).map_or(Value::from("nan"), Value::Number)
        }
        toml::Value::Boolean(b) => Value::from(*b),
        toml::Value::Datetime(d) => Value::from(d.to_string()),
        toml::Value::Array(all) => Value::Array(all.iter().map(json).collect()),
        toml::Value::Table(all) => {
            Value::Object(all.iter().map(|(k, v)| (k.clone(), json(v))).collect())
        }
    }
}

fn toml_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            toml_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "toml") {
            out.push(path);
        }
    }
}

#[test]
fn every_figure_and_kit_of_the_repository_is_as_its_schema_says() {
    let mut files = Vec::new();
    for dir in ["examples", "gallery", "kits", "crates"] {
        toml_files(&root().join(dir), &mut files);
    }
    let dir = scratch("schema-accepted");
    fs::write(
        dir.join("f.toml"),
        "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"A\"\n",
    )
    .unwrap();
    let (mut figures, mut kits) = (0, 0);
    for path in files {
        // A fixture of a refusal need not be text, or TOML.
        let text = fs::read_to_string(&path).ok();
        let Some(table) = text.and_then(|t| t.parse::<toml::Table>().ok()) else {
            continue;
        };
        let value = toml::Value::Table(table);
        let schema = if path.ends_with("kit.toml") {
            let kit = path.parent().unwrap();
            let report = tympan(&dir, &["check", "f.toml", "--kit", kit.to_str().unwrap()]);
            if refused(&report, "K") {
                continue;
            }
            kits += 1;
            KIT
        } else if value.get("figure").is_some() {
            let report = tympan(&dir, &["check", path.to_str().unwrap()]);
            if refused(&report, "S") || refused(&report, "K") {
                continue;
            }
            figures += 1;
            FIGURE
        } else {
            continue;
        };
        let checked = report_schema_support::validate_with(schema, &json(&value).to_string());
        assert_eq!(checked, Ok(()), "{}", path.display());
    }
    assert!(figures > 50 && kits >= 2, "{figures} figures, {kits} kits");
}

#[test]
fn the_kit_schema_has_the_shapes_the_reader_takes() {
    let dir = scratch("schema-kit-words");
    fs::create_dir_all(dir.join("k")).unwrap();
    let kit = "kit = 1\nname = \"k\"\nextends = \"tympan\"\n[box.plain]\nradius = 0\nstroke = 1\n\
               padding = 8\nshape = \"zz\"\n";
    fs::write(dir.join("k/kit.toml"), kit).unwrap();
    fs::write(
        dir.join("f.toml"),
        "[figure]\nareas = \"a\"\n[box.a]\nlabel = \"A\"\n",
    )
    .unwrap();
    let report = tympan(&dir, &["check", "f.toml", "--kit", "k"]);
    let (_, words) = report.split_once("`shape` is one of ").expect(&report);
    let words: BTreeSet<&str> = words.split('"').next().unwrap().split(", ").collect();
    let schema: Value = serde_json::from_str(KIT).unwrap();
    let listed: BTreeSet<&str> = schema
        .pointer("/properties/box/additionalProperties/properties/shape/enum")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(words, listed);
}

/// Every key of a schema is written, as code, in the file that defines its format.
#[test]
fn every_key_of_a_schema_is_in_its_spec() {
    for (schema, spec) in [
        (FIGURE, include_str!("../../../docs/spec/figure.md")),
        (KIT, include_str!("../../../docs/spec/kit.md")),
    ] {
        let schema: Value = serde_json::from_str(schema).unwrap();
        let mut all = BTreeSet::new();
        tables(&schema, "", &mut all);
        // What stands between backticks, and the words of it.
        let written: BTreeSet<&str> = spec
            .split('`')
            .skip(1)
            .step_by(2)
            .flat_map(|code| code.split(|c: char| !c.is_ascii_alphanumeric() && c != '_'))
            .collect();
        for pointer in &all {
            for key in schema_keys(&schema, pointer) {
                assert!(written.contains(key.as_str()), "`{key}` of {pointer}");
            }
        }
    }
}
