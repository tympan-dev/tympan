//! Warnings that an `[[allow]]` excuses (#319): a figure for each code that can be accepted, what
//! is refused, and that whether an exception is used does not depend on the run.

use std::path::{Path, PathBuf};
use tympan_model::scale::Scale;

use tympan_engine::fixes::apply;
use tympan_engine::{Bare, KitFiles, Options, Report, Want, run};

/// Each code with a figure whose one warning of that code is excused.
const ACCEPTED: [(&str, &str); 32] = [
    ("W001", include_str!("fixtures/accept/w001.toml")),
    ("W002", include_str!("fixtures/accept/w002.toml")),
    ("W003", include_str!("fixtures/accept/w003.toml")),
    ("W029", include_str!("fixtures/accept/w029.toml")),
    ("W014", include_str!("fixtures/accept/w014-default.toml")),
    ("W028", include_str!("fixtures/accept/w028.toml")),
    ("W007", include_str!("fixtures/accept/w007.toml")),
    ("W008", include_str!("fixtures/accept/w008.toml")),
    ("W009", include_str!("fixtures/accept/w009.toml")),
    ("W010", include_str!("fixtures/accept/w010.toml")),
    ("W011", include_str!("fixtures/accept/w011.toml")),
    ("W012", include_str!("fixtures/accept/w012.toml")),
    ("W013", include_str!("fixtures/accept/w013.toml")),
    ("W014", include_str!("fixtures/accept/w014.toml")),
    ("W015", include_str!("fixtures/accept/w015.toml")),
    ("W016", include_str!("fixtures/accept/w016.toml")),
    ("W017", include_str!("fixtures/accept/w017.toml")),
    ("W018", include_str!("fixtures/accept/w018.toml")),
    ("W019", include_str!("fixtures/accept/w019.toml")),
    ("W020", include_str!("fixtures/accept/w020.toml")),
    ("W014", include_str!("fixtures/accept/w014-chart.toml")),
    ("W001", include_str!("fixtures/accept/w001-timeline.toml")),
    ("W007", include_str!("fixtures/accept/w007-timeline.toml")),
    ("W007", include_str!("fixtures/accept/w007-band.toml")),
    ("W014", include_str!("fixtures/accept/w014-timeline.toml")),
    ("W021", include_str!("fixtures/accept/w021.toml")),
    ("W022", include_str!("fixtures/accept/w022.toml")),
    ("W023", include_str!("fixtures/accept/w023.toml")),
    ("W024", include_str!("fixtures/accept/w024.toml")),
    ("W025", include_str!("fixtures/accept/w025.toml")),
    ("W026", include_str!("fixtures/accept/w026.toml")),
    ("W027", include_str!("fixtures/accept/w027.toml")),
];

/// The kit `w002.toml` names: the built-in one with a text too faint in its dark theme.
struct Faint(PathBuf);

impl KitFiles for Faint {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        std::fs::read(self.0.join(path)).ok()
    }
}

