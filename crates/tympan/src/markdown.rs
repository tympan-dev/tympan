//! `md check` and `md render`: the files of Markdown embedding ([export RFC, "Markdown"]).
//!
//! What is read and written in the Markdown is decided by [`tympan_engine::markdown`]; this is
//! where paths are followed, and only inside the repository or directory tree of the file.
//!
//! [export RFC, "Markdown"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#markdown-020

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use tympan_engine::Scale;
use tympan_engine::embed::{Embedded, Image, embed};
use tympan_engine::markdown::{self, Marker};
use tympan_engine::mdreport::{self, MdFigure, MdFile, MdImage, MdReport, State};
use tympan_engine::stamp;
use tympan_engine::{
    Artifact, Class, Code, Diagnostic, Format as ArtifactFormat, KitFiles, LineIndex, Report,
    Severity, Span, Want,
};

use crate::args::{Format, MdJob};
use crate::command::Printed;
use crate::files::{self, DirData, DirKit, Place};
use crate::human;

/// The themes of an embedded figure.
const THEMES: [&str; 2] = ["light", "dark"];
/// The most bytes of a Markdown file; a longer one is refused and never cut.
const MOST: u64 = 32 << 20;

pub fn carry_out(job: &MdJob) -> Printed {
    let mut drawn = BTreeMap::new();
    let files = job
        .files
        .iter()
        .map(|file| Page::open(job, file).process(&mut drawn))
        .collect();
    let command = if job.render { "md render" } else { "md check" };
    let report = MdReport::new(command, files);
    let status = report
        .diagnostics()
        .filter(|d| d.severity() == Severity::Error || d.blocks)
        .map(|d| {
            if d.code().class() == Class::Taste {
                1
            } else {
                d.code().class().exit_status()
            }
        })
        .max()
        .unwrap_or_else(|| u8::from(job.deny_warnings && report.counts.warning > 0));
    let out = match job.format {
        Format::Json => mdreport::encode_md(&report),
        Format::Text => human::markdown(&report).into_bytes(),
    };
    Printed { out, status }
}

/// The images already decided in this run, by their real path: two markers must not draw one
/// file differently.
type Drawn = BTreeMap<PathBuf, Option<String>>;

/// One Markdown file being worked on.
struct Page<'a> {
    job: &'a MdJob,
    /// As given.
    path: &'a Path,
    name: String,
    diagnostics: Vec<Diagnostic>,
}

/// A marker whose paths may be followed.
struct Target {
    source: Vec<u8>,
    data: DirData,
    kit: Option<DirKit>,
    /// The directory of the images, resolved.
    directory: PathBuf,
}

