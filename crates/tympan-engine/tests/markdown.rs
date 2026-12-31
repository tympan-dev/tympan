//! The markers: what is read, what is refused and what is written back.

use tympan_engine::Scale;
use tympan_engine::markdown::{Document, block, scan, splice};

/// Renders every figure of a text with the alt `A <figure> & "more".`.
fn rendered(text: &str) -> String {
    let found = scan(text);
    assert_eq!(found.faults, [], "{text:?}");
    let blocks: Vec<_> = found
        .markers
        .iter()
        .map(|marker| (marker, block(marker, "A <figure> & \"more\".", Some(506))))
        .collect();
    splice(text, &blocks)
}

fn sources(found: &Document) -> Vec<&str> {
    found.markers.iter().map(|m| m.source.as_str()).collect()
}

const BLOCK: &str = "<picture>\n  <source media=\"(prefers-color-scheme: dark)\" \
                     srcset=\"f/a.dark.svg\">\n  <img alt=\"A &lt;figure&gt; &amp; \
                     &quot;more&quot;.\" src=\"f/a.light.svg\">\n</picture>\n\n";

#[test]
fn the_markup_is_inserted_once_and_nothing_else_moves() {
    let text = "# T\n\n<!-- tympan: f/a.toml -->\n\ntext \t \n";
    let once = rendered(text);
    assert_eq!(
        once,
        format!("# T\n\n<!-- tympan: f/a.toml -->\n{BLOCK}<!-- /tympan -->\n\ntext \t \n")
    );
    assert_eq!(rendered(&once), once);
    let marker = scan(&once).markers.remove(0);
    assert_eq!((marker.line, marker.body(&once)), (3, Some(BLOCK)));
    assert!(marker.replaceable(&once));
}

#[test]
fn line_endings_marks_and_indentation_are_kept() {
    let lf = "- item\n\n  <!-- tympan: f/a.toml -->\nafter";
    let once = rendered(lf);
    assert!(once.contains("\n  <picture>\n") && once.ends_with("  <!-- /tympan -->\nafter"));
    let crlf = format!("\u{feff}{}", lf.replace('\n', "\r\n"));
    let written = rendered(&crlf);
    assert_eq!(written, format!("\u{feff}{}", once.replace('\n', "\r\n")));
    assert_eq!(rendered(&written), written);
    // At the very end, with and without the last line ending.
    for text in [
        "<!-- tympan: f/a.toml -->",
        "x\r\n<!-- tympan: f/a.toml -->",
    ] {
        let once = rendered(text);
        assert!(
            once.starts_with(text) && once.ends_with("<!-- /tympan -->"),
            "{once:?}"
        );
        assert_eq!(rendered(&once), once);
    }
}

#[test]
fn code_and_comments_are_not_read() {
    for text in [
        "```\n<!-- tympan: no.toml -->\n```\n",
        "````md\n```\n<!-- tympan: no.toml -->\n````\n",
        "~~~\n<!-- tympan: no.toml -->\n",
        "```\n> ```\n<!-- tympan: no.toml -->\n```\n",
        "- ```\n  <!-- tympan: no.toml -->\n  ```\n",
        "- item\n\n      ```\n      <!-- tympan: no.toml -->\n      ```\n",
        "> ```\n> <!-- tympan: no.toml -->\n> ```\n",
        "text\n\n    <!-- tympan: no.toml -->\n",
        "    <!-- tympan: no.toml -->\n",
        "Write `<!-- tympan: no.toml -->` here.\n",
        "A span `over\n<!-- tympan: no.toml -->\nlines` here.\n",
        "<!--\n<!-- tympan: no.toml\n-->\n",
        "<pre>\n<!-- tympan: no.toml -->\n</pre>\n",
        "<!-- a note about tympan -->\n",
    ] {
        let found = scan(text);
        assert_eq!(
            (sources(&found), found.faults.len()),
            (vec![], 0),
            "{text:?}"
        );
    }
}

#[test]
fn what_ends_is_read_again() {
    for text in [
        "```\ncode\n```\n<!-- tympan: yes.toml -->\n",
        "- ```\n  unclosed\n\nout\n\n<!-- tympan: yes.toml -->\n",
        "> ```\n> unclosed\n\n<!-- tympan: yes.toml -->\n",
        "<!-- a\nnote -->\n<!-- tympan: yes.toml -->\n",
        "<!--> <!-- tympa -->\n<!-- tympan: yes.toml -->\n",
        "A lone <!-- in a sentence.\n\n<!-- tympan: yes.toml -->\n",
        "A lone <!-- in a sentence.\n<!-- tympan: yes.toml -->\n",
        "A lone ` backtick.\n<!-- tympan: yes.toml -->\n",
        "```inline``` code\n<!-- tympan: yes.toml -->\n",
    ] {
        let found = scan(text);
        assert_eq!(
            sources(&found),
            ["yes.toml"],
            "{text:?}: {:?}",
            found.faults
        );
    }
}