fn faint() -> Faint {
    Faint(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/accept/faint"))
}

fn faint_line() -> Faint {
    Faint(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/accept/faint-line"))
}

fn report(source: &str, theme: &str, want: Want) -> Report {
    let kit = faint();
    let line_kit = faint_line();
    let kit: Option<&dyn KitFiles> = if source.contains("kit = \"faint-line\"") {
        Some(&line_kit)
    } else if source.contains("kit = \"faint\"") {
        Some(&kit)
    } else {
        None
    };
    let options = Options {
        theme,
        want,
        geometry: false,
    };
    run("figure.toml", source.as_bytes(), kit, &options).report
}

fn checked(source: &str) -> Report {
    report(source, "", Want::ReportOnly)
}

fn codes(report: &Report) -> Vec<String> {
    let found = report.findings().diagnostics.iter();
    found.map(|d| d.code().to_string()).collect()
}

fn non_reading_codes(report: &Report) -> Vec<String> {
    report
        .findings()
        .diagnostics
        .iter()
        .filter(|d| !d.code().is_reading_rule())
        .map(|d| d.code().to_string())
        .collect()
}

fn excused(report: &Report) -> Vec<String> {
    let found = report.findings().excused.iter();
    found.map(|e| e.finding.code().to_string()).collect()
}

fn without_allow(source: &str) -> &str {
    source.split_once("[[allow]]").map_or(source, |(of, _)| of)
}

/// The theme a fixture's warning arises in.
fn theme_of(code: &str) -> &'static str {
    if matches!(code, "W002" | "W026") {
        "dark"
    } else {
        ""
    }
}

#[test]
fn each_warning_can_be_accepted() {
    for (code, source) in ACCEPTED {
        let theme = theme_of(code);
        let had = report(without_allow(source), theme, Want::ReportOnly);
        let warned: Vec<_> = had
            .findings()
            .diagnostics
            .iter()
            .filter(|d| d.code().to_string() == code)
            .collect();
        assert!(had.sound() && !warned.is_empty(), "{code}: {had:?}");
        if warned.iter().any(|d| d.blocks) {
            assert!(!had.ok(), "{code}: promoted rule must block before allow");
        } else {
            assert!(had.ok(), "{code}: {had:?}");
        }

        let found = report(source, theme, Want::ReportOnly);
        assert!(found.ok() && found.sound(), "{code}: {found:?}");
        if warned.iter().any(|d| d.code().is_reading_rule()) {
            assert!(!found.clean(), "{code}: excused reading rule is not clean");
        }
        assert!(
            !codes(&found).contains(&code.to_owned()),
            "{code}: {found:?}"
        );
        assert!(
            excused(&found).contains(&code.to_owned()),
            "{code}: {found:?}"
        );
        assert_eq!(
            found.findings().counts.warning,
            found.findings().diagnostics.len(),
            "{code}"
        );
        assert_eq!(
            found.findings().counts.excused,
            found.findings().excused.len(),
            "{code}"
        );
        for entry in found.findings().excused.as_slice() {
            assert!(entry.finding.fixes.is_empty(), "{code}");
            assert!(
                warned.iter().any(|d| d.message == entry.finding.message),
                "{code}"
            );
        }
    }
}

/// An exception is for its code and all its subjects: with another code, or another subject in
/// one place, it is unused (A001) and the warning stands. With too few or too many subjects it is
/// refused (S015), and the message says how many the code takes.
#[test]
fn an_exception_names_the_code_and_every_subject() {
    for (code, source) in ACCEPTED {
        let theme = theme_of(code);
        let (figure, allow) = source.split_once("[[allow]]").expect("an exception");
        let items = allow
            .lines()
            .find(|l| l.starts_with("items"))
            .expect("items");
        let max_line = allow.lines().find(|l| l.starts_with("max"));
        let named: Vec<&str> = items.split('"').skip(1).step_by(2).collect();
        let written = |items: &[&str], target_code: &str| {
            let items = items.join("\", \"");
            let max_suffix = if tympan_engine::Code::parse(target_code)
                .is_some_and(tympan_engine::Code::is_reading_rule)
            {
                max_line.map_or_else(|| "max = 10\n".to_owned(), |l| format!("{l}\n"))
            } else {
                String::new()
            };
            format!(
                "{figure}[[allow]]\ncode = \"{target_code}\"\nitems = [\"{items}\"]\n{max_suffix}reason = \"r\"\n"
            )
        };
        let order: Vec<&str> = named.iter().rev().copied().collect();
        let turned = report(&written(&order, code), theme, Want::ReportOnly);
        assert!(
            excused(&turned).contains(&code.to_owned()),
            "{code} in any order"
        );

        for n in 0..named.len() {
            let mut other = named.clone();
            other[n] = "nothing";
            let found = report(&written(&other, code), theme, Want::ReportOnly);
            assert!(
                codes(&found).contains(&"A001".to_owned()),
                "{code}: {found:?}"
            );
            assert!(
                codes(&found).contains(&code.to_owned()),
                "{code}: {found:?}"
            );
            assert!(
                !found.ok() && excused(&found).is_empty(),
                "{code}: {found:?}"
            );
        }
        // Another warning of as many subjects, which this figure does not give.
        let another = match named.len() {
            1 if code == "W004" => Some("W006"),
            1 => Some("W004"),
            2 if code == "W001" => Some("W007"),
            2 => Some("W001"),
            _ => None,
        };
        if let Some(another) = another {
            let found = report(&written(&named, another), theme, Want::ReportOnly);
            assert!(
                codes(&found).contains(&"A001".to_owned()),
                "{another}: {found:?}"
            );
            assert!(
                codes(&found).contains(&code.to_owned()),
                "{another}: {found:?}"
            );
        }
        let mut more = named.clone();
        more.push("nothing");
        let fewer: &[&str] = named.split_last().map_or(&[], |(_, rest)| rest);
        for wrong in [&more[..], fewer] {
            if wrong.is_empty() {
                continue;
            }
            let found = report(&written(wrong, code), theme, Want::ReportOnly);
            assert_eq!(codes(&found), ["S015"], "{code} {wrong:?}: {found:?}");
            let takes = ["one", "two", "three"][named.len() - 1];
            let said = &found.findings().diagnostics[0].message;
            assert!(said.contains(&format!("{code} takes {takes}: ")), "{said}");
        }
    }
}

/// Whether an exception is used is the figure's own matter: the same in every theme, for every
/// output and at every width asked on the command line.
#[test]
fn an_exception_is_used_or_not_whatever_the_run_asks() {
    let png = |width| Want::Png {
        width,
        scale: Scale::ONE,
        upscale: true,
    };
    let wants = [
        Want::ReportOnly,
        Want::Svg,
        png(Some(120)),
        png(Some(640)),
        png(Some(4000)),
        Want::SnappedSvg {
            width: 200,
            upscale: true,
        },
        Want::Bare(Bare::Png {
            width: Some(120),
            scale: Scale::ONE,
            upscale: true,
        }),
    ];
    for (code, source) in ACCEPTED {
        // And one that names nothing is A001 everywhere.
        let stale = format!(
            "{source}\n[[allow]]\ncode = \"W017\"\nitems = [\"nothing\"]\nreason = \"r\"\n"
        );
        for theme in ["light", "dark"] {
            for want in wants {
                for (source, used) in [(source, true), (stale.as_str(), false)] {
                    let found = report(source, theme, want);
                    // A file that cannot be had at this size says so, and nothing of exceptions.
                    let unused = codes(&found).contains(&"A001".to_owned());
                    assert_eq!(unused, !used, "{code} {theme} {want:?}: {found:?}");
                }
            }
        }
    }
}

/// A grid too small for any arrangement rules out a fix, not the original warning.
#[test]
fn a_failed_snap_neither_stales_an_exception_nor_promises_a_passing_fix() {
    let want = Want::Check {
        width: Some(1),
        scale: Scale::ONE,
        upscale: false,
        plan: false,
    };
    let source = include_str!("fixtures/accept/w028.toml");
    let used = report(source, "", want);
    assert_eq!(excused(&used), ["W028"]);
    assert!(codes(&used).contains(&"X002".to_owned()));
    let before = report(without_allow(source), "", want);
    let warning = before
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code().to_string() == "W028")
        .unwrap();
    assert!(warning.fixes.is_empty());

    let old = include_str!("fixtures/accept/w005.toml");
    let stale = report(old, "", want);
    let unused = stale
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code().to_string() == "A001")
        .unwrap();
    let fix = &unused.fixes[0];
    let after = report(&apply(old, fix.edits()).unwrap(), "", want);
    assert_eq!(non_reading_codes(&after), ["X002"]);
    assert!(!fix.ok());
    assert_eq!(fix.errors(), after.findings().counts.error);
}

