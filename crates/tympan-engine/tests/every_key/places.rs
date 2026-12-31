//! Every table that takes keys, in a figure, with a witness for each key.

use super::support::{Inline, Place, Witness, arranged, differs, no, w};

/// The data and pack files the figures name.
pub fn file(path: &str) -> Option<&'static str> {
    Some(match path {
        "rows.csv" => "m,a,b\njan,1,2\nfeb,3,4\nmar,2,5\n",
        "semi.csv" => "m;a;b\n1;1,5;2\n2;3;4\n3;2;5\n",
        "card.toml" => "pack = 1\n[preset.p]\nsurface = \"card\"\n",
        "solid.toml" => "pack = 1\n[preset.p]\nsurface = \"solid\"\ncolor = \"blue\"\n",
        _ => return None,
    })
}

const BOX: &str = "[box.a]\n[box.b]\n";
const EDGE: &str = "[[edge]]\nfrom = \"a\"\nto = \"b\"\n";

/// The figure as a whole, and `[figure]`.
fn figure() -> Vec<Place> {
    let diagram = format!("@\n[figure]\nareas = \"a b\"\n{BOX}{EDGE}");
    let gone = "[figure]\nareas = \"a b\"\n";
    let top = Place::new("top", Some(""), &diagram).takes([
        w("figure", "figure = { areas = \"b a\" }")
            .from("figure = { areas = \"a b\" }")
            .with(gone, ""),
        w("box", "box = { a = { label = \"Other\" }, b = {} }")
            .from("box = { a = {}, b = {} }")
            .with(BOX, ""),
        w(
            "chart",
            "chart = { c = { x = \"m\", data = { m = [1], v = [2] }, series = [{ column = \"v\" }] } }",
        )
        .from(
            "chart = { c = { x = \"m\", data = { m = [2], v = [1] }, series = [{ column = \"v\" }] } }",
        )
        .with("areas = \"a b\"", "areas = \"a b c\""),
        w("edge", "edge = [{ from = \"b\", to = \"a\" }]")
            .from("edge = [{ from = \"a\", to = \"b\" }]")
            .with(EDGE, ""),
        w("edges", "edges = \"b -> a\""),
        w("zone", "zone = { z = { over = [\"a\"], label = \"Zone\" } }"),
        w("callout", "callout = { c = { to = \"a\", label = \"Aside\" } }"),
        w("key", "key = [{ label = \"Blue\", color = \"blue\" }]"),
        w("allow", "allow = [{ code = \"G001\", items = [\"a\", \"b\"], reason = \"meant\" }]"),
        w("colors", "colors = { sea = \"#0055aa\" }")
            .from("colors = { sea = \"#aa5500\" }")
            .with("[box.a]", "[box.a]\ncolor = \"sea\""),
        w("preset", "preset = { p = { surface = \"solid\", color = \"blue\" } }")
            .from("preset = { p = { surface = \"card\" } }")
            .with("[box.a]", "[box.a]\nuse = \"p\""),
        w("shape", "shape = { s = { path = \"M 0 0 L {W} 0 L {W} {H} L 0 {H} Z\" } }")
            .from("shape = { s = { path = \"M 8 0 L {W} 0 L {W - 8} {H} L 0 {H} Z\" } }")
            .with("[box.a]", "[box.a]\nshape = \"s\""),
    ]);

    let sequence = Place::new(
        "top of a sequence",
        Some(""),
        "@\n[figure]\ntitle = \"T\"\n[sequence]\nlifelines = [\"a\", \"b\"]\nsteps = \"a -> b: hi\"\n",
    )
    .takes([
        w("figure", "figure = { title = \"Other\" }")
            .from("figure = { title = \"T\" }")
            .with("[figure]\ntitle = \"T\"\n", ""),
        w("sequence", "sequence = { lifelines = [\"b\", \"a\"], steps = \"a -> b: hi\" }")
            .from("sequence = { lifelines = [\"a\", \"b\"], steps = \"a -> b: hi\" }")
            .with("[sequence]\nlifelines = [\"a\", \"b\"]\nsteps = \"a -> b: hi\"\n", ""),
        w("box", "box = { a = { label = \"Other\" } }"),
        w("colors", "colors = { sea = \"#0055aa\" }")
            .from("colors = { sea = \"#aa5500\" }")
            .with("[sequence]", "[box.a]\ncolor = \"sea\"\n[sequence]"),
    ]);

    let chart = Place::new(
        "top of a chart",
        Some(""),
        "@\n[figure]\ntitle = \"T\"\n[chart.c]\nx = \"m\"\ndata = { m = [1, 2], v = [1, 2] }\nseries = [{ column = \"v\" }]\n",
    )
    .takes([
        w("figure", "figure = { title = \"Other\" }")
            .from("figure = { title = \"T\" }")
            .with("[figure]\ntitle = \"T\"\n", ""),
        w("chart", "chart = { d = { x = \"m\", data = { m = [3], v = [2] }, series = [{ column = \"v\" }] } }")
            .from("chart = { d = { x = \"m\", data = { m = [4], v = [1] }, series = [{ column = \"v\" }] } }")
            .with("[chart.c]\nx = \"m\"\ndata = { m = [1, 2], v = [1, 2] }\nseries = [{ column = \"v\" }]\n", ""),
        w("colors", "colors = { sea = \"#0055aa\" }")
            .from("colors = { sea = \"#aa5500\" }")
            .with("series = [{ column = \"v\" }]", "series = [{ column = \"v\", color = \"sea\" }]"),
        w("allow", "allow = [{ code = \"G001\", items = [\"c\", \"figure.title\"], reason = \"meant\" }]"),
    ]);

    let steps = Place::new(
        "[sequence]",
        Some("/$defs/sequence"),
        "[figure]\ntitle = \"T\"\n[sequence]\n@\n",
    )
    .given("lifelines", "lifelines = [\"a\", \"b\"]")
    .given("steps", "steps = \"a -> b: hi\"")
    .takes([
        w("lifelines", "lifelines = [\"b\", \"a\"]"),
        w("steps", "steps = \"b -> a: hello\""),
    ]);

    let diagram = format!("[figure]\n@\n{BOX}{EDGE}[preset.q]\n");
    let long = "[box.a]\nlabel = \"a long label of many words that would go onto more than one line when wrapped\"";
    let of_diagram = Place::new("figure", Some("/$defs/figure"), &diagram)
        .given("areas", "areas = \"a b\"")
        .takes([
            w("areas", "areas = \"b a\""),
            w("title", "title = \"A title\""),
            w("subtitle", "subtitle = \"Under it\"")
                .from("")
                .with("[figure]", "[figure]\ntitle = \"T\""),
            w("alt", "alt = \"What it shows\""),
            no("kit", "kit = \"elsewhere\""),
            w("theme", "theme = \"dark\""),
            w("target", "target = \"slide\"")
                .with("[figure]\n", "[figure]\ncolumns = [4000, \"fit\"]\n"),
            w("math", "math = true").with("[box.a]", "[box.a]\nlabel = \"$x^2$\""),
            w("wrap", "wrap = false").with("[box.a]", long),
            w("edge_color", "edge_color = \"target\"").with("[box.b]", "[box.b]\ncolor = \"blue\""),
            arranged("flow", "flow = \"down\""),
            w("imports", "imports = [\"solid.toml\"]")
                .from("imports = [\"card.toml\"]")
                .with("[box.a]", "[box.a]\nuse = \"p\""),
            w("edges", "edges = \"b -> a\""),
            w("columns", "columns = [300, \"fit\"]"),
            w("rows", "rows = [200]"),
            w("gap", "gap = 90"),
            w("column_gap", "column_gap = 90"),
            w("row_gap", "areas = \"a\\nb\"\nrow_gap = 90")
                .from("areas = \"a\\nb\"")
                .without(&["areas"]),
            w("padding", "padding = 40"),
        ]);

    let plain = [
        w("title", "title = \"Other\""),
        w("alt", "alt = \"What it shows\""),
        no("kit", "kit = \"elsewhere\""),
        w("theme", "theme = \"dark\""),
        w("math", "math = true")
            .from("")
            .with("title = \"T\"", "title = \"T\"\nalt = \"$x$\""),
        w("target", "target = { width_px = 100, min_px = 14 }"),
    ];
    let of_chart = Place::new(
        "figure of a chart",
        Some("/$defs/figure"),
        "[figure]\n@\n[chart.c]\nx = \"m\"\ndata = { m = [1, 2], v = [1, 2] }\nseries = [{ column = \"v\" }]\n",
    )
    .given("title", "title = \"T\"")
    .takes(plain.clone())
    .takes([
        w("math", "math = true").from("").with(
            "series = [{ column = \"v\" }]",
            "series = [{ column = \"v\", label = \"$x^2$\" }, { column = \"v\", label = \"b\" }]",
        ),
        no("wrap", "wrap = false"),
    ]);
    let of_timeline = Place::new(
        "figure of a timeline",
        Some("/$defs/figure"),
        "[figure]\n@\n[chart.c]\nkind = \"timeline\"\nlanes = [\"Shop\"]\nx = { from = \"2027-01-01\", to = \"2027-06-30\" }\nspans = [{ lane = \"Shop\", label = \"Final safety and hygiene inspection signoff\", from = \"2027-05-15\", to = \"2027-05-18\" }]\n",
    )
    .given("title", "title = \"T\"")
    .takes(plain.clone())
    .takes([
        w("math", "math = true")
            .from("")
            .with("Final safety", "$x^2$ safety"),
        w("wrap", "wrap = false"),
    ]);
    let of_sequence = Place::new(
        "figure of a sequence",
        Some("/$defs/figure"),
        "[figure]\n@\n[sequence]\nlifelines = [\"a\", \"b\"]\nsteps = \"a -> b: hi\"\n",
    )
    .given("title", "title = \"T\"")
    .takes(plain)
    .takes([
        w("math", "math = true")
            .from("")
            .with("a -> b: hi", "a -> b: $x^2$"),
        w("wrap", "wrap = false").with(
            "a -> b: hi",
            "a -> b: a long label of many words that would go onto more than one line when wrapped",
        ),
    ]);

    let target = Place::new(
        "figure.target",
        Some("/$defs/figure/properties/target"),
        &format!("[figure]\nareas = \"a b\"\n[figure.target]\n@\n{BOX}{EDGE}"),
    )
    .given("width_mm", "width_mm = 170")
    .given("min_pt", "min_pt = 7")
    .takes([
        w("width_mm", "width_mm = 30"),
        w("min_pt", "min_pt = 30"),
        w("width_px", "width_px = 90")
            .from("width_px = 1000")
            .without(&["width_mm", "min_pt"]),
        w("min_px", "width_px = 1000\nmin_px = 40")
            .from("width_px = 1000")
            .without(&["width_mm", "min_pt"]),
    ]);

    let import = Place::new(
        "figure.imports[]",
        Some("/$defs/figure/properties/imports/items/anyOf/1"),
        "[figure]\nareas = \"a b\"\nimports = [{ @ }]\n[box.a]\nuse = \"p\"\n[box.b]\n",
    )
    .inline(Inline::Braces)
    .given("path", "path = \"card.toml\"")
    .takes([
        w("path", "path = \"solid.toml\""),
        no(
            "sha256",
            "sha256 = \"0000000000000000000000000000000000000000000000000000000000000000\"",
        ),
    ]);

    vec![
        top,
        sequence,
        steps,
        chart,
        of_diagram,
        of_chart,
        of_timeline,
        of_sequence,
        target,
        import,
    ]
}

