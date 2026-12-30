//! A figure drawn for embedding: one stamped image to a theme, under one report
//! ([export RFC, "Light and dark"]).
//!
//! [export RFC, "Light and dark"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#light-and-dark

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use tympan_kit::KitFiles;
use tympan_model::chart::DataFiles;
use tympan_model::diag::{Code, LeftOut, Report, Shown, Size};

use crate::pipeline::{Options, Want, failure, run_frames, run_with};
use crate::stamp::{digest, stamp};

/// The image of one theme.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Image {
    /// The theme.
    pub theme: String,
    /// What the image would carry; `None` when the run failed before a kit was resolved.
    pub digest: Option<String>,
    /// The file's bytes, `None` when the figure does not pass.
    pub bytes: Option<Vec<u8>>,
    /// The file's size, as a report states an artifact's.
    pub size: Option<Size>,
    /// What a reader gets of an image whose size is in pixels.
    pub shown: Option<Shown>,
    /// The requested page width when the page would have enlarged the canvas.
    pub clamped_from: Option<u32>,
    /// What the report says of an image drawn without its paper.
    pub left_out: Option<LeftOut>,
    /// The frames before the last, which is `bytes`: only of [`embed_frames`].
    pub earlier: Vec<Vec<u8>>,
}

/// A figure drawn in several themes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Embedded {
    /// One to each theme asked for, in that order.
    pub images: Vec<Image>,
    /// The report of the first theme that did not pass, else of the first theme, with what the
    /// others warn of.
    pub report: Report,
    /// The text for the image's `alt`: the figure's `alt`, else its `title`.
    pub alt: Option<String>,
}

/// The data files of a figure, keeping what was read: the digest of an image is of these too.
struct Reading<'a> {
    files: &'a dyn DataFiles,
    read: RefCell<BTreeMap<String, Vec<u8>>>,
}

impl DataFiles for Reading<'_> {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let bytes = self.files.read(path)?;
        self.read
            .borrow_mut()
            .insert(path.to_owned(), bytes.clone());
        Some(bytes)
    }

    // The kit's files are in its own digest.
    fn kit(&self, directory: &str) -> Result<(), String> {
        self.files.kit(directory)
    }

    fn kit_file(&self, directory: &str, path: &str) -> Option<Vec<u8>> {
        self.files.kit_file(directory, path)
    }

    fn kit_file_name(&self, directory: &str, path: &str) -> String {
        self.files.kit_file_name(directory, path)
    }
}

impl Reading<'_> {
    /// What an image is drawn from: the source, then each data file read, with its length. A
    /// figure without data files is its source alone.
    fn drawn_from(&self, source: &[u8]) -> Vec<u8> {
        let mut all = source.to_vec();
        for bytes in self.read.borrow().values() {
            let length = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
            all.extend(length.to_le_bytes());
            all.extend(bytes);
        }
        all
    }
}

/// Runs a figure once to a theme. Either every image has bytes or the report is not `ok`.
/// `want` is what each image is. A plain SVG and a PNG are stamped, since those are what
/// Markdown embeds.
#[must_use]
pub fn embed(
    file_name: &str,
    source: &[u8],
    kit_files: Option<&dyn KitFiles>,
    data: &dyn DataFiles,
    themes: &[&str],
    want: Want,
    geometry: bool,
) -> Embedded {
    let data = (data, false);
    drawn(file_name, source, kit_files, data, themes, want, geometry)
}

/// [`embed`], and in each image the frames before the last of a figure with `reveal`, stamped
/// too.
#[must_use]
pub fn embed_frames(
    file_name: &str,
    source: &[u8],
    kit_files: Option<&dyn KitFiles>,
    data: &dyn DataFiles,
    themes: &[&str],
    want: Want,
    geometry: bool,
) -> Embedded {
    let data = (data, true);
    drawn(file_name, source, kit_files, data, themes, want, geometry)
}