#[test]
fn a_retired_exception_is_migrated_only_when_the_replacement_applies() {
    let old = include_str!("fixtures/accept/w005.toml");
    let shorter = old.replace("A rather long name", "A");
    for (source, expected) in [(old, vec!["W014"]), (shorter.as_str(), vec![])] {
        let report = checked(source);
        assert!(!report.ok(), "{report:?}");
        let unused = report
            .findings()
            .diagnostics
            .iter()
            .find(|d| d.code().to_string() == "A001")
            .unwrap();
        assert_eq!(unused.fixes.len(), 1, "{unused:?}");
        let fixed = apply(source, unused.fixes[0].edits()).unwrap();
        assert!(!fixed.contains("W005"));
        let after = checked(&fixed);
        assert!(after.ok(), "{fixed}: {after:?}");
        assert_eq!(excused(&after), expected);
    }
}

/// The default page stays excused at a narrow width, where the W014 of the command
/// line is given as always.
#[test]
fn a_width_asked_is_warned_of_beside_what_is_excused() {
    let narrow = report(
        ACCEPTED[4].1,
        "",
        Want::Png {
            width: Some(500),
            scale: Scale::ONE,
            upscale: false,
        },
    );
    assert_eq!(excused(&narrow), ["W014"]);
    assert_eq!(non_reading_codes(&narrow), ["W014"]);
    assert_eq!(
        narrow.findings().counts.warning,
        narrow.findings().diagnostics.len()
    );
}