impl<'a> Page<'a> {
    fn open(job: &'a MdJob, path: &'a Path) -> Page<'a> {
        Page {
            job,
            path,
            name: path.to_string_lossy().into_owned(),
            diagnostics: Vec::new(),
        }
    }

    fn fault(&mut self, code: Code, message: String, lines: &LineIndex, span: Span) {
        let found = mdreport::at(code, message, &self.name, Some((lines, span)));
        self.diagnostics.push(found);
    }

    fn process(mut self, drawn: &mut Drawn) -> MdFile {
        let mut figures = Vec::new();
        if let Err(message) = self.read_and_run(drawn, &mut figures) {
            let found = mdreport::at(Code::S018, message, &self.name, None);
            self.diagnostics.push(found);
        }
        MdFile {
            file: self.name,
            diagnostics: self.diagnostics,
            figures,
        }
    }

    fn read_and_run(
        &mut self,
        drawn: &mut Drawn,
        figures: &mut Vec<MdFigure>,
    ) -> Result<(), String> {
        let unreadable = |e: io::Error| format!("The Markdown file could not be read: {e}.");
        let real = files::real(self.path).map_err(unreadable)?;
        let place = Place::of(&real).map_err(unreadable)?;
        let found = place.info().map_err(unreadable)?;
        if !found.is_file || found.len > MOST {
            return Err("A Markdown file is a plain file of at most 32 MiB.".to_owned());
        }
        let directory = real.parent().unwrap_or(Path::new("/"));
        let text = String::from_utf8(place.read().map_err(unreadable)?)
            .map_err(|e| format!("The Markdown file is not valid UTF-8: {e}."))?;
        let root = directory
            .ancestors()
            .find(|dir| files::is_there(&dir.join(".git")))
            .unwrap_or(directory);
        let lines = LineIndex::new(&text);
        let found = markdown::scan(&text);
        for fault in found.faults {
            self.fault(Code::M001, fault.message, &lines, fault.span);
        }
        let mut blocks = Vec::new();
        for marker in &found.markers {
            let (figure, block) = self.figure(&text, &lines, marker, directory, root, drawn);
            figures.push(figure);
            blocks.extend(block.map(|block| (marker, block)));
        }
        if !blocks.is_empty() {
            let new = markdown::splice(&text, &blocks);
            let unwritten = |e| format!("The Markdown file could not be written: {e}.");
            if place.read().map_err(unreadable)? != text.as_bytes() {
                return Err("The Markdown file changed during the run; run it again.".to_owned());
            }
            files::write_atomic(&real, new.as_bytes()).map_err(unwritten)?;
        }
        Ok(())
    }

    /// The paths of a marker, or why they may not be followed.
    fn target(&self, marker: &Marker, directory: &Path, root: &Path) -> Result<Target, String> {
        let inside = |written: &str| -> Result<PathBuf, String> {
            if !markdown::plain_path(written) {
                return Err(format!(
                    "'{written}' is not a plain relative path: no leading /, no spaces, quotes \
                     or URL characters."
                ));
            }
            let real = files::real(&directory.join(written))
                .map_err(|e| format!("'{written}' cannot be read: {e}."))?;
            if real.starts_with(root) {
                Ok(real)
            } else {
                Err(format!(
                    "'{written}' leads outside the repository or directory tree of the Markdown \
                     file, so it is not followed."
                ))
            }
        };
        let written = &marker.source;
        if !written.ends_with(".toml") {
            return Err(format!("A figure is a .toml file, and '{written}' is not."));
        }
        let source = inside(written)?;
        let source = Place::of(&source)
            .and_then(|place| place.read())
            .map_err(|e| format!("'{written}' cannot be read: {e}."))?;
        let kit = match &marker.kit {
            None => None,
            Some(written) => {
                let dir = inside(written)?;
                let Some(kit) = DirKit::open(dir) else {
                    return Err(format!("'{written}' is not a kit directory."));
                };
                Some(kit)
            }
        };
        // The images lie beside the source as the marker writes it, which may not be where a
        // link's target is.
        let beside = Path::new(written)
            .parent()
            .filter(|p| !p.as_os_str().is_empty());
        let directory = match beside.and_then(Path::to_str) {
            Some(beside) => inside(beside)?,
            None => directory.to_path_buf(),
        };
        // Data files are named from the same directory as the images.
        let data = DirData::within(directory.clone(), root);
        Ok(Target {
            data,
            source,
            kit,
            directory,
        })
    }

    /// Checks one figure and, when rendering, writes its images. The block is the markup to
    /// write into the Markdown file.
    fn figure(
        &mut self,
        text: &str,
        lines: &LineIndex,
        marker: &Marker,
        directory: &Path,
        root: &Path,
        drawn: &mut Drawn,
    ) -> (MdFigure, Option<String>) {
        let mut figure = MdFigure {
            line: marker.line,
            source: marker.source.clone(),
            markup: match marker.body(text) {
                None => State::Missing,
                Some(_) => State::Stale,
            },
            images: Vec::new(),
            report: None,
        };
        let target = match self.target(marker, directory, root) {
            Ok(target) => target,
            Err(message) => {
                self.fault(Code::M002, message, lines, marker.span);
                return (figure, None);
            }
        };
        // Paths as the reader of the report can open them.
        let base = self.path.parent().unwrap_or(Path::new(""));
        let shown = |relative: &str| base.join(relative).to_string_lossy().into_owned();
        let kit = target.kit.as_ref().map(|k| -> &dyn KitFiles { k });
        let draw = |want| {
            embed(
                &shown(&marker.source),
                &target.source,
                kit,
                &target.data,
                &THEMES,
                want,
                false,
            )
        };
        let Sized {
            images,
            mut report,
            alt,
        } = sized(marker, self.job.upscale, draw);
        let passed =
            report.ok() && !(self.job.deny_warnings && report.findings().counts.warning > 0);
        if passed && alt.is_none() {
            let message = format!(
                "'{}' has neither alt nor title, so its image would have no text for a reader \
                 who cannot see it. Add alt to [figure].",
                marker.source
            );
            self.fault(Code::M002, message, lines, marker.span);
        }

        let width_px = report.content.judged.first().map(|size| size.width_px);
        let wanted = alt
            .as_deref()
            .map(|alt| markdown::block(marker, alt, width_px));
        if let (Some(body), Some(wanted)) = (marker.body(text), &wanted)
            && stamp::same_image(body.as_bytes(), wanted.as_bytes())
        {
            figure.markup = State::Current;
        }
        if !marker.replaceable(text) {
            figure.markup = State::Foreign;
            let message = "There is text between the markers that Tympan did not write; move it \
                           out, then render."
                .to_owned();
            self.fault(Code::M003, message, lines, marker.span);
        }

        let mut outputs = Vec::new();
        let mut clash = false;
        for (scale, image) in images {
            let relative = marker.image_name_at(&image.theme, scale);
            let name = Path::new(&relative).file_name().unwrap_or_default();
            let real = target.directory.join(name);
            let before = drawn.insert(real.clone(), image.digest.clone());
            clash |= matches!((before.flatten(), &image.digest), (Some(a), Some(b)) if &a != b);
            let state = state_of(&real, &image);
            if state == State::Foreign {
                let message = format!(
                    "'{}' was not written by Tympan for embedding, so it is not overwritten. \
                     Delete or move it, then render.",
                    shown(&relative)
                );
                self.fault(Code::M003, message, lines, marker.span);
            }
            figure.images.push(MdImage {
                path: shown(&relative),
                theme: image.theme.clone(),
                state,
            });
            outputs.push((real, image));
        }
        if clash {
            let message = format!(
                "Another marker draws the images of '{}' with a different kit, source or size.",
                marker.source
            );
            self.fault(Code::M001, message, lines, marker.span);
        }

        let writable = !clash
            && figure.markup != State::Foreign
            && figure.images.iter().all(|i| i.state != State::Foreign);
        let mut block = None;
        if self.job.render
            && passed
            && writable
            && let Some(wanted) = wanted
        {
            let mut complete = true;
            for (image, (real, output)) in figure.images.iter_mut().zip(outputs) {
                let (State::Stale | State::Missing, Some(bytes)) = (image.state, output.bytes)
                else {
                    continue;
                };
                if let Err(error) = files::write_atomic(&real, &bytes) {
                    let message = format!("'{}' could not be written: {error}.", image.path);
                    self.fault(Code::S018, message, lines, marker.span);
                    complete = false;
                    continue;
                }
                image.state = State::Written;
                if let Some(size) = output.size {
                    let recorded = report.add_artifact(Artifact {
                        path: image.path.clone(),
                        format: match &marker.png {
                            Some(_) => ArtifactFormat::Png,
                            None => ArtifactFormat::Svg,
                        },
                        width: size.width,
                        height: size.height,
                        shown: output.shown,
                        clamped_from: output.clamped_from,
                        left_out: None,
                    });
                    debug_assert!(recorded);
                }
            }
            if complete && figure.markup != State::Current {
                figure.markup = State::Written;
                block = Some(wanted);
            }
        }
        if !self.job.render {
            self.stale(&figure, lines, marker.span);
        }
        figure.report = Some(report);
        (figure, block)
    }

    /// X003 for whatever of a figure is out of date, with the command that repairs it.
    fn stale(&mut self, figure: &MdFigure, lines: &LineIndex, span: Span) {
        let mut what: Vec<String> = figure
            .images
            .iter()
            .filter_map(|image| match image.state {
                State::Missing => Some(format!("'{}' is missing", image.path)),
                State::Stale => Some(format!("'{}' is out of date", image.path)),
                State::Current | State::Written | State::Foreign => None,
            })
            .collect();
        match figure.markup {
            State::Missing => what.push("the image markup is missing".to_owned()),
            State::Stale => what.push("the image markup is out of date".to_owned()),
            State::Current | State::Written | State::Foreign => {}
        }
        if !what.is_empty() {
            let upscale = if self.job.upscale { " --upscale" } else { "" };
            let message = format!(
                "{}: {}. Run: tympan md render{upscale} {}",
                figure.source,
                what.join(", "),
                self.name
            );
            self.fault(Code::X003, message, lines, span);
        }
    }
}

