//! The same inputs give the same bytes: every corpus figure is rendered twice by the real binary,
//! in separate processes with another directory and environment, and every file and report is
//! compared.

use std::time::Duration;

use crate::support::run::{Scratch, tympan};
use crate::support::{corpus, parallel, passing};

const LIMIT: Duration = Duration::from_secs(60);

/// The report and the file of each output of one run.
type Outputs = Vec<(Vec<u8>, Option<Vec<u8>>)>;

/// The outputs of each figure: the file and the options that make it.
const OUTPUTS: &[(&str, &[&str])] = &[
    ("light.svg", &[]),
    ("selectable.svg", &["--selectable-text"]),
    ("dark.svg", &["--theme", "dark", "--geometry"]),
    ("snapped.svg", &["--snap-width", "830"]),
    ("still.png", &["--width", "830"]),
    ("moving.gif", &["--width", "415"]),
];

#[test]
fn two_runs_give_the_same_bytes() {
    // The refused examples too: their reports, with the fixes tried, are output.
    let corpus = corpus();
    let looked = parallel(corpus.len(), |n| {
        let (name, source) = &corpus[n];
        let envs: [&[(&str, &str)]; 2] = [
            &[("LANG", "C"), ("TZ", "UTC"), ("HOME", "/nonexistent")],
            &[
                ("LANG", "tr_TR.UTF-8"),
                ("TZ", "Pacific/Chatham"),
                ("LC_ALL", "de_DE.UTF-8"),
            ],
        ];
        let runs: Vec<Outputs> = envs
            .iter()
            .enumerate()
            .map(|(run, env)| {
                let dir = Scratch::new(&format!("same-{n}-{run}"));
                std::fs::write(dir.0.join("figure.toml"), source).expect("the figure");
                OUTPUTS
                    .iter()
                    .map(|(out, options)| {
                        let mut arguments = vec!["render", "figure.toml", "-o", out];
                        arguments.extend_from_slice(options);
                        let ran = tympan(&dir.0, &arguments, LIMIT, env);
                        assert!(!ran.timed_out, "{name} {out}: timed out");
                        (ran.stdout, std::fs::read(dir.0.join(out)).ok())
                    })
                    .collect()
            })
            .collect();
        let mut faults = Vec::new();
        let mut files = 0;
        for ((out, _), (first, second)) in OUTPUTS.iter().zip(runs[0].iter().zip(&runs[1])) {
            if first.0 != second.0 {
                faults.push(format!("{name} {out}: the reports differ"));
            }
            if first.1 != second.1 {
                faults.push(format!("{name} {out}: the files differ"));
            }
            files += usize::from(first.1.is_some());
        }
        // Text is written for the SVGs; an animation or a narrow size may be refused.
        let refused = name.ends_with("-refused.toml");
        if !refused && (runs[0][0].1.is_none() || runs[0][1].1.is_none()) {
            faults.push(format!("{name}: no SVG"));
        }
        (faults, files)
    });
    let faults: Vec<&String> = looked.iter().flat_map(|l| &l.0).collect();
    let files: usize = looked.iter().map(|l| l.1).sum();
    println!("{} figures, {files} files compared", corpus.len());
    assert!(faults.is_empty(), "{faults:?}");
    assert!(
        files >= passing().len() * 4,
        "only {files} files were written"
    );
}

/// `render --themes` and `md render`, which write several files a run.
#[test]
fn two_runs_of_themes_and_markdown_give_the_same_bytes() {
    let corpus = passing();
    let looked = parallel(corpus.len(), |n| {
        let (name, source) = &corpus[n];
        let runs: Vec<Vec<(String, Vec<u8>)>> = (0..2)
            .map(|run| {
                let dir = Scratch::new(&format!("pair-{n}-{run}"));
                std::fs::write(dir.0.join("figure.toml"), source).expect("the figure");
                std::fs::write(dir.0.join("page.md"), "<!-- tympan: figure.toml -->\n")
                    .expect("a page");
                let commands: [&[&str]; 2] = [
                    &[
                        "render",
                        "figure.toml",
                        "--themes",
                        "light,dark",
                        "-o",
                        "pair.svg",
                    ],
                    &["md", "render", "page.md"],
                ];
                let mut got: Vec<(String, Vec<u8>)> = commands
                    .iter()
                    .map(|arguments| {
                        let ran = tympan(&dir.0, arguments, LIMIT, &[]);
                        assert!(!ran.timed_out, "{name}: timed out");
                        (format!("the report of {}", arguments[0]), ran.stdout)
                    })
                    .collect();
                for file in dir.files() {
                    let bytes = std::fs::read(dir.0.join(&file)).expect("a file");
                    got.push((file, bytes));
                }
                got
            })
            .collect();
        let same = runs[0] == runs[1];
        // The figure, the page, two reports and at least the pair.
        (!same || runs[0].len() < 6).then(|| format!("{name}: differs or wrote too little"))
    });
    let faults: Vec<String> = looked.into_iter().flatten().collect();
    assert!(faults.is_empty(), "{faults:?}");
}
