//! `md check` and `md render`: the files of Markdown embedding ([export RFC, "Markdown"]).
//!
//! What is read and written in the Markdown is decided by [`tympan_engine::markdown`]; this is
//! where paths are followed, and only inside the repository or directory tree of the file.
//!
//! [export RFC, "Markdown"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#markdown-020

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use tympan_engine::embed::{Embedded, Image, embed};
use tympan_engine::markdown::{self, Marker};
use tympan_engine::mdreport::{self, MdFigure, MdFile, MdImage, MdReport, State};
use tympan_engine::stamp;
use tympan_engine::{
    Artifact, Class, Code, Diagnostic, Format as ArtifactFormat, KitFiles, LineIndex, Severity,
    Span, Want,
};

use crate::args::{self, Command, Format, Settings};
use crate::command::Printed;
use crate::files::{self, DirData, DirKit, Place};
use crate::human;
use crate::options;

/// The themes of an embedded figure.
const THEMES: [&str; 2] = ["light", "dark"];
/// The most bytes of a Markdown file; a longer one is refused and never cut.
const MOST: u64 = 32 << 20;

/// A run of `md check` or `md render`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MdJob {
    pub render: bool,
    pub files: Vec<PathBuf>,
    pub format: Format,
    pub deny_warnings: bool,
    pub upscale: bool,
}

/// Parses what follows `md`.
pub fn parse(mut arguments: impl Iterator<Item = OsString>) -> Result<Command, String> {
    let (render, named) = match arguments.next().as_ref().and_then(|a| a.to_str()) {
        Some("check") => (false, &options::MD_CHECK),
        Some("render") => (true, &options::MD_RENDER),
        Some("--help" | "-h") => {
            let both = [&options::MD_RENDER, &options::MD_CHECK].map(options::help);
            return Ok(Command::Help(both.join("\n")));
        }
        _ => return Err("'md' is followed by check or render.".to_owned()),
    };
    args::command(named, arguments, |operands, given| {
        let settings = Settings::of(given)?;
        if operands.is_empty() {
            return Err("No Markdown file was given.".to_owned());
        }
        Ok(Command::Md(MdJob {
            render,
            files: operands.into_iter().map(PathBuf::from).collect(),
            format: settings.reporting.format(),
            deny_warnings: settings.reporting.deny_warnings,
            upscale: settings.drawing.upscale,
        }))
    })
}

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
        Format::Text => text(&report).into_bytes(),
    };
    Printed { out, status }
}

fn text(report: &MdReport) -> String {
    let verdict = if report.ok { "ok" } else { "failed" };
    let mut out = format!(
        "{verdict}, {} error(s), {} warning(s){}\n",
        report.counts.error,
        report.counts.warning,
        human::excused_count(report.counts.excused)
    );
    for file in &report.files {
        out.push_str(&format!(
            "\n{}: {} figure(s)\n",
            file.file,
            file.figures.len()
        ));
        out.extend(file.diagnostics.iter().map(human::described));
        for figure in &file.figures {
            let states: Vec<String> = figure
                .images
                .iter()
                .map(|i| format!("{} {:?}", i.theme, i.state).to_lowercase())
                .collect();
            out.push_str(&format!(
                "\n{}:{}: {} (markup {}, {})\n",
                file.file,
                figure.line,
                figure.source,
                format!("{:?}", figure.markup).to_lowercase(),
                states.join(", ")
            ));
            if let Some(report) = &figure.report {
                out.extend(report.findings().diagnostics.iter().map(human::described));
                out.extend(report.findings().excused.iter().map(human::excused_entry));
                out.extend(human::clamping(report, "set upscale=true in the marker"));
            }
        }
    }
    out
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
            let unwritten = |e: io::Error| format!("The Markdown file could not be written: {e}.");
            if place.read().map_err(unreadable)? != text.as_bytes() {
                return Err("The Markdown file changed during the run; run it again.".to_owned());
            }
            // The new file is another one; it is left as open to others as the old one was.
            let open_to = crate::open_named(&real).and_then(|old| old.metadata());
            let open_to = open_to.map_err(unreadable)?.permissions();
            files::write_atomic(&real, new.as_bytes())
                .and_then(|()| crate::open_named(&real)?.set_permissions(open_to))
                .map_err(unwritten)?;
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
        let want = marker.png.map_or(Want::Svg, |png| Want::Png {
            width: Some(png.width),
            scale: png.scale,
            upscale: png.upscale.unwrap_or(self.job.upscale),
        });
        let Embedded {
            images,
            mut report,
            alt,
        } = embed(
            &shown(&marker.source),
            &target.source,
            kit,
            &target.data,
            &THEMES,
            want,
            false,
        );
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
        for image in images {
            let relative = marker.image_name(&image.theme);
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
                        format: match marker.png {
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