/// The witnesses of the keys of a box, for one that is neither container nor table.
fn box_keys() -> Vec<Witness> {
    vec![
        w("label", "label = \"Another name altogether\""),
        w("table", "table = \"id: uuid PK\""),
        w("slots", "slots = \"one\\ntwo\""),
        w("note", "note = \"A second line\""),
        w("color", "color = \"blue\""),
        w("symbol", "symbol = \"store\""),
        w("style", "style = \"cylinder\""),
        w("shape", "shape = \"cylinder\""),
        w("border", "border = \"dashed\""),
        w("role", "role = \"primary\""),
        w("surface", "surface = \"solid\""),
        arranged("rank", "rank = \"first\"")
            .with("from = \"a\"\nto = \"b\"", "from = \"b\"\nto = \"a\""),
        arranged("holds", "holds = [\"y\"]")
            .with("[box.b]", "[box.y]\n[box.b]")
            .with("rows = [240]\n", ""),
        w("accent", "accent = \"w\""),
        w("footer", "footer = \"At the foot\""),
        w("copies", "copies = 2"),
        w("kind", "kind = \"ellipsis\""),
        w("use", "use = \"p\""),
        w("text", "text = \"note\""),
        w("width", "width = 220"),
        w("height", "height = 140"),
        w("min_width", "min_width = 220"),
        w("min_height", "min_height = 140"),
        w("align", "align = \"end\""),
        w("align_with", "align_with = { x = \"b\" }")
            .with("areas = \"a b\"", "areas = \"a .\\n. b\"")
            .with("rows = [240]\n", ""),
        w("offset", "offset = [0, 20]"),
        w("reveal", "reveal = 2"),
        w(
            "wrap",
            "label = \"many words that go on and on over lines\"\nwidth = 110\nwrap = false",
        )
        .from("label = \"many words that go on and on over lines\"\nwidth = 110"),
        no("heading", "heading = \"s\""),
        no("heading_mode", "heading_mode = \"banner\""),
        w("areas", "areas = \"c .\"")
            .from("areas = \". c\"")
            .with("[box.b]", "[box.c]\n[box.b]"),
        no("columns", "columns = [100]"),
        no("rows", "rows = [100]"),
        no("gap", "gap = 9"),
        no("column_gap", "column_gap = 9"),
        no("row_gap", "row_gap = 9"),
        no("padding", "padding = 9"),
    ]
}

