//! Carrying out a command: what is printed and the exit status.

use std::any::Any;
use std::ffi::OsString;
use std::panic::{UnwindSafe, catch_unwind};

use tympan_engine::{
    ArrangeConfig, Artifact, Bare, Before, Class, Code, FixOptions, Format as ArtifactFormat,
    KitFiles, Options, Report, Severity, VERSION, Want, arrange, catalogue, failure, fix, report,
    run_against_with, run_frames, run_with,
};

use crate::args::{self, ArrangeJob, Command, FixJob, Format, Job, Output};
use crate::files::{self, DirData, DirKit};
use crate::human;
use crate::{kit, markdown, themes};

/// The authoring guide, carried in the binary so that it is there wherever Tympan is.
const GUIDE: &str = include_str!("../../../docs/guide.md");

const SCHEMAS: [(&str, &str); 3] = [
    ("figure", include_str!("../../../schema/figure-v1.json")),
    ("kit", include_str!("../../../schema/kit-v1.json")),
    ("plan", include_str!("../../../schema/plan-v1-draft.json")),
];

/// The guide's further parts, each read by name.
const TOPICS: [(&str, &str); 9] = [
    ("charts", include_str!("../../../docs/guide/charts.md")),
    ("frames", include_str!("../../../docs/guide/frames.md")),
    ("kit", include_str!("../../../docs/guide/kit.md")),
    ("math", include_str!("../../../docs/guide/math.md")),
    ("plan", include_str!("../../../docs/guide/plan.md")),
    ("recipes", include_str!("../../../docs/guide/recipes.md")),
    ("sequence", include_str!("../../../docs/guide/sequence.md")),
    (
        "timelines",
        include_str!("../../../docs/guide/timelines.md"),
    ),
    ("trees", include_str!("../../../docs/guide/trees.md")),
];

/// What goes to standard output, and the exit status.
#[derive(Debug)]
pub struct Printed {
    pub out: Vec<u8>,
    pub status: u8,
}

/// Runs `body`, turning a panic into an `I001` report.
pub fn guarded(body: impl FnOnce() -> Printed + UnwindSafe) -> Printed {
    catch_unwind(body).unwrap_or_else(|panic| {
        let what = said(panic.as_ref());
        let message = format!("Tympan stopped on an internal error, which is a bug: {what}.");
        refused("", Code::I001, message)
    })
}

/// The message of a panic.
fn said(panic: &(dyn Any + Send)) -> &str {
    panic
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| panic.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("no message")
}

/// A JSON report of a run that could not be carried out.
fn refused(file_name: &str, code: Code, message: String) -> Printed {
    printed(&failure(file_name, code, message), Format::Json, false)
}

pub fn execute(arguments: Vec<OsString>) -> Printed {
    match args::parse(arguments) {
        Ok(Command::Help(help)) => text(help),
        Ok(Command::Version) => text(format!(
            "tympan {VERSION}{}\n",
            env!("TYMPAN_COMMIT_SUFFIX")
        )),
        Ok(Command::Guide(topic)) => guide(topic.as_deref()),
        Ok(Command::KitCheck(job)) => kit::check(&job),
        Ok(Command::Schema(format)) => schema(&format),
        Ok(Command::Explain(code)) => explain(&code),
        Ok(Command::Run(job)) => carry_out(&job),
        Ok(Command::Fix(job)) => carry_out_fix(&job),
        Ok(Command::Arrange(job)) => carry_out_arrange(&job),
        Ok(Command::Mcp) => Printed {
            out: Vec::new(),
            status: 0,
        },
        Ok(Command::Md(job)) => markdown::carry_out(&job),
        Err(message) => refused("", Code::S019, message),
    }
}

fn text(out: String) -> Printed {
    Printed {
        out: out.into_bytes(),
        status: 0,
    }
}

fn schema(format: &str) -> Printed {
    if let Some((_, schema)) = SCHEMAS.iter().find(|(name, _)| *name == format) {
        return text((*schema).to_owned());
    }
    refused(
        "",
        Code::S019,
        format!("There is no schema of '{format}'. Formats: figure, kit, plan."),
    )
}