#[test]
fn a_marker_that_cannot_be_used_is_never_skipped_silently() {
    for (text, part) in [
        ("<!--tympan a.toml-->\n", "not a tympan marker"),
        ("<!-- Tympan: a.toml -->\n", "not a tympan marker"),
        ("<!-- tympan: -->\n", "not a tympan marker"),
        ("<!-- tympan: a.toml width=3 -->\n", "go with format=png"),
        ("<!-- tympan: a.toml format=png -->\n", "needs the width"),
        ("<!-- tympan: a.toml format=gif -->\n", "'format=gif'"),
        ("<!-- tympan: a.toml format=png width=0 -->\n", "'width=0'"),
        (
            "<!-- tympan: a.toml upscale=true -->\n",
            "go with format=png",
        ),
        (
            "<!-- tympan: a.toml format=svg upscale=false -->\n",
            "go with format=png",
        ),
        (
            "<!-- tympan: a.toml format=png width=3 upscale=yes -->\n",
            "'upscale=yes'",
        ),
        (
            "<!-- tympan: a.toml format=png width=3 upscale=false upscale=true -->\n",
            "'upscale=true'",
        ),
        ("<!-- tympan: a.toml\n-->\n", "not closed"),
        ("see <!-- tympan: a.toml -->\n", "not read"),
        ("> <!-- tympan: a.toml -->\n", "not read"),
        ("- <!-- tympan: a.toml -->\n", "not read"),
        ("- item\n\n    <!-- tympan: a.toml -->\n", "not read"),
        ("<!-- /tympan -->\n", "closes no marker"),
        (
            "<!-- tympan: a.toml -->\n\n![a](a.light.svg)\n",
            "An image follows",
        ),
        (
            "<!-- tympan: a.toml -->\n<picture>\n</picture>\n",
            "An image follows",
        ),
    ] {
        let found = scan(text);
        assert_eq!(found.faults.len(), 1, "{text:?}: {found:?}");
        assert!(
            found.faults[0].message.contains(part),
            "{:?}",
            found.faults[0]
        );
        assert_eq!(sources(&found), Vec::<&str>::new(), "{text:?}");
    }
}

#[test]
fn only_image_markup_is_replaced() {
    let held = |body: &str| {
        let text = format!("<!-- tympan: a.toml -->\n{body}<!-- /tympan -->\n");
        scan(&text).markers[0].replaceable(&text)
    };
    assert!(held(""));
    assert!(held(
        "\n<picture>\n <img src=\"old.light.svg\" alt=\"x\">\n</picture>\n"
    ));
    for body in [
        "A sentence the author wrote.\n",
        "<img src=\"photo.jpg\">\n",
        "<img src=\"a.light.svg\"> and more\n",
        "<img src=\"a.light.svg\"><b>more</b>\n",
    ] {
        assert!(!held(body), "{body:?}");
    }
}

#[test]
fn a_png_marker_names_png_files_and_the_width_shown() {
    let once = rendered("<!-- tympan: f/a.toml format=png width=600 scale=2 -->\n");
    assert!(once.contains("srcset=\"f/a.dark.png\""));
    assert!(once.contains("width=\"506\" src=\"f/a.light.png\">"));
    assert_eq!(rendered(&once), once);
    let marker = scan(&once).markers.remove(0);
    assert!(marker.replaceable(&once));
    let png = marker.png.unwrap();
    assert_eq!(
        (png.width, png.scales, png.upscale),
        (600, vec![Scale::TWO], None)
    );
}

#[test]
fn several_scales_are_named_in_srcset() {
    let once = rendered("<!-- tympan: f/a.toml format=png width=600 scale=1,1.5,2 -->\n");
    assert!(
        once.contains("srcset=\"f/a.dark.png, f/a@1.5x.dark.png 1.5x, f/a@2x.dark.png 2x\">"),
        "{once}"
    );
    assert!(
        once.contains(
            "src=\"f/a.light.png\" srcset=\"f/a@1.5x.light.png 1.5x, f/a@2x.light.png 2x\">"
        ),
        "{once}"
    );
    // What was written is known again, so another run replaces it.
    assert_eq!(rendered(&once), once);
    assert!(scan(&once).markers[0].replaceable(&once));
    // A list starts at 1 and rises.
    for scales in ["1.5,2", "1,2,1.5", "1,1", "1,", "1.1"] {
        let marker = format!("<!-- tympan: a.toml format=png width=600 scale={scales} -->\n");
        let found = scan(&marker);
        assert!(found.markers.is_empty(), "{scales}");
        assert_eq!(found.faults.len(), 1, "{scales}");
    }
}

#[test]
fn a_kit_is_named_in_the_marker_and_figures_keep_their_order() {
    let found = scan("<!-- tympan: a.toml -->\n<!-- tympan: ../b.toml kit=kits/mine -->\n");
    assert_eq!(sources(&found), ["a.toml", "../b.toml"]);
    assert_eq!(found.markers[1].kit.as_deref(), Some("kits/mine"));
}