fn boxes() -> Vec<Place> {
    let figure = format!(
        "[figure]\nareas = \"a b\"\ncolumns = [300, \"fit\"]\nrows = [240]\n[box.a]\n@\n[box.b]\n{EDGE}[preset.p]\nsurface = \"solid\"\ncolor = \"blue\"\n"
    );
    let place = |name| Place::new(name, Some("/$defs/box"), &figure).takes(box_keys());

    let plain = place("box");

    let container = Place::new(
        "container",
        Some("/$defs/box"),
        &figure.replace("[box.b]", "[box.c]\n[box.d]\n[box.b]"),
    )
    .takes(box_keys())
    .given("areas", "areas = \"c d\"")
    .takes([
        w("areas", "areas = \"d c\""),
        Witness::refused_elsewhere("table", "table = \"id: uuid PK\""),
        w("slots", "slots = \"one\""),
        w("symbol", "symbol = \"store\""),
        no("shape", "shape = \"text\""),
        w("copies", "copies = 2"),
        w("kind", "kind = \"ellipsis\""),
        w("text", "text = \"title\""),
        arranged("holds", "holds = [\"c\", \"d\", \"y\"]")
            .from("holds = [\"c\", \"d\"]")
            .without(&["areas"])
            .with("[box.b]", "[box.y]\n[box.b]")
            .with("rows = [240]\n", ""),
        w("width", "width = 420"),
        w("min_width", "min_width = 420"),
        w("height", "height = 200"),
        w("min_height", "min_height = 400"),
        w("columns", "columns = [150, \"fit\"]"),
        w("rows", "rows = [110]"),
        w("gap", "gap = 70"),
        w("column_gap", "column_gap = 70"),
        w("row_gap", "areas = \"c\\nd\"\nrow_gap = 40")
            .from("areas = \"c\\nd\"")
            .without(&["areas"]),
        w("padding", "padding = 40"),
        w("heading", "heading = \"s\""),
        w("heading_mode", "heading_mode = \"banner\""),
        no("wrap", "wrap = true"),
    ]);

    let table = place("table box")
        .given("table", "table = \"id: uuid PK\\nname: text\"")
        .takes([
            w("table", "table = \"id: uuid PK\""),
            no("slots", "slots = \"one\""),
            no("areas", "areas = \"c\""),
            no("note", "note = \"A second line\""),
            no("symbol", "symbol = \"store\""),
            no("shape", "shape = \"cylinder\""),
            no("style", "style = \"cylinder\""),
            no("text", "text = \"note\""),
            no("kind", "kind = \"ellipsis\""),
            no("holds", "holds = [\"c\"]"),
            no("wrap", "wrap = true"),
            no("accent", "accent = \"w\""),
            no("surface", "surface = \"solid\""),
            no("copies", "copies = 2"),
        ]);

    let slots = place("box of slots")
        .given("slots", "slots = \"one\\ntwo\"")
        .takes([
            w("slots", "slots = \"three\""),
            Witness::refused_elsewhere("table", "table = \"id: uuid PK\""),
            no("areas", "areas = \"c\""),
            w("heading", "heading = \"banner\""),
            w("heading_mode", "heading_mode = \"banner\""),
            no("copies", "copies = 2"),
            no("symbol", "symbol = \"store\""),
        ]);

    let ellipsis = place("ellipsis box")
        .given("kind", "kind = \"ellipsis\"")
        .takes([
            w("kind", "kind = \"normal\""),
            Witness::refused_elsewhere("table", "table = \"id: uuid PK\""),
            no("accent", "accent = \"w\""),
            no("border", "border = \"dashed\""),
            no("role", "role = \"primary\""),
            no("surface", "surface = \"solid\""),
            no("shape", "shape = \"cylinder\""),
            no("style", "style = \"cylinder\""),
        ]);

    let words = place("box of words")
        .given("shape", "shape = \"text\"")
        .takes([
            w("shape", "shape = \"cylinder\""),
            no("border", "border = \"dashed\""),
            Witness::refused_elsewhere("holds", "holds = [\"c\"]"),
            Witness::refused_elsewhere("style", "style = \"cylinder\""),
            Witness::refused_elsewhere("areas", "areas = \"c\""),
            Witness::refused_elsewhere("table", "table = \"id: uuid PK\""),
            no("accent", "accent = \"w\""),
            no("role", "role = \"primary\""),
            no("surface", "surface = \"solid\""),
            Witness::refused_elsewhere("kind", "kind = \"ellipsis\""),
        ]);

    let align_with = Place::new(
        "align_with",
        Some("/$defs/box/properties/align_with"),
        &format!("[figure]\nareas = \"a .\\n. b\\nc .\"\n[box.a]\n[box.b]\n[box.c]\nalign_with = {{ @ }}\n{EDGE}"),
    )
    .inline(Inline::Braces)
    .takes([
        w("x", "x = \"b\"").from("x = \"a\""),
        w("y", "y = \"a\"").from("x = \"a\"").with("c .", "c d").with("[box.c]", "[box.d]\nheight = 200\n[box.c]"),
    ]);

    let heading = Place::new(
        "heading",
        Some("/$defs/box/properties/heading/anyOf/1"),
        "[figure]\nareas = \"a\"\n[box.a]\nareas = \"c d\"\nheading = { @ }\n[box.c]\n[box.d]\n",
    )
    .inline(Inline::Braces)
    .takes([w("at", "at = \"s\""), w("mode", "mode = \"banner\"")]);

    let participant = Place::new(
        "participant",
        None,
        "[figure]\ntitle = \"T\"\n[sequence]\nlifelines = [\"a\", \"b\"]\nsteps = \"a -> b: hi\"\n[box.a]\n@\n",
    )
    .takes([
        w("label", "label = \"Another name altogether\""),
        w("note", "note = \"A second line\""),
        w("color", "color = \"blue\""),
        w("shape", "shape = \"person\""),
        w("symbol", "symbol = \"store\""),
        w("wrap", "label = \"many words that go on and on over more than one line of it\"\nwrap = false")
            .from("label = \"many words that go on and on over more than one line of it\""),
    ]);

    vec![
        plain,
        container,
        table,
        slots,
        ellipsis,
        words,
        align_with,
        heading,
        participant,
    ]
}