/// A chart states its page as a diagram does: its own W014 is excused, and a narrower width
/// asked for is still told of.
#[test]
fn a_chart_accepts_the_w014_of_its_own_page() {
    let chart = ACCEPTED[20].1;
    assert_eq!(excused(&checked(chart)), ["W014"]);
    let want = Want::Png {
        width: Some(250),
        scale: Scale::ONE,
        upscale: false,
    };
    let narrow = report(chart, "", want);
    assert_eq!(excused(&narrow), ["W014"]);
    assert_eq!(codes(&narrow), ["W014"]);
}

/// A timeline accepts its warnings only: an error that is excused is refused with the exception.
#[test]
fn a_timeline_accepts_no_error() {
    let source = ACCEPTED[21].1.replace("code = \"W001\"", "code = \"G007\"");
    let found = checked(&source);
    assert_eq!(codes(&found), ["S015"], "{found:?}");
    let said = &found.findings().diagnostics[0].message;
    assert!(
        said.contains("an error of a timeline is not excused"),
        "{said}"
    );
}

/// What depends on a width given on the command line cannot be accepted.
#[test]
fn a_warning_of_the_runs_own_width_is_refused() {
    let line = ACCEPTED[9].1.replace("code = \"W010\"", "code = \"W009\"");
    let screen = ACCEPTED[13]
        .1
        .replace("width_px = 300", "width_px = 300\nmin_px = 8");
    let none = ACCEPTED[4]
        .1
        .replace("[\"figure\"]", "[\"figure.target.width_px\"]");
    assert_eq!(non_reading_codes(&checked(&none)), ["A001", "W014"]);
    for (source, said) in [
        (line, "only the points a scatter chart hides"),
        (screen, "only the W014 of the figure's own"),
    ] {
        let found = checked(&source);
        assert_eq!(codes(&found), ["S015"], "{found:?}");
        let message = &found.findings().diagnostics[0].message;
        assert!(message.contains(said), "{message}");
    }
}

/// A figure with an error gives no verdict on the exceptions of warnings.
#[test]
fn an_exception_of_a_warning_is_not_judged_beside_an_error() {
    let source = ACCEPTED[0]
        .1
        .replace("[box.flour]", "[box.flour]\nwidth = 20");
    let found = checked(&source);
    let had = codes(&found);
    assert!(!found.ok() && had.contains(&"G004".to_owned()), "{found:?}");
    assert!(
        had.iter().all(|c| !c.starts_with('W') && c != "A001"),
        "{found:?}"
    );
    assert!(found.findings().excused.is_empty());
}

/// One exception covers every finding about its items, a warning past the number shown too, and
/// an excused finding does not stand for others that would have gone unsaid behind it.
#[test]
fn an_excused_finding_hides_no_other() {
    let two = include_str!("fixtures/accept/two-runs.toml");
    let allow = "[[allow]]\ncode = \"W003\"\nitems = [\"a\", \"b\", \"c\"]\nreason = \"r\"\n";
    let had = checked(two);
    assert_eq!(non_reading_codes(&had), ["W003"]);
    // Its one fix would level the excused run too.
    let w003 = had
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code().to_string() == "W003")
        .unwrap();
    assert!(!w003.fixes.is_empty());
    let found = checked(&format!("{two}{allow}"));
    assert_eq!(
        (non_reading_codes(&found), excused(&found)),
        (vec!["W003".to_owned()], vec!["W003".to_owned()])
    );
    let second_w003 = found
        .findings()
        .diagnostics
        .iter()
        .find(|d| d.code().to_string() == "W003")
        .unwrap();
    assert!(second_w003.message.contains("'g' to 'h' to 'i'"));
    assert!(second_w003.fixes.is_empty(), "{found:?}");

    // Sixteen crossings, ten shown: an exception for one past the tenth is used.
    let mut crossed =
        "[figure]\ncolumn_gap = 64\nrow_gap = 240\nareas = \"\"\"\na b c d\ne f g h\n\"\"\"\n"
            .to_owned();
    for name in ["a", "b", "c", "d", "e", "f", "g", "h"] {
        crossed.push_str(&format!("[box.{name}]\nlabel = \"{name}\"\n"));
    }
    for from in ["a", "b", "c", "d"] {
        for to in ["e", "f", "g", "h"] {
            crossed.push_str(&format!("[[edge]]\nfrom = \"{from}\"\nto = \"{to}\"\n"));
        }
    }
    let had = checked(&crossed);
    assert!(had.ok(), "{had:?}");
    let shown = |report: &Report| {
        let found = report.findings().diagnostics.iter();
        let crossing = found.filter(|d| d.code().to_string() == "W001");
        crossing
            .map(|d| [0, 1].map(|n| d.subjects[n].id.clone().unwrap_or_default()))
            .collect::<Vec<_>>()
    };
    let ten = shown(&had);
    assert_eq!(ten.len(), 10);
    let late = ["b>h", "c>f"];
    assert!(!ten.iter().any(|pair| pair == &late), "{ten:?}");
    let allow = format!(
        "[[allow]]\ncode = \"W001\"\nitems = [\"{}\", \"{}\"]\nreason = \"r\"\n",
        late[0], late[1]
    );
    let found = checked(&format!("{crossed}{allow}"));
    assert!(found.ok(), "{found:?}");
    assert_eq!(excused(&found), ["W001"]);
    assert_eq!(shown(&found), ten);
}
/// A fix whose application would leave an exception unused is no fix: here widening the columns
/// would part the two boxes of an accepted overlap too.
#[test]
fn a_fix_that_would_leave_an_exception_unused_is_not_offered() {
    let source = include_str!("fixtures/accept/stale-fix.toml");
    let fixes = |source: &str| {
        let report = checked(source);
        let found = report.findings().diagnostics.iter().flat_map(|d| &d.fixes);
        found.cloned().collect::<Vec<_>>()
    };
    let gap = |fix: &tympan_engine::Fix| fix.title().contains("column_gap");
    assert!(
        fixes(without_allow(source)).iter().any(gap),
        "it parts them"
    );

    let offered = fixes(source);
    assert!(
        !offered.is_empty() && !offered.iter().any(gap),
        "{offered:?}"
    );
    for fix in offered {
        let fixed = apply(source, fix.edits()).expect("applies");
        assert!(
            !codes(&checked(&fixed)).contains(&"A001".to_owned()),
            "{fixed}"
        );
    }
}

