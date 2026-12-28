//! `render --themes`: one image to a theme, `f.svg` giving `f.light.svg` and `f.dark.svg`
//! ([export RFC, "Light and dark"]). The plain SVGs are the bytes `md render` writes.
//!
//! [export RFC, "Light and dark"]: https://github.com/tympan-dev/tympan/blob/main/docs/rfcs/2026-12-23-export-and-snapping.md#light-and-dark

use std::path::{Path, PathBuf};

use tympan_engine::embed::{embed, embed_frames};
use tympan_engine::{Artifact, Code, Format as ArtifactFormat, KitFiles, failure};

use crate::args::{Job, Output};
use crate::command::{Printed, printed, status, wanted};
use crate::files::{self, DirData};

/// The file of one theme.
fn named(out: &Path, theme: &str) -> PathBuf {
    let extension = out.extension().unwrap_or_default().to_string_lossy();
    out.with_extension(format!("{theme}.{extension}"))
}

fn over_the_source(out: &Path) -> String {
    format!(
        "The output '{}' is the figure itself; nothing is written over a source.",
        out.display()
    )
}

/// Draws the figure in each theme of the job; all pass, or nothing is written.
pub fn carry_out(
    job: &Job,
    name: &str,
    source: &[u8],
    kit_files: Option<&dyn KitFiles>,
    out: &Path,
) -> Printed {
    let fail = |code: Code, message: String| {
        printed(&failure(name, code, message), job.format, job.deny_warnings)
    };
    let themes: Vec<&str> = job.themes.iter().map(String::as_str).collect();
    let outs: Vec<PathBuf> = themes.iter().map(|theme| named(out, theme)).collect();
    if let Some(out) = outs.iter().find(|out| files::same_file(&job.figure, out)) {
        return fail(Code::S019, over_the_source(out));
    }
    let want = wanted(
        job.output,
        job.transparent,
        job.selectable_text,
        job.upscale,
    );
    let data = DirData::of(&job.figure);
    let draw = if job.frames { embed_frames } else { embed };
    let mut drawn = draw(name, source, kit_files, &data, &themes, want, job.geometry);
    if status(&drawn.report, job.deny_warnings) == 0 {
        let mut files = Vec::new();
        for (image, out) in drawn.images.iter().zip(&outs) {
            let Some(bytes) = &image.bytes else {
                continue;
            };
            let all = image.earlier.iter().chain([bytes]);
            for (n, bytes) in all.enumerate() {
                let out = if job.frames {
                    files::framed(out, n.saturating_add(1))
                } else {
                    out.clone()
                };
                files.push((image, out, bytes.as_slice()));
            }
        }
        if let Some((_, out, _)) = files
            .iter()
            .find(|(_, out, _)| files::same_file(&job.figure, out))
        {
            return fail(Code::S019, over_the_source(out));
        }
        let written: Vec<_> = files.iter().map(|(_, out, b)| (out.clone(), *b)).collect();
        if let Err((out, error)) = files::write_together(&written) {
            return fail(
                Code::S018,
                format!(
                    "The output '{}' could not be written: {error}.",
                    out.display()
                ),
            );
        }
        for (image, out, _) in files {
            if let Some(size) = image.size {
                let recorded = drawn.report.add_artifact(Artifact {
                    path: out.to_string_lossy().into_owned(),
                    format: match job.output {
                        Output::Png { .. } => ArtifactFormat::Png,
                        Output::Gif { .. } => ArtifactFormat::Gif,
                        Output::Svg { .. } | Output::Check { .. } => ArtifactFormat::Svg,
                    },
                    width: size.width,
                    height: size.height,
                    shown: image.shown.clone(),
                    left_out: image.left_out.clone(),
                    clamped_from: image.clamped_from,
                });
                debug_assert!(recorded);
            }
        }
    }
    printed(&drawn.report, job.format, job.deny_warnings)
}