/// The witnesses of the keys of an `[[edge]]` between `a` and `b`.
fn edge_keys() -> Vec<Witness> {
    vec![
        w("id", "id = \"way\""),
        w("from", "from = \"c\""),
        w("to", "to = \"c\""),
        w("label", "label = \"carries\""),
        w("from_label", "from_label = \"one\""),
        w("to_label", "to_label = \"many\""),
        w("color", "color = \"blue\""),
        w("style", "style = \"dashed\""),
        w("text", "label = \"carries\"\ntext = \"title\"").from("label = \"carries\""),
        w("from_port", "from_port = \"s\""),
        w("to_port", "to_port = \"s\""),
        w("from_head", "from_head = \"triangle\""),
        w("to_head", "to_head = \"none\""),
        w("lane", "lane = \"below\""),
        w("trunk", "trunk = \"t\"").with("to = \"c\"\n", "to = \"c\"\ntrunk = \"t\"\n"),
        w(
            "via",
            "via = [[190, 220], [530, 220]]\nfrom_port = \"s\"\nto_port = \"s\"",
        )
        .from("from_port = \"s\"\nto_port = \"s\""),
        w(
            "label_at",
            "label = \"carries\"\nlane = \"below\"\nlabel_at = 1",
        )
        .from("label = \"carries\"\nlane = \"below\""),
        w(
            "label_offset",
            "label = \"carries\"\nlabel_offset = [0, 20]",
        )
        .from("label = \"carries\""),
        w("reveal", "reveal = 2"),
        w(
            "wrap",
            "label = \"carries many words that go on and on over more than a line\"\nwrap = false",
        )
        .from("label = \"carries many words that go on and on over more than a line\""),
        w("route", "route = \"curve\""),
        w("join", "join = \"whisker\""),
    ]
}

fn edges() -> Vec<Place> {
    let around = "[figure]\nareas = \"a b\\n. c\"\ncolumns = [300, 300]\nrows = [100, 100]\ngap = 100\n[box.a]\n[box.b]\n[box.c]\n[[edge]]\n@\n[[edge]]\nfrom = \"a\"\nto = \"c\"\n";
    let single = Place::new("edge", Some("/$defs/edge"), around)
        .given("from", "from = \"a\"")
        .given("to", "to = \"b\"")
        .takes(edge_keys());
    let list = Place::new("edge with a list of ends", Some("/$defs/edge"), around)
        .given("from", "from = \"a\"")
        .given("to", "to = [\"b\"]")
        .takes(edge_keys())
        .takes([
            w("to", "to = [\"b\", \"c\"]"),
            w("from", "from = \"c\""),
            no("id", "id = \"way\""),
            no("label", "label = \"carries\""),
            no("label_at", "label_at = 1"),
            no("label_offset", "label_offset = [0, 20]"),
            w("text", "from_label = \"one\"\ntext = \"title\"").from("from_label = \"one\""),
            w("wrap", "from_label = \"many words that go on and on over more than a line of it\"\nwrap = false")
                .from("from_label = \"many words that go on and on over more than a line of it\""),
        ]);

    let line = Place::new(
        "a line of edges",
        None,
        "[figure]\nedges = '''\na -> b: \"carries\" [@]\n'''\nareas = \"a b\\n. c\"\ncolumns = [300, 300]\nrows = [100, 100]\ngap = 100\n[box.a]\n[box.b]\n[box.c]\n[[edge]]\nfrom = \"a\"\nto = \"c\"\n",
    )
    .inline(Inline::Brackets)
    .takes([
        w("id", "id = way"),
        w("color", "color = blue"),
        w("style", "style = dashed"),
        w("trunk", "trunk = t").with("to = \"c\"\n", "to = \"c\"\ntrunk = \"t\"\n"),
        w("lane", "lane = below"),
        w("from_port", "from_port = s"),
        w("to_port", "to_port = s"),
        w("from_head", "from_head = triangle"),
        w("to_head", "to_head = none"),
        w("from_label", "from_label = one"),
        w("to_label", "to_label = many"),
        w("route", "route = curve"),
        w("join", "join = whisker"),
        w("quiet", "quiet = true"),
        w("bow", "bow = s"),
        w("label_at", "lane = below, label_at = 1").from("lane = below"),
        w("reveal", "reveal = 2"),
        w("wrap", "wrap = false").with(
            "\"carries\"",
            "\"carries many words that go on and on over more than a line\"",
        ),
    ]);

    let slot = Place::new(
        "a row of slots",
        None,
        "[figure]\nareas = \"a\"\n[box.a]\nslots = '''\n\"one\" [@]\n'''\n",
    )
    .inline(Inline::Brackets)
    .takes([
        w("meta", "meta = \"24V\""),
        w("badge", "badge = \"24V\""),
        w("color", "color = blue, surface = tint").from("surface = tint"),
        w("surface", "surface = solid"),
    ]);

    vec![single, list, line, slot]
}

fn beside() -> Vec<Place> {
    let shape = "[shape.s]\npath = \"M 8 0 L {W} 0 L {W - 8} {H} L 0 {H} Z\"\n";
    let zone = Place::new(
        "zone",
        Some("/$defs/zone"),
        &format!("[figure]\nareas = \"a b c\"\n{BOX}[box.c]\n[zone.z]\n@\n[preset.p]\nsurface = \"solid\"\n{shape}"),
    )
    .given("over", "over = [\"a\"]")
    .given("label", "label = \"Zone\"")
    .takes([
        w("over", "over = [\"a\", \"b\"]"),
        w("shape", "shape = \"s\""),
        w("surface", "surface = \"solid\""),
        w("color", "color = \"blue\""),
        w("border", "border = \"dashed\""),
        w("label", "label = \"Another\""),
        w("note", "note = \"A second line\""),
        w("footer", "footer = \"At the foot\""),
        no("reveal", "reveal = 2"),
        w("use", "use = \"p\""),
    ]);

    let callout = Place::new(
        "callout",
        Some("/$defs/callout"),
        "[figure]\nareas = \"a b\"\ngap = 260\npadding = 200\n[box.a]\n[box.b]\n[callout.c]\n@\n",
    )
    .given("to", "to = \"a\"")
    .given("label", "label = \"Aside\"")
    .takes([
        w("to", "to = \"b\""),
        w("side", "side = \"n\""),
        w("label", "label = \"Another\""),
        w("note", "note = \"A second line\""),
        w("color", "color = \"blue\""),
        w("gap", "gap = 40"),
        w("leader", "leader = true"),
        no("reveal", "reveal = 2"),
    ]);

    let entry_keys = || {
        [
            w("label", "label = \"Another\""),
            w("color", "color = \"red\""),
            w("style", "style = \"dashed\""),
            w("border", "border = \"dashed\""),
            w("shape", "shape = \"cylinder\""),
            w("role", "role = \"primary\""),
            w("surface", "surface = \"solid\""),
        ]
    };
    let keyed = format!("[figure]\nareas = \"a b\"\n[box.a]\ncolor = \"blue\"\n[box.b]\n{EDGE}");
    let entry = |name, table: String, inline: bool| {
        let place = Place::new(name, Some("/$defs/key"), &table)
            .given("label", "label = \"Blue\"")
            .given("color", "color = \"blue\"")
            .takes(entry_keys());
        if inline {
            place.inline(Inline::Braces)
        } else {
            place
        }
    };
    let array = entry("[[key]]", format!("{keyed}[[key]]\n@\n"), false);
    let entries = entry(
        "key.entries[]",
        format!("{keyed}[key]\nentries = [{{ @ }}]\n"),
        true,
    );
    let singular = entry(
        "key.entry[]",
        format!("{keyed}[key]\nentry = [{{ @ }}]\n"),
        true,
    );

    let card = Place::new(
        "[key]",
        Some("/$defs/key_card"),
        "[figure]\nareas = \"a key\"\n[box.a]\ncolor = \"blue\"\n[key]\n@\n",
    )
    .given(
        "entries",
        "entries = [{ label = \"Blue\", color = \"blue\" }]",
    )
    .takes([
        w("title", "title = \"Key\""),
        w("surface", "surface = \"solid\""),
        w("columns", "columns = 2").with(
            "[key]\n",
            "[key]\nentry = [{ label = \"Again\", color = \"blue\" }]\n",
        ),
        w(
            "entries",
            "entries = [{ label = \"Other\", color = \"blue\" }]",
        ),
        w("entry", "entry = [{ label = \"More\", color = \"blue\" }]"),
    ]);

    let allow = Place::new(
        "allow",
        Some("/properties/allow/items"),
        "[figure]\nareas = \"a b\"\n[box.a]\noffset = [140, 0]\n[box.b]\n[[allow]]\n@\n",
    )
    .given("code", "code = \"G003\"")
    .given("items", "items = [\"a\", \"b\"]")
    .given("reason", "reason = \"meant to touch\"")
    .takes([
        w("code", "code = \"G001\""),
        w("items", "items = [\"a\"]"),
        w("reason", "reason = \"another reason\""),
        no("max", "max = 5"),
    ]);

    vec![zone, callout, array, entries, singular, card, allow]
}