/// Looks up the built-in guide text or a named topic (`tympan guide [TOPIC]`).
pub(crate) fn guide_text(topic: Option<&str>) -> Result<&'static str, String> {
    let Some(topic) = topic else {
        return Ok(GUIDE);
    };
    if let Some((_, part)) = TOPICS.iter().find(|(name, _)| *name == topic) {
        return Ok(part);
    }
    let names: Vec<&str> = TOPICS.iter().map(|(name, _)| *name).collect();
    Err(format!(
        "There is no topic '{topic}' in the guide. Topics: {}.",
        names.join(", ")
    ))
}

fn guide(topic: Option<&str>) -> Printed {
    match guide_text(topic) {
        Ok(content) => text(content.to_owned()),
        Err(message) => refused("", Code::S019, message),
    }
}

fn explain(code: &str) -> Printed {
    match (Code::parse(code), catalogue::explain(code)) {
        (Some(parsed), Some(description)) => text(format!(
            "{parsed} {}\n\n{description}\n",
            catalogue::slug(parsed)
        )),
        _ => refused(
            "",
            Code::S019,
            format!("There is no diagnostic code '{code}' in the catalogue."),
        ),
    }
}

/// 0 passed, 1 findings, 2 unusable input.
pub fn status(report: &Report, deny_warnings: bool) -> u8 {
    if report.ok() {
        return u8::from(deny_warnings && report.counts().warning > 0);
    }
    report
        .diagnostics()
        .iter()
        .filter(|d| d.severity() == Severity::Error || d.blocks)
        .map(|d| {
            if d.code().class() == Class::Taste {
                1
            } else {
                d.code().class().exit_status()
            }
        })
        .max()
        .unwrap_or(2)
}

pub fn printed(report: &Report, format: Format, deny_warnings: bool) -> Printed {
    let out = match format {
        Format::Json => report::encode(report),
        Format::Text => human::render(report).into_bytes(),
    };
    Printed {
        out,
        status: status(report, deny_warnings),
    }
}

/// What the pipeline is asked to produce for an output, without its paper when `bare`. The
/// arguments of a GIF that asks for that were refused.
pub fn wanted(output: Output, bare: bool, selectable_text: bool, upscale: bool) -> Want {
    match output {
        Output::Check { width, scale, plan } => Want::Check {
            width,
            scale,
            plan,
            upscale,
        },
        Output::Svg { snap_width: None } if bare && selectable_text => {
            Want::Bare(Bare::SelectableSvg)
        }
        Output::Svg {
            snap_width: Some(width),
        } if bare && selectable_text => Want::Bare(Bare::SelectableSnappedSvg { width, upscale }),
        Output::Svg { snap_width: None } if bare => Want::Bare(Bare::Svg),
        Output::Svg {
            snap_width: Some(width),
        } if bare => Want::Bare(Bare::SnappedSvg { width, upscale }),
        Output::Png { width, scale } if bare => Want::Bare(Bare::Png {
            width,
            scale,
            upscale,
        }),
        Output::Svg { snap_width: None } if selectable_text => Want::SelectableSvg,
        Output::Svg {
            snap_width: Some(width),
        } if selectable_text => Want::SelectableSnappedSvg { width, upscale },
        Output::Svg { snap_width: None } => Want::Svg,
        Output::Svg {
            snap_width: Some(width),
        } => Want::SnappedSvg { width, upscale },
        Output::Png { width, scale } => Want::Png {
            width,
            scale,
            upscale,
        },
        Output::Gif { width, scale } => Want::Gif {
            width,
            scale,
            upscale,
        },
    }
}