/// Every theme of the kit is asked, not only light and dark: a third theme that alone is faint
/// uses the exception everywhere.
#[test]
fn a_colour_warning_is_judged_over_every_theme_of_the_kit() {
    let kit = Faint(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/accept/dusk"));
    let source = ACCEPTED[1].1.replace("kit = \"faint\"", "kit = \"dusk\"");
    for theme in ["light", "dark", "dusk"] {
        let options = Options {
            theme,
            want: Want::ReportOnly,
            geometry: false,
        };
        let check = |text: &str| run("f.toml", text.as_bytes(), Some(&kit), &options).report;
        let warned = check(without_allow(&source));
        assert!(warned.ok(), "{theme}: {warned:?}");
        assert_eq!(non_reading_codes(&warned), ["W002"], "{theme}");
        let message = &warned
            .findings()
            .diagnostics
            .iter()
            .find(|d| d.code().to_string() == "W002")
            .unwrap()
            .message;
        assert!(message.contains("in the dusk theme"), "{message}");

        let found = check(&source);
        assert!(
            found.ok() && non_reading_codes(&found).is_empty(),
            "{theme}: {found:?}"
        );
        assert_eq!(excused(&found), ["W002"], "{theme}");
        assert_eq!(
            &found.findings().excused[0].finding.message,
            message,
            "{theme}"
        );
    }
}

/// Retired W004 and W006 allows emit A001 with a tried rewrite fix to W029/W028 with `max`.
#[test]
fn retired_w004_and_w006_allows_offer_rewrite_fixes() {
    for (old, new, source) in [
        ("W004", "W029", include_str!("fixtures/accept/w004.toml")),
        ("W006", "W028", include_str!("fixtures/accept/w006.toml")),
    ] {
        let found = report(source, "", Want::ReportOnly);
        assert!(!found.ok(), "{old}: {found:?}");
        let a001 = found
            .findings()
            .diagnostics
            .iter()
            .find(|d| d.code().to_string() == "A001")
            .unwrap_or_else(|| panic!("{old}: expected A001: {found:?}"));
        assert!(
            a001.message.contains("has been retired") && a001.message.contains(new),
            "{old}: {}",
            a001.message
        );
        let rewrite = a001
            .fixes
            .iter()
            .find(|f| f.title().contains(new) && f.title().contains("max ="))
            .unwrap_or_else(|| panic!("{old}: expected rewrite fix to {new}: {:?}", a001.fixes));
        assert!(rewrite.ok(), "{old}: {rewrite:?}");
        let rewritten = apply(source, rewrite.edits()).expect("rewrite applies");
        let after = report(&rewritten, "", Want::ReportOnly);
        assert!(after.ok(), "{old} -> {new}: {after:?}");
        assert!(
            excused(&after).contains(&new.to_owned()),
            "{old} -> {new}: {after:?}"
        );
    }
}