/// `[preset.*]`, `[shape.*]` and the tables of a shape, and `[component.*]`.
fn packs() -> Vec<Place> {
    let preset_keys = || {
        [
            w("color", "color = \"blue\""),
            w("surface", "surface = \"solid\""),
            w("accent", "accent = \"w\""),
            w("border", "border = \"dashed\""),
            w("role", "role = \"primary\""),
            w("shape", "shape = \"cylinder\""),
        ]
    };
    let of_box = Place::new(
        "preset of a box",
        Some("/$defs/preset"),
        "[figure]\nareas = \"a b\"\n[box.a]\nuse = \"p\"\n[box.b]\n[preset.p]\n@\n",
    )
    .takes(preset_keys());
    let of_zone = Place::new(
        "preset of a zone",
        Some("/$defs/preset"),
        &format!(
            "[figure]\nareas = \"a b\"\n{BOX}[zone.z]\nover = [\"a\"]\nuse = \"p\"\n[preset.p]\n@\n"
        ),
    )
    .takes(preset_keys())
    .takes([
        no("accent", "accent = \"w\""),
        no("role", "role = \"primary\""),
        w("shape", "shape = \"s\"").with(
            "[preset.p]",
            "[shape.s]\npath = \"M 8 0 L {W} 0 L {W - 8} {H} L 0 {H} Z\"\n[preset.p]",
        ),
    ]);

    let edged = format!(
        "[figure]\nareas = \"a b\"\n[box.a]\nshape = \"s\"\nnote = \"a second line under it\"\n[box.b]\n{EDGE}"
    );
    let path = "path = \"M 0 0 L {W} 0 L {W} {H} L 0 {H} Z\"";
    let shape = Place::new(
        "shape",
        Some("/$defs/shape"),
        &format!("{edged}[shape.s]\n@\n"),
    )
    .given("path", path)
    .takes([
        w("path", "path = \"M 8 0 L {W} 0 L {W - 8} {H} L 0 {H} Z\""),
        w(
            "contour_1000",
            "contour_1000 = \"M 0 0 L 990 0 L 1000 1000 L 0 1000 Z\"",
        )
        .without(&["path"])
        .from("contour_1000 = \"M 0 0 L 1000 0 L 1000 1000 L 0 1000 Z\""),
        w("detail", "detail = \"M 0 8 L {W} 8\""),
        w("sizing", "sizing = { insets = [12, 20, 12, 20] }"),
    ]);

    let sized = |name, kind: &'static str| {
        Place::new(
            name,
            Some("/$defs/shape/properties/sizing"),
            &format!("{edged}[shape.s]\n{path}\nsizing = {{ @ }}\n"),
        )
        .inline(Inline::Braces)
        .given("kind", kind)
    };
    let nine = sized("shape.sizing, nine slice", "kind = \"nine_slice\"").takes([
        w("kind", "kind = \"proportional\""),
        w("insets", "insets = [12, 20, 12, 20]"),
    ]);
    let extruded = sized("shape.sizing, extruded", "kind = \"extruded\"").takes([
        w("kind", "kind = \"nine_slice\", insets = [12, 20, 12, 20]"),
        w("insets", "insets = [12, 20, 12, 20]"),
        w("cap", "cap = 20"),
    ]);
    let proportional = sized("shape.sizing, proportional", "kind = \"proportional\"").takes([
        w("kind", "kind = \"nine_slice\""),
        w("slot", "slot = [0.3, 0.3, 0.7, 0.7]"),
    ]);

    let ports = Place::new(
        "shape.ports",
        Some("/$defs/shape/properties/ports"),
        &format!("[figure]\nareas = \". n .\\nw a e\\n. s .\"\ngap = 60\n[box.a]\nshape = \"s\"\nwidth = 200\nheight = 120\n[box.n]\n[box.e]\n[box.s]\n[box.w]\n[[edge]]\nfrom = \"a\"\nto = \"n\"\n[[edge]]\nfrom = \"a\"\nto = \"e\"\n[[edge]]\nfrom = \"a\"\nto = \"s\"\n[[edge]]\nfrom = \"a\"\nto = \"w\"\n[shape.s]\n{path}\nports = {{ @ }}\n"),
    )
    .inline(Inline::Braces);

    let pack = Place::new(
        "an imported pack",
        Some("/$defs/pack"),
        "@\n[preset.p]\nsurface = \"solid\"\n[shape.u]\npath = \"M 0 0 L {W} 0 L {W} {H} L 0 {H} Z\"\n",
    )
    .of_pack("[figure]\nareas = \"a b\"\nimports = [\"pack.toml\"]\n[box.a]\nuse = \"p\"\n[box.b]\nshape = \"u\"\n")
    .takes([
        no("pack", "pack = 2"),
        w("imports", "imports = [\"solid.toml\"]")
            .from("imports = [\"card.toml\"]")
            .with("[preset.p]\nsurface = \"solid\"\n", ""),
        w("preset", "preset = { p = { surface = \"tint\" } }")
            .from("preset = { p = { surface = \"card\" } }")
            .with("[preset.p]\nsurface = \"solid\"\n", ""),
        w("shape", "shape = { u = { path = \"M 8 0 L {W} 0 L {W - 8} {H} L 0 {H} Z\" } }")
            .from("shape = { u = { path = \"M 0 0 L {W} 0 L {W} {H} L 0 {H} Z\" } }")
            .with("[shape.u]\npath = \"M 0 0 L {W} 0 L {W} {H} L 0 {H} Z\"\n", ""),
    ]);

    vec![
        of_box,
        of_zone,
        shape,
        nine,
        extruded,
        proportional,
        ports,
        pack,
    ]
}

