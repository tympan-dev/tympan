//! The commands and their options.

use super::*;

pub(super) const fn opt(
    flag: Flag,
    long: &'static str,
    value: &'static str,
    help: &'static str,
) -> Opt {
    Opt {
        flag,
        short: "",
        long,
        value,
        help,
    }
}

pub(super) const fn out(help: &'static str) -> Opt {
    Opt {
        flag: Flag::Out,
        short: "-o",
        long: "--output",
        value: "OUT",
        help,
    }
}

pub(super) const THEME: Opt = opt(
    Flag::Theme,
    "--theme",
    "NAME",
    "the kit theme (default: the figure's theme, else light)",
);

pub(super) const KIT: Opt = opt(
    Flag::Kit,
    "--kit",
    "DIR",
    "the kit in DIR (default: the figure's, else built-in)",
);

pub(super) const FORMAT: Opt = opt(
    Flag::Format,
    "--format",
    "json|text",
    "how the report is printed (default: json)",
);

pub(super) const GEOMETRY: Opt = opt(
    Flag::Geometry,
    "--geometry",
    "",
    "add where every item was placed (json only)",
);

pub(super) const PLAN: Opt = opt(
    Flag::Plan,
    "--plan",
    "",
    "check: add how to draw it in another app (json only)",
);

pub(super) const BEFORE: Opt = opt(
    Flag::Before,
    "--before",
    "OLD",
    "check: what changed since OLD; - is standard input",
);

pub(super) const DENY_WARNINGS: Opt = opt(
    Flag::DenyWarnings,
    "--deny-warnings",
    "",
    "warnings fail the run",
);

pub(super) const WIDTH: Opt = opt(
    Flag::Width,
    "--width",
    "PX",
    "png, gif: maximum width in pixels (default: natural)",
);

pub(super) const SCALE: Opt = opt(
    Flag::Scale,
    "--scale",
    "N",
    "device pixels per pixel of width, as 1.5 (default: 1)",
);

pub(super) const UPSCALE: Opt = opt(
    Flag::Upscale,
    "--upscale",
    "",
    "allow a wider page to enlarge the figure",
);

pub(super) const SNAP_WIDTH: Opt = opt(
    Flag::SnapWidth,
    "--snap-width",
    "PX",
    "svg: snap to whole pixels up to this width",
);

pub(super) const SELECTABLE_TEXT: Opt = opt(
    Flag::SelectableText,
    "--selectable-text",
    "",
    "svg: write <text> with embedded subsetted WOFF2 fonts",
);

pub(super) const THEMES: Opt = opt(
    Flag::Themes,
    "--themes",
    "light,dark",
    "render: a file to each theme, as OUT.light.svg",
);

pub(super) const TRANSPARENT: Opt = opt(
    Flag::Transparent,
    "--transparent",
    "",
    "svg, png: leave the theme's paper out",
);

pub(super) const FRAMES: Opt = opt(
    Flag::Frames,
    "--frames",
    "",
    "svg, png: a file to each `reveal` frame, f.1.png on",
);

pub(super) const CODE: Opt = opt(
    Flag::Code,
    "--code",
    "CODE",
    "fix: limit to this code (repeatable)",
);

pub(super) const FIX_INDEX: Opt = opt(
    Flag::Fix,
    "--fix",
    "N",
    "fix: take the Nth fix (needs one --code)",
);

pub(super) const DRY_RUN: Opt = opt(
    Flag::DryRun,
    "--dry-run",
    "",
    "report what would change; write nothing",
);

pub(super) const KEEP: Opt = opt(
    Flag::Keep,
    "--keep",
    "",
    "arrange: keep boxes already in areas pinned (default)",
);

pub(super) const ALL: Opt = opt(
    Flag::All,
    "--all",
    "",
    "arrange: re-arrange every box, ignoring prior areas",
);

pub(super) const JUDGED: [&str; 3] = [
    "the figure passed",
    "it has findings",
    "the input could not be used",
];

pub const CHECK: Cmd = Cmd {
    name: "check",
    usage: "check FIGURE [options]",
    short: "report only",
    about: "Lay out a figure and report on it; nothing is written.",
    options: &[
        THEME,
        KIT,
        FORMAT,
        GEOMETRY,
        PLAN,
        BEFORE,
        DENY_WARNINGS,
        Opt {
            help: "width to check (default: target.width_px, else 830)",
            ..WIDTH
        },
        SCALE,
        UPSCALE,
    ],
    example: "check figure.toml --format text",
    exit: JUDGED,
};

pub const RENDER: Cmd = Cmd {
    name: "render",
    usage: "render FIGURE -o OUT.svg|OUT.png|OUT.gif [options]",
    short: "",
    about: "Draw a figure and report on it; a failed run writes nothing.",
    options: &[
        out("the file to write: .svg, .png or .gif (required)"),
        THEME,
        KIT,
        FORMAT,
        GEOMETRY,
        DENY_WARNINGS,
        WIDTH,
        SCALE,
        SNAP_WIDTH,
        SELECTABLE_TEXT,
        UPSCALE,
        THEMES,
        TRANSPARENT,
        FRAMES,
    ],
    example: "render figure.toml -o figure.png --width 830",
    exit: JUDGED,
};