/// A figure drawn at every scale its marker asks for.
struct Sized {
    /// Each image with its scale.
    images: Vec<(Scale, Image)>,
    /// The report of the first scale that did not pass, else of the first, with the sizes all
    /// were judged at.
    report: Report,
    alt: Option<String>,
}

/// Draws the figure of `marker` once, or once to each scale.
fn sized(marker: &Marker, upscale: bool, draw: impl Fn(Want) -> Embedded) -> Sized {
    let at = |scale| {
        marker.png.as_ref().map_or(Want::Svg, |png| Want::Png {
            width: Some(png.width),
            scale,
            upscale: png.upscale.unwrap_or(upscale),
        })
    };
    let scales = marker.png.as_ref().map_or(&[][..], |png| &png.scales);
    let first = scales.first().copied().unwrap_or(Scale::ONE);
    let drawn = draw(at(first));
    let mut all = Sized {
        images: drawn.images.into_iter().map(|i| (first, i)).collect(),
        report: drawn.report,
        alt: drawn.alt,
    };
    for &scale in scales.iter().skip(1) {
        let mut more = draw(at(scale));
        all.images
            .extend(more.images.into_iter().map(|i| (scale, i)));
        let mut judged = std::mem::take(&mut all.report.content.judged);
        judged.append(&mut more.report.content.judged);
        if all.report.ok() && !more.report.ok() {
            all.report = more.report;
        }
        all.report.content.judged = judged;
    }
    all
}

/// How the file at `path` stands against the image that would be written there.
fn state_of(path: &Path, image: &Image) -> State {
    let place = match Place::of(path) {
        Ok(place) => place,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return State::Missing,
        Err(_) => return State::Foreign,
    };
    match place.itself() {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return State::Missing,
        Ok(found) if found.is_file => {}
        Ok(_) | Err(_) => return State::Foreign,
    }
    let Ok(there) = place.read() else {
        return State::Foreign;
    };
    let Some(digest) = stamp::read(&there) else {
        return State::Foreign;
    };
    let same = image.digest.as_deref() == Some(digest)
        && image
            .bytes
            .as_ref()
            .is_none_or(|bytes| stamp::same_image(&there, bytes));
    if same { State::Current } else { State::Stale }
}