/// The witnesses every kind of chart drawn along an x axis shares.
fn series_chart_keys() -> Vec<Witness> {
    vec![
        w("kind", "kind = \"bar\""),
        w("subtitle", "subtitle = \"Under it\""),
        w("source", "source = \"From a ledger\""),
        w("data", "data = { m = [1, 2], a = [2, 6], b = [1, 2] }"),
        differs("separator", "separator = \";\"\ndecimal = \",\"")
            .from("separator = \",\"\ndecimal = \",\"")
            .without(&["data"])
            .with("[chart.c]\n", "[chart.c]\ndata = \"semi.csv\"\n"),
        differs("decimal", "decimal = \",\"")
            .from("decimal = \".\"")
            .without(&["data"])
            .with(
                "[chart.c]\n",
                "[chart.c]\ndata = \"semi.csv\"\nseparator = \";\"\n",
            ),
        w("x", "x = { column = \"m\", title = \"Month\" }"),
        w("y", "y = { title = \"Loaves\" }"),
        w(
            "series",
            "series = [{ column = \"b\" }, { column = \"a\" }]",
        ),
        w("size", "size = [600, 400]"),
        w("lines", "lines = [{ y = 2, label = \"floor\" }]"),
        w("bands", "bands = [{ y = [1, 2], label = \"usual\" }]"),
        w(
            "marks",
            "marks = [{ x = 1, series = \"a\", label = \"first\" }]",
        ),
    ]
}

const DATA: &str = "data = { m = [1, 2, 3], a = [1, 3, 2], b = [2, 4, 5] }";
const SERIES: &str = "series = [{ column = \"a\" }, { column = \"b\" }]";