fn carry_out(job: &Job) -> Printed {
    let name = job.figure.to_string_lossy();
    let fail = |code: Code, message: String| {
        printed(
            &failure(&name, code, message),
            job.format,
            job.deny_warnings,
        )
    };
    let source = match files::read_source(&job.figure) {
        Ok(source) => source,
        Err(error) => {
            return fail(
                Code::S018,
                format!("The figure could not be read: {error}."),
            );
        }
    };
    if let Some(out) = &job.out
        && files::same_file(&job.figure, out)
    {
        return fail(
            Code::S019,
            format!(
                "The output '{}' is the figure itself; nothing is written over a source.",
                out.display()
            ),
        );
    }
    let kit = match &job.kit {
        Some(dir) => match DirKit::open(dir.clone()) {
            Some(kit) => Some(kit),
            None => {
                return fail(
                    Code::S019,
                    format!("'{}' is not a kit directory.", dir.display()),
                );
            }
        },
        None => None,
    };
    let options = Options {
        theme: &job.theme,
        want: wanted(
            job.output,
            job.transparent,
            job.selectable_text,
            job.upscale,
        ),
        geometry: job.geometry,
    };
    let kit_files = kit.as_ref().map(|k| -> &dyn KitFiles { k });
    if let (false, Some(out)) = (job.themes.is_empty(), &job.out) {
        return themes::carry_out(job, &name, &source, kit_files, out);
    }
    let data = DirData::of(&job.figure);
    let mut outcome = match &job.before {
        None if job.frames => run_frames(&name, &source, kit_files, &data, &options),
        None => run_with(&name, &source, kit_files, &data, &options),
        Some(path) => {
            let earlier = files::read_earlier(path).map_err(|error| error.to_string());
            // The earlier version reads its data and its kit beside itself. Standard input is
            // in no folder, so it reads them beside the figure.
            let beside = if path == std::path::Path::new("-") {
                DirData::of(&job.figure)
            } else {
                DirData::of(path)
            };
            let before = Before {
                name: &path.to_string_lossy(),
                source: earlier.as_deref().map_err(String::as_str),
            };
            run_against_with(&name, &source, before, kit_files, &data, &beside, &options)
        }
    };

    let passed = status(&outcome.report, job.deny_warnings) == 0;
    if let (true, Some(out), Some(bytes)) = (passed, &job.out, &outcome.artifact) {
        // One file, or with `--frames` one to each frame, numbered from 1.
        let all = outcome.earlier.iter().chain([bytes]);
        let files: Vec<_> = all
            .enumerate()
            .map(|(n, bytes)| {
                let out = if job.frames {
                    files::framed(out, n.saturating_add(1))
                } else {
                    out.clone()
                };
                (out, bytes.as_slice())
            })
            .collect();
        if let Some((out, _)) = files
            .iter()
            .find(|(out, _)| files::same_file(&job.figure, out))
        {
            return fail(
                Code::S019,
                format!(
                    "The output '{}' is the figure itself; nothing is written over a source.",
                    out.display()
                ),
            );
        }
        if let Err((out, error)) = files::write_together(&files) {
            return fail(
                Code::S018,
                format!(
                    "The output '{}' could not be written: {error}.",
                    out.display()
                ),
            );
        }
        let format = match job.output {
            Output::Png { .. } => Some(ArtifactFormat::Png),
            Output::Svg { .. } => Some(ArtifactFormat::Svg),
            Output::Gif { .. } => Some(ArtifactFormat::Gif),
            Output::Check { .. } => None,
        };
        if let (Some(format), Some(size)) = (format, outcome.size) {
            for (out, _) in &files {
                // The report is `ok`, so it takes the artifact.
                let recorded = outcome.report.add_artifact(Artifact {
                    path: out.to_string_lossy().into_owned(),
                    format,
                    width: size.width,
                    height: size.height,
                    shown: outcome.shown.clone(),
                    left_out: outcome.left_out.clone(),
                    clamped_from: outcome.clamped_from,
                });
                debug_assert!(recorded);
            }
        }
    }
    printed(&outcome.report, job.format, job.deny_warnings)
}