pub const FIX: Cmd = Cmd {
    name: "fix",
    usage: "fix FIGURE [options]",
    short: "apply tried fixes to a figure",
    about: "Apply tried fixes to a figure, checking after each; keep only improvements.",
    options: &[
        CODE,
        FIX_INDEX,
        DRY_RUN,
        out("write the fixed figure to OUT (default: in place)"),
        THEME,
        KIT,
        FORMAT,
        DENY_WARNINGS,
        Opt {
            help: "width to check (default: target.width_px, else 830)",
            ..WIDTH
        },
        SCALE,
        UPSCALE,
    ],
    example: "fix figure.toml --dry-run --format text",
    exit: JUDGED,
};

pub const MD_RENDER: Cmd = Cmd {
    name: "md render",
    usage: "md render FILE.md...",
    short: "write the figures Markdown files name",
    about: "Draw the figures Markdown files name, light and dark.",
    options: &[FORMAT, DENY_WARNINGS, UPSCALE],
    example: "md render README.md",
    exit: [
        "the images and the markup are written",
        "a figure has findings",
        "a file, a marker or a figure could not be used",
    ],
};

pub const MD_CHECK: Cmd = Cmd {
    name: "md check",
    usage: "md check FILE.md...",
    short: "exit 1 if any of them is out of date",
    about: "Tell whether the figures of Markdown files are up to date.",
    options: &[FORMAT, DENY_WARNINGS, UPSCALE],
    example: "md check README.md",
    exit: [
        "every image and its markup are up to date",
        "one is stale or missing, or a figure has findings",
        "a file, a marker or a figure could not be used",
    ],
};

pub const EXPLAIN: Cmd = Cmd {
    name: "explain",
    usage: "explain CODE",
    short: "what a diagnostic code means",
    about: "Print what a diagnostic code means and what to do about it.",
    options: &[],
    example: "explain G004",
    exit: ["the entry is printed", "", "there is no such code"],
};

pub const GUIDE: Cmd = Cmd {
    name: "guide",
    usage: "guide [TOPIC]",
    short: "how to write a figure; read it first",
    about: "Print the guide to writing a figure, or its part on TOPIC.",
    options: &[],
    example: "guide charts",
    exit: ["the guide is printed", "", "there is no such topic"],
};

pub const KIT_CHECK: Cmd = Cmd {
    name: "kit check",
    usage: "kit check DIR [-o OUT.svg|.png]",
    short: "read a kit alone, draw its specimen",
    about: "Read a kit by itself and report its faults.",
    options: &[
        out("draw the specimen to OUT.svg or OUT.png (default: no)"),
        FORMAT,
        DENY_WARNINGS,
    ],
    example: "kit check house -o specimen.svg",
    exit: [
        "the kit passed",
        "it has findings",
        "the kit could not be used",
    ],
};

pub const SCHEMA: Cmd = Cmd {
    name: "schema",
    usage: "schema figure|kit|plan",
    short: "the JSON Schema of each format",
    about: "Print the JSON Schema of a figure, a kit's kit.toml or a drawing plan.",
    options: &[],
    example: "schema figure",
    exit: ["the schema is printed", "", "there is no such schema"],
};

pub const ARRANGE: Cmd = Cmd {
    name: "arrange",
    usage: "arrange FIGURE [options]",
    short: "find and write a clean areas grid",
    about: "Search grid arrangements, check finalists, and write `areas` back.",
    options: &[
        KEEP,
        ALL,
        DRY_RUN,
        out("write the arranged figure to OUT instead of FIGURE"),
        THEME,
        KIT,
        FORMAT,
        DENY_WARNINGS,
        Opt {
            help: "width to check (default: target.width_px, else 830)",
            ..WIDTH
        },
        SCALE,
        UPSCALE,
    ],
    example: "arrange passes.toml --format text",
    exit: JUDGED,
};

pub const MCP: Cmd = Cmd {
    name: "mcp",
    usage: "mcp",
    short: "JSON-RPC 2.0 MCP server on stdio",
    about: "Serve Tympan tools (guide, check, render, fix, arrange) over stdio.",
    options: &[],
    example: "mcp",
    exit: ["closed cleanly on EOF", "", "bad arguments"],
};

/// Every command, in the order `tympan --help` lists them.
pub const COMMANDS: [&Cmd; 11] = [
    &CHECK, &RENDER, &FIX, &ARRANGE, &MCP, &MD_RENDER, &MD_CHECK, &EXPLAIN, &GUIDE, &KIT_CHECK,
    &SCHEMA,
];