/// The keys of the four kinds that draw series, standing alone or in a box of a diagram.
fn series_charts(figure: &str, names: [&'static str; 4]) -> Vec<Place> {
    let [line, area, bar, scatter] = names;
    let place = |name, kind: &str| {
        let mut place = Place::new(name, Some("/$defs/chart"), figure);
        if !kind.is_empty() {
            place = place.given("kind", kind);
        }
        place
            .given("x", "x = \"m\"")
            .given("data", DATA)
            .given("series", SERIES)
            .takes(series_chart_keys())
    };
    let long = "data = { m = [1, 1, 2, 2], g = [\"p\", \"q\", \"p\", \"q\"], h = [\"p\", \"q\", \"q\", \"p\"], v = [1, 2, 3, 4] }";
    let line = place(line, "").takes([
        w("by", "by = \"h\"")
            .from("by = \"g\"")
            .without(&["data", "series", "x"])
            .with(
                "[chart.c]\n",
                &*Box::leak(format!("[chart.c]\nx = \"m\"\n{long}\nseries = [{{ column = \"v\" }}]\ny = {{ unit = \"u\" }}\n").into_boxed_str()),
            ),
        w("panels", "panels = true"),
        w("columns", "columns = 2\npanels = true").from("panels = true"),
    ]);
    let area = place(area, "kind = \"area\"")
        .given("series", "series = [{ column = \"a\" }]")
        .takes([
            w("kind", "kind = \"line\""),
            w("series", "series = [{ column = \"b\" }]"),
            no("bands", "bands = [{ y = [1, 2], label = \"usual\" }]"),
            differs(
                "stack",
                &*Box::leak(format!("{SERIES}\nstack = true").into_boxed_str()),
            )
            .from(SERIES)
            .without(&["series"]),
        ]);
    let bar = place(bar, "kind = \"bar\"").takes([
        w("kind", "kind = \"line\""),
        w("stack", "stack = true"),
        w("horizontal", "horizontal = true"),
        w("values", "values = false"),
    ]);
    let scatter = place(scatter, "kind = \"scatter\"")
        .given("x", "x = \"a\"")
        .given("series", "series = [{ column = \"b\" }]")
        .takes([
            w("kind", "kind = \"line\"")
                .without(&["x"])
                .with("[chart.c]\n", "[chart.c]\nx = \"m\"\n"),
            w("data", "data = { m = [1, 2], a = [2, 6], b = [1, 2] }"),
            differs("separator", "separator = \";\"\ndecimal = \",\"")
                .from("separator = \",\"\ndecimal = \",\"")
                .without(&["data"])
                .with("[chart.c]\n", "[chart.c]\ndata = \"semi.csv\"\n"),
            w("x", "x = { column = \"a\", title = \"Kilos\" }"),
            w("series", "series = [{ column = \"m\" }]")
                .without(&[])
                .from("series = [{ column = \"b\" }]")
                .with("x = \"a\"", "x = \"a\""),
            differs(
                "names",
                "names = \"m\"\nmarks = [{ name = \"2\", label = \"{name}\" }]",
            )
            .from("marks = [{ name = \"2\", label = \"{name}\" }]"),
            w("series", "series = [{ column = \"a\" }]"),
            w("marks", "marks = [{ x = 1, label = \"first\" }]"),
        ]);
    vec![line, area, bar, scatter]
}

/// The tables inside a chart.
fn chart_tables() -> Vec<Place> {
    let around = |line: &str| format!("[figure]\ntitle = \"T\"\n[chart.c]\n{DATA}\n{line}\n");
    let inline = |name, schema, figure: String| {
        Place::new(name, Some(schema), &figure).inline(Inline::Braces)
    };
    let x = inline(
        "chart x",
        "/$defs/chart/properties/x",
        around("x = { @ }\nkind = \"scatter\"\nseries = [{ column = \"b\" }]"),
    )
    .given("column", "column = \"a\"")
    .takes([
        w("column", "column = \"b\""),
        w("title", "title = \"Kilos\""),
        w("unit", "unit = \"kg\"")
            .from("title = \"Kilos\"")
            .with("kind = \"scatter\"", "kind = \"scatter\""),
        w("time", "time = \"unix\""),
        w("scale", "scale = \"log\""),
    ]);
    let y = inline(
        "chart y",
        "/$defs/chart/properties/y",
        around(&format!("y = {{ @ }}\nx = \"m\"\n{SERIES}")),
    )
    .takes([
        w("title", "title = \"Loaves\""),
        w("unit", "unit = \"kg\""),
        w("from", "from = -10"),
        w("to", "to = 50"),
        w("scale", "scale = \"log\""),
    ]);
    let series = inline(
        "chart series[]",
        "/$defs/chart/properties/series/items",
        around("x = \"m\"\nseries = [{ @ }, { column = \"b\" }]"),
    )
    .given("column", "column = \"a\"")
    .takes([
        w("column", "column = \"b\", label = \"again\"").from("column = \"a\", label = \"again\""),
        w("value", "value = \"q\", label = \"one\"")
            .from("value = \"p\", label = \"one\"")
            .without(&["column"])
            .with(
                "data = { m = [1, 2, 3], a = [1, 3, 2], b = [2, 4, 5] }",
                "by = \"g\"\ny = { unit = \"u\" }\ndata = { m = [1, 1], g = [\"p\", \"q\"], v = [1, 2] }",
            )
            .with("{ column = \"b\" }", "{ column = \"v\" }"),
        w("label", "label = \"Rye\""),
        w("color", "color = \"red\""),
        w("end_label", "end_label = false"),
    ]);
    let lines = inline(
        "chart lines[]",
        "/$defs/chart/properties/lines/items",
        around(&format!("x = \"m\"\n{SERIES}\nlines = [{{ @ }}]")),
    )
    .given("y", "y = 2")
    .given("label", "label = \"floor\"")
    .takes([
        w("y", "y = 3"),
        w("label", "label = \"ceiling\""),
        w("color", "color = \"red\""),
        w("label_offset", "label_offset = [0, -12]"),
    ]);
    let bands = inline(
        "chart bands[]",
        "/$defs/chart/properties/bands/items",
        around(&format!("x = \"m\"\n{SERIES}\nbands = [{{ @ }}]")),
    )
    .given("y", "y = [1, 2]")
    .given("label", "label = \"usual\"")
    .takes([
        w("y", "y = [2, 4]"),
        w("x", "x = [1, 2]").without(&["y"]).from("x = [2, 3]"),
        w("label", "label = \"rare\""),
        w("color", "color = \"red\""),
        w("label_offset", "label_offset = [0, -12]"),
    ]);
    let marks = inline(
        "chart marks[]",
        "/$defs/chart/properties/marks/items",
        around(&format!(
            "kind = \"scatter\"\nnames = \"m\"\nx = \"a\"\n{SERIES}\nmarks = [{{ @ }}]"
        )),
    )
    .given("x", "x = 1")
    .given("series", "series = \"a\"")
    .given("label", "label = \"here\"")
    .takes([
        w("x", "x = 3"),
        w("name", "name = \"2\"")
            .without(&["x"])
            .from("name = \"3\""),
        w("series", "series = \"b\""),
        w("label", "label = \"there\""),
        w("note", "note = \"a second line\""),
        w("label_offset", "label_offset = [20, -20]"),
    ]);
    vec![x, y, series, lines, bands, marks]
}

/// Heat maps and waffles, standing alone or in a box of a diagram.
fn cell_charts(figure: &str, names: [&'static str; 3]) -> Vec<Place> {
    let [matrix, calendar, waffle] = names;
    let cells = "data = { d = [\"mon\", \"mon\", \"tue\", \"tue\"], h = [\"am\", \"pm\", \"am\", \"pm\"], n = [1, 2, 3, 4] }";
    let days = "data = { d = [\"2026-03-02\", \"2026-03-03\", \"2026-03-09\"], n = [1, 2, 4] }";
    let keys = || {
        vec![
            w("kind", "kind = \"line\", "),
            w("subtitle", "subtitle = \"Under it\""),
            w("source", "source = \"From a ledger\""),
            differs("separator", "separator = \";\"\ndecimal = \",\"")
                .from("separator = \",\"\ndecimal = \",\"")
                .without(&["data", "x", "y", "value"])
                .with("[chart.c]\n", "[chart.c]\ndata = \"semi.csv\"\nx = \"m\"\ny = \"m\"\nvalue = \"a\"\n"),
            differs("decimal", "decimal = \",\"")
                .from("decimal = \".\"")
                .without(&["data", "x", "y", "value"])
                .with("[chart.c]\n", "[chart.c]\ndata = \"semi.csv\"\nseparator = \";\"\nx = \"m\"\ny = \"m\"\nvalue = \"a\"\n"),
            w("color", "color = \"red\""),
            w("steps", "steps = 2"),
            w("range", "range = [0, 20]"),
            w("mid", "mid = 2.5"),
            w("low_color", "mid = 2.5\nlow_color = \"red\"").from("mid = 2.5"),
            w("high_color", "mid = 2.5\nhigh_color = \"red\"").from("mid = 2.5"),
            w("values", "values = true"),
            w("unit", "unit = \"loaves\""),
            w("size", "size = [600, 400]"),
        ]
    };
    let matrix = Place::new(matrix, Some("/$defs/heatmap"), figure)
        .given("kind", "kind = \"heatmap\"")
        .given("data", cells)
        .given("x", "x = \"d\"")
        .given("y", "y = \"h\"")
        .given("value", "value = \"n\"")
        .takes(keys())
        .takes([
            w("data", "data = { d = [\"wed\", \"wed\"], h = [\"am\", \"pm\"], n = [5, 1] }"),
            w("x", "x = \"h\"\ny = \"d\"").from("x = \"d\"\ny = \"h\"").without(&["y"]),
            w("y", "y = \"k\"\ndata = { d = [\"mon\", \"tue\"], h = [\"am\", \"am\"], k = [\"p\", \"q\"], n = [1, 2] }")
                .from("y = \"h\"\ndata = { d = [\"mon\", \"tue\"], h = [\"am\", \"am\"], k = [\"p\", \"q\"], n = [1, 2] }")
                .without(&["data"]),
            w("value", "value = \"m\"\ndata = { d = [\"mon\", \"tue\"], h = [\"am\", \"pm\"], n = [1, 2], m = [9, 3] }")
                .from("value = \"n\"\ndata = { d = [\"mon\", \"tue\"], h = [\"am\", \"pm\"], n = [1, 2], m = [9, 3] }")
                .without(&["data"]),
            w("x_order", "x_order = [\"tue\", \"mon\"]"),
            w("y_order", "y_order = [\"pm\", \"am\"]"),
        ]);
    let calendar = Place::new(calendar, Some("/$defs/heatmap"), figure)
        .given("kind", "kind = \"heatmap\"")
        .given("data", days)
        .given("x", "x = \"d\"")
        .given("value", "value = \"n\"")
        .takes(keys())
        .takes([
            w("data", "data = { d = [\"2026-03-04\"], n = [7] }"),
            w("x", "x = \"e\"\ndata = { d = [\"2026-03-02\"], e = [\"2026-05-04\"], n = [1] }")
                .from("x = \"d\"\ndata = { d = [\"2026-03-02\"], e = [\"2026-05-04\"], n = [1] }")
                .without(&["data"]),
            w("value", "value = \"m\"\ndata = { d = [\"2026-03-02\", \"2026-03-03\"], n = [1, 2], m = [9, 3] }")
                .from("value = \"n\"\ndata = { d = [\"2026-03-02\", \"2026-03-03\"], n = [1, 2], m = [9, 3] }")
                .without(&["data"]),
            w("y", "y = \"d\""),
            no("x_order", "x_order = [\"a\"]"),
            no("y_order", "y_order = [\"a\"]"),
        ]);
    let waffle = Place::new(waffle, Some("/$defs/waffle"), figure)
        .given("kind", "kind = \"waffle\"")
        .given("parts", "parts = [{ label = \"Rye\", count = 30 }]")
        .takes([
            Witness::refused_elsewhere("kind", "kind = \"line\""),
            w("subtitle", "subtitle = \"Under it\""),
            w("source", "source = \"From a ledger\""),
            w("rows", "rows = 5"),
            w("columns", "columns = 20"),
            w("parts", "parts = [{ label = \"Wheat\", count = 40 }]"),
            w("size", "size = [600, 400]"),
        ]);
    // A chart of another kind refuses the keys of a heat map and so is not one any more.
    let turned =
        |place: Place| place.takes([Witness::refused_elsewhere("kind", "kind = \"waffle\"")]);
    vec![turned(matrix), turned(calendar), waffle]
}

fn timeline() -> Vec<Place> {
    let figure = "[figure]\ntitle = \"T\"\n[chart.c]\n@\n";
    let spans = "spans = [{ lane = \"one\", label = \"first\", from = \"2026-03-02\", to = \"2026-03-20\" }]";
    let whole = Place::new("timeline", Some("/$defs/timeline"), figure)
        .given("kind", "kind = \"timeline\"")
        .given("lanes", "lanes = [\"one\", \"two\"]")
        .given("spans", spans)
        .takes([
            Witness::refused_elsewhere("kind", "kind = \"line\""),
            w("subtitle", "subtitle = \"Under it\""),
            w("source", "source = \"From a ledger\""),
            w("lanes", "lanes = [\"one\", \"three\"]"),
            w("spans", "spans = [{ lane = \"two\", label = \"other\", from = \"2026-03-02\", to = \"2026-03-09\" }]"),
            w("points", "points = [{ lane = \"two\", label = \"day\", at = \"2026-03-09\" }]"),
            w("x", "x = { title = \"March\" }"),
            w("lines", "lines = [{ x = \"2026-03-09\", label = \"now\" }]"),
            w("bands", "bands = [{ x = [\"2026-03-09\", \"2026-03-12\"], label = \"closed\" }]"),
            w("size", "size = [700, 300]"),
        ]);
    let around =
        |line: &str| format!("[figure]\ntitle = \"T\"\n[chart.c]\nkind = \"timeline\"\n{line}\n");
    let inline = |name, schema, figure: String| {
        Place::new(name, Some(schema), &figure).inline(Inline::Braces)
    };
    let lanes = inline(
        "timeline lanes[]",
        "/$defs/timeline/properties/lanes/items",
        around(&format!("lanes = [{{ @ }}]\n{spans}")),
    )
    .given("name", "name = \"one\"")
    .takes([
        w("name", "name = \"one\", color = \"red\"")
            .from("name = \"one\"")
            .with("[chart.c]\n", "[chart.c]\nsubtitle = \"s\"\n"),
        w("color", "color = \"red\""),
    ]);
    let item = |name, schema, list: &str| {
        inline(
            name,
            schema,
            around(&format!(
                "lanes = [\"one\", \"two\"]\n{list} = [{{ @ }}, {{ lane = \"two\", label = \"zero\", id = \"zero\", from = \"2026-02-02\", to = \"2026-02-04\" }}]"
            )),
        )
    };
    let span_keys = || {
        [
            w("id", "id = \"first\""),
            w("lane", "lane = \"two\""),
            w("label", "label = \"other\""),
            w("color", "color = \"red\""),
            w("after", "after = \"zero\""),
        ]
    };
    let span = item(
        "timeline spans[]",
        "/$defs/timeline/properties/spans/items",
        "spans",
    )
    .given("lane", "lane = \"one\"")
    .given("label", "label = \"first\"")
    .given("from", "from = \"2026-03-02\"")
    .given("to", "to = \"2026-03-20\"")
    .takes(span_keys())
    .takes([
        w("from", "from = \"2026-03-09\""),
        w("to", "to = \"2026-03-27\""),
    ]);
    let point = inline(
        "timeline points[]",
        "/$defs/timeline/properties/points/items",
        around("lanes = [\"one\", \"two\"]\npoints = [{ @ }]\nspans = [{ lane = \"two\", label = \"zero\", id = \"zero\", from = \"2026-02-02\", to = \"2026-02-04\" }]"),
    )
    .given("lane", "lane = \"one\"")
    .given("label", "label = \"first\"")
    .given("at", "at = \"2026-03-09\"")
    .takes(span_keys())
    .takes([w("at", "at = \"2026-03-20\"")]);
    let x = inline(
        "timeline x",
        "/$defs/timeline/properties/x",
        around(&format!("x = {{ @ }}\nlanes = [\"one\"]\n{spans}")),
    )
    .takes([
        w("from", "from = \"2026-01-01\""),
        w("to", "to = \"2026-05-01\""),
        w("title", "title = \"Spring\""),
    ]);
    let line = inline(
        "timeline lines[]",
        "/$defs/timeline/properties/lines/items",
        around(&format!("lines = [{{ @ }}]\nlanes = [\"one\"]\n{spans}")),
    )
    .given("x", "x = \"2026-03-09\"")
    .given("label", "label = \"now\"")
    .takes([
        w("x", "x = \"2026-03-12\""),
        w("label", "label = \"then\""),
        w("color", "color = \"red\""),
        w("label_offset", "label_offset = [20, 0]"),
    ]);
    let band = inline(
        "timeline bands[]",
        "/$defs/timeline/properties/bands/items",
        around(&format!("bands = [{{ @ }}]\nlanes = [\"one\"]\n{spans}")),
    )
    .given("x", "x = [\"2026-03-09\", \"2026-03-12\"]")
    .given("label", "label = \"closed\"")
    .takes([
        w("x", "x = [\"2026-03-12\", \"2026-03-16\"]"),
        w("label", "label = \"open\""),
        w("color", "color = \"red\""),
    ]);
    let part = Place::new(
        "waffle parts[]",
        Some("/$defs/waffle/properties/parts/items"),
        "[figure]\ntitle = \"T\"\n[chart.c]\nkind = \"waffle\"\nparts = [{ @ }]\n",
    )
    .inline(Inline::Braces)
    .given("label", "label = \"Rye\"")
    .given("count", "count = 30")
    .takes([
        w("label", "label = \"Wheat\""),
        w("count", "count = 40"),
        w("color", "color = \"red\""),
    ]);
    vec![whole, lanes, span, point, x, line, band, part]
}

/// Every place.
pub fn all() -> Vec<Place> {
    let alone = "[figure]\ntitle = \"T\"\n[chart.c]\n@\n";
    let boxed = "[figure]\nareas = \"c b\"\n[box.b]\n[chart.c]\n@\n";
    let mut all = figure();
    all.extend(boxes());
    all.extend(edges());
    all.extend(beside());
    all.extend(packs());
    all.extend(series_charts(alone, ["line", "area", "bar", "scatter"]));
    all.extend(series_charts(
        boxed,
        [
            "line in a box",
            "area in a box",
            "bar in a box",
            "scatter in a box",
        ],
    ));
    all.extend(chart_tables());
    all.extend(cell_charts(alone, ["matrix", "calendar", "waffle"]));
    all.extend(cell_charts(
        boxed,
        ["matrix in a box", "calendar in a box", "waffle in a box"],
    ));
    all.extend(timeline());
    all
}