fn carry_out_arrange(job: &ArrangeJob) -> Printed {
    let name = job.figure.to_string_lossy();
    let fail = |code: Code, message: String| {
        printed(
            &failure(&name, code, message),
            job.format,
            job.deny_warnings,
        )
    };
    let source = match files::read_source(&job.figure) {
        Ok(source) => source,
        Err(error) => {
            return fail(
                Code::S018,
                format!("The figure could not be read: {error}."),
            );
        }
    };
    let kit = match &job.kit {
        Some(dir) => match DirKit::open(dir.clone()) {
            Some(kit) => Some(kit),
            None => {
                return fail(
                    Code::S019,
                    format!("'{}' is not a kit directory.", dir.display()),
                );
            }
        },
        None => None,
    };
    let kit_files = kit.as_ref().map(|k| -> &dyn KitFiles { k });
    let data = DirData::of(&job.figure);
    let config = ArrangeConfig {
        check: Options {
            theme: &job.theme,
            want: Want::Check {
                width: job.width,
                scale: job.scale,
                upscale: job.upscale,
                plan: false,
            },
            geometry: false,
        },
        keep: job.keep.unwrap_or(true),
        dry_run: job.dry_run,
    };
    let arranged = arrange(&name, &source, kit_files, &data, &config);
    if !job.dry_run
        && arranged.report.sound()
        && let Some(arranged_text) = &arranged.source
    {
        let dest = job.out.as_deref().unwrap_or(&job.figure);
        if let Err(error) = files::write_atomic(dest, arranged_text.as_bytes()) {
            return fail(
                Code::S018,
                format!(
                    "The output '{}' could not be written: {error}.",
                    dest.display()
                ),
            );
        }
    }
    match job.format {
        Format::Json => printed(&arranged.report, Format::Json, job.deny_warnings),
        Format::Text => {
            let mut out = human::render(&arranged.report);
            if job.dry_run
                && let (Ok(before), Some(after)) =
                    (std::str::from_utf8(&source), arranged.source.as_deref())
            {
                out.push_str(&human::unified_diff(&name, before, after));
            }
            Printed {
                out: out.into_bytes(),
                status: status(&arranged.report, job.deny_warnings),
            }
        }
    }
}

fn carry_out_fix(job: &FixJob) -> Printed {
    let name = job.figure.to_string_lossy();
    let fail = |code: Code, message: String| {
        printed(
            &failure(&name, code, message),
            job.format,
            job.deny_warnings,
        )
    };
    let source = match files::read_source(&job.figure) {
        Ok(source) => source,
        Err(error) => {
            return fail(
                Code::S018,
                format!("The figure could not be read: {error}."),
            );
        }
    };
    let kit = match &job.kit {
        Some(dir) => match DirKit::open(dir.clone()) {
            Some(kit) => Some(kit),
            None => {
                return fail(
                    Code::S019,
                    format!("'{}' is not a kit directory.", dir.display()),
                );
            }
        },
        None => None,
    };
    let kit_files = kit.as_ref().map(|k| -> &dyn KitFiles { k });
    let data = DirData::of(&job.figure);
    let options = FixOptions {
        check: Options {
            theme: &job.theme,
            want: Want::Check {
                width: job.width,
                scale: job.scale,
                upscale: job.upscale,
                plan: false,
            },
            geometry: false,
        },
        codes: job.codes.clone(),
        pick: job.pick,
        dry_run: job.dry_run,
    };
    let fixed = fix(&name, &source, kit_files, &data, &options);
    if !job.dry_run
        && let Some(fixed_text) = &fixed.source
    {
        let dest = job.out.as_deref().unwrap_or(&job.figure);
        if let Err(error) = files::write_atomic(dest, fixed_text.as_bytes()) {
            return fail(
                Code::S018,
                format!(
                    "The output '{}' could not be written: {error}.",
                    dest.display()
                ),
            );
        }
    }
    match job.format {
        Format::Json => printed(&fixed.report, Format::Json, job.deny_warnings),
        Format::Text => {
            let mut out = human::render(&fixed.report);
            if job.dry_run
                && let (Ok(before), Some(after)) =
                    (std::str::from_utf8(&source), fixed.source.as_deref())
            {
                out.push_str(&human::unified_diff(&name, before, after));
            }
            Printed {
                out: out.into_bytes(),
                status: status(&fixed.report, job.deny_warnings),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_is_a_report() {
        let printed = guarded(|| panic!("boom {}", 7));
        let out = String::from_utf8(printed.out).unwrap();
        assert_eq!(printed.status, 2);
        assert!(out.contains("\"code\": \"I001\"") && out.contains("boom 7"));
    }

    #[test]
    fn denied_warnings_fail_a_figure_that_passed() {
        let mut run = tympan_engine::failure("a.toml", Code::W001, String::new());
        // Without a scene a report is never `ok`.
        assert_eq!(status(&run, false), 2);
        run = tympan_engine::failure("a.toml", Code::G003, String::new());
        assert_eq!(status(&run, false), 1);
    }
}