fn drawn(
    file_name: &str,
    source: &[u8],
    kit_files: Option<&dyn KitFiles>,
    (data, every_frame): (&dyn DataFiles, bool),
    themes: &[&str],
    want: Want,
    geometry: bool,
) -> Embedded {
    // What the digest says of the kind of image; `None` for one that is not stamped.
    let kind = match want.on_paper().0 {
        Want::Svg => Some("svg".to_owned()),
        Want::SelectableSvg => Some("svg selectable".to_owned()),
        Want::Png {
            width,
            scale,
            upscale,
        } => {
            // Old stamps promised an exact width. A capped page is a different request.
            let mode = if upscale || width.is_none() {
                ""
            } else {
                " fit"
            };
            Some(format!("png {} {scale}{mode}", width.unwrap_or(0)))
        }
        Want::ReportOnly
        | Want::Check { .. }
        | Want::Plan
        | Want::Bare(_)
        | Want::Gif { .. }
        | Want::SnappedSvg { .. }
        | Want::SelectableSnappedSvg { .. } => None,
    };
    let data = Reading {
        files: data,
        read: RefCell::default(),
    };
    let mut images = Vec::new();
    let mut reports: Vec<(&str, Report)> = Vec::new();
    for &theme in themes {
        let options = Options {
            theme,
            want,
            geometry,
        };
        let run = if every_frame { run_frames } else { run_with };
        let outcome = run(file_name, source, kit_files, &data, &options);
        let earlier = outcome.earlier.iter().enumerate().filter_map(|(n, image)| {
            let kit = outcome.report.run().kit.as_ref()?;
            let Some(kind) = kind.as_deref() else {
                return Some(image.clone());
            };
            let kind = format!("{kind} frame {}", n.saturating_add(1));
            let of = digest(&data.drawn_from(source), &kit.digest, theme, &kind);
            stamp(image, &of)
        });
        let earlier: Vec<Vec<u8>> = earlier.collect();
        let digest = outcome
            .report
            .run()
            .kit
            .as_ref()
            .zip(kind.as_deref())
            .map(|(kit, kind)| digest(&data.drawn_from(source), &kit.digest, theme, kind));
        let bytes = match (&outcome.artifact, &digest) {
            (Some(image), Some(digest)) => stamp(image, digest),
            (artifact, _) if kind.is_none() => artifact.clone(),
            _ => None,
        };
        let mut report = outcome.report;
        if report.ok() && want.is_file() && bytes.is_none() {
            let why = "The image could not be stamped, which is a bug in Tympan.";
            report = failure(file_name, Code::I001, why.to_owned());
        }
        reports.push((theme, report));
        images.push(Image {
            theme: theme.to_owned(),
            digest,
            bytes,
            size: outcome.size,
            shown: outcome.shown,
            left_out: outcome.left_out,
            clamped_from: outcome.clamped_from,
            earlier,
        });
    }
    let report = one_report(&reports)
        .unwrap_or_else(|| failure(file_name, Code::I001, "No theme was asked for.".to_owned()));
    Embedded {
        images,
        report,
        alt: alt(file_name, source, &data),
    }
}

/// The report of several themes: that of the first that did not pass, else of the first, with
/// what the others warn of and the colours each draws other than written.
fn one_report(reports: &[(&str, Report)]) -> Option<Report> {
    let chosen = reports.iter().position(|(_, r)| !r.ok()).unwrap_or(0);
    let mut report = reports.get(chosen)?.1.clone();
    for (n, (theme, other)) in reports.iter().enumerate() {
        if n != chosen {
            let found = other.findings();
            report.amend(|own| {
                own.add_warnings(&found.diagnostics, theme);
                own.add_excused(&found.excused, theme);
            });
        }
    }
    report.looks.colors = reports
        .iter()
        .flat_map(|(_, r)| r.looks.colors.to_vec())
        .collect();
    // Each run checks the whole kit. Keep the first measurement per theme, even if a
    // requested theme failed before it could contribute any measurements of its own.
    let mut grids = BTreeSet::new();
    report.content.judged = reports
        .iter()
        .flat_map(|(_, r)| &r.content.judged)
        .filter(|g| grids.insert(&g.theme))
        .cloned()
        .collect();
    let mut measured = BTreeSet::new();
    report.looks.contrast = reports
        .iter()
        .flat_map(|(_, r)| &r.looks.contrast)
        .filter(|c| measured.insert(&c.theme))
        .cloned()
        .collect();
    Some(report)
}

fn alt(file_name: &str, source: &[u8], data: &dyn DataFiles) -> Option<String> {
    let figure = tympan_source::parse_with(file_name, source, data).ok()?;
    [&figure.header.alt, &figure.header.title]
        .into_iter()
        .flatten()
        .map(|text| text.value.split_whitespace().collect::<Vec<_>>().join(" "))
        .find(|text| !text.is_empty())
}
