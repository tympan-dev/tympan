//! `kit check`: reads a kit directory alone, and writes the pictures of its specimen.

use std::path::{Path, PathBuf};

use tympan_engine::kitcheck::{SPECIMEN, check as check_kit};
use tympan_engine::{Artifact, Code, Format as ArtifactFormat, Want, failure};

use crate::args::KitJob;
use crate::command::{Printed, printed, status};
use crate::files::{self, DirKit};

/// The report of the kit, and with `-o` its specimen: the figure, and if it passes a picture in
/// each theme.
pub fn check(job: &KitJob) -> Printed {
    let shown = job.kit.to_string_lossy();
    let fail = |code: Code, message: String| {
        printed(
            &failure(&shown, code, message),
            job.format,
            job.deny_warnings,
        )
    };
    let Some(dir_kit) = DirKit::open(job.kit.clone()) else {
        return fail(Code::S019, format!("'{shown}' is not a kit directory."));
    };
    let png = job
        .out
        .as_deref()
        .is_some_and(|o| o.extension().is_some_and(|e| e == "png"));
    let want = match &job.out {
        None => Want::ReportOnly,
        Some(_) if png => Want::Png {
            width: None,
            scale: 1,
            upscale: false,
        },
        Some(_) => Want::Svg,
    };
    let source = job.out.as_deref().map(|out| out.with_extension("toml"));
    let name = source.as_deref().map(Path::to_string_lossy);
    let name = name.as_deref().unwrap_or(SPECIMEN);
    let mut checked = check_kit(name, &dir_kit, want);
    let (Some(out), Some(source)) = (&job.out, &source) else {
        return printed(&checked.drawn.report, job.format, job.deny_warnings);
    };
    // Nothing of the kit is written over.
    if out.parent().is_some_and(|p| files::same_file(p, &job.kit)) {
        return fail(
            Code::S019,
            "The specimen is not written into the kit's own directory.".to_owned(),
        );
    }
    let write = |path: &PathBuf, bytes: &[u8]| {
        files::write_atomic(path, bytes).map_err(|error| {
            fail(
                Code::S018,
                format!(
                    "The output '{}' could not be written: {error}.",
                    path.display()
                ),
            )
        })
    };
    if let Err(refusal) = write(source, checked.source.as_bytes()) {
        return refusal;
    }
    if status(&checked.drawn.report, job.deny_warnings) == 0 {
        for image in &checked.drawn.images {
            let Some(bytes) = &image.bytes else {
                continue;
            };
            let extension = if png { "png" } else { "svg" };
            let path = out.with_extension(format!("{}.{extension}", image.theme));
            if let Err(refusal) = write(&path, bytes) {
                return refusal;
            }
            if let Some(size) = image.size {
                let recorded = checked.drawn.report.add_artifact(Artifact {
                    path: path.to_string_lossy().into_owned(),
                    format: if png {
                        ArtifactFormat::Png
                    } else {
                        ArtifactFormat::Svg
                    },
                    width: size.width,
                    height: size.height,
                    shown: image.shown.clone(),
                    left_out: None,
                    clamped_from: None,
                });
                debug_assert!(recorded);
            }
        }
    }
    printed(&checked.drawn.report, job.format, job.deny_warnings)
}
