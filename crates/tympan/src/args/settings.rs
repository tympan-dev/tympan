//! The values of the options given, by what they are about.

use super::*;
use tympan_engine::Scale;

/// The values of the options that were given; which of them a command takes is in
/// [`crate::options`].
/// The values of the options that were given; which of them a command takes is in
/// [`crate::options`].
#[derive(Default)]
pub struct Settings {
    pub(super) out: Option<PathBuf>,
    pub(super) kit: Option<PathBuf>,
    pub(super) before: Option<PathBuf>,
    pub drawing: Drawing,
    pub reporting: Reporting,
    pub(super) fixing: Fixing,
}

/// What to draw, and how.
#[derive(Default)]
pub struct Drawing {
    pub(super) theme: Option<String>,
    pub(super) themes: Option<Vec<String>>,
    pub(super) width: Option<u32>,
    pub(super) scale: Option<Scale>,
    pub(super) snap_width: Option<u32>,
    pub upscale: bool,
    pub(super) transparent: bool,
    pub(super) selectable_text: bool,
    pub(super) frames: bool,
}

/// What the report holds, how it is written and what fails the run.
#[derive(Default)]
pub struct Reporting {
    format: Option<Format>,
    pub(super) geometry: bool,
    pub(super) plan: bool,
    pub deny_warnings: bool,
}

impl Reporting {
    pub fn format(&self) -> Format {
        self.format.unwrap_or_default()
    }
}

/// Which fixes or arrangements to apply.
#[derive(Default)]
pub(super) struct Fixing {
    pub(super) codes: Vec<Code>,
    pub(super) pick: Option<usize>,
    pub(super) dry_run: bool,
    pub(super) keep: bool,
    pub(super) all: bool,
}

impl Settings {
    pub fn of(given: Vec<Given>) -> Result<Self, String> {
        let mut all = Settings::default();
        for Given { flag, name, value } in given {
            let text = || value.to_string_lossy().into_owned();
            match flag {
                Flag::Out => once(name, &mut all.out, PathBuf::from(value))?,
                Flag::Kit => once(name, &mut all.kit, PathBuf::from(value))?,
                Flag::Before => once(name, &mut all.before, PathBuf::from(value))?,
                Flag::Theme => once(name, &mut all.drawing.theme, text())?,
                Flag::Themes => once(name, &mut all.drawing.themes, theme_list(&value)?)?,
                Flag::Format => {
                    let given = match value.to_str() {
                        Some("json") => Format::Json,
                        Some("text") => Format::Text,
                        _ => return Err("'--format' is json or text.".to_owned()),
                    };
                    once(name, &mut all.reporting.format, given)?;
                }
                Flag::Width => once(name, &mut all.drawing.width, count(name, &value)?)?,
                Flag::Scale => once(name, &mut all.drawing.scale, scale(name, &value)?)?,
                Flag::SnapWidth => once(name, &mut all.drawing.snap_width, count(name, &value)?)?,
                Flag::SelectableText => all.drawing.selectable_text = true,
                Flag::Upscale => all.drawing.upscale = true,
                Flag::Transparent => all.drawing.transparent = true,
                Flag::Frames => all.drawing.frames = true,
                Flag::Geometry => all.reporting.geometry = true,
                Flag::Plan => all.reporting.plan = true,
                Flag::DenyWarnings => all.reporting.deny_warnings = true,
                Flag::Code => {
                    let parsed = value.to_str().and_then(Code::parse).ok_or_else(|| {
                        format!(
                            "'{}' is not a diagnostic code, such as G004.",
                            value.to_string_lossy()
                        )
                    })?;
                    all.fixing.codes.push(parsed);
                }
                Flag::Fix => {
                    let index = value
                        .to_str()
                        .and_then(|v| v.parse::<usize>().ok())
                        .filter(|&n| n > 0)
                        .ok_or_else(|| format!("'{name}' is a whole number of at least 1."))?;
                    once(name, &mut all.fixing.pick, index)?;
                }
                Flag::DryRun => all.fixing.dry_run = true,
                Flag::Keep => all.fixing.keep = true,
                Flag::All => all.fixing.all = true,
            }
        }
        Ok(all)
    }
}

/// A whole number of at least 1.
pub(super) fn count(name: &str, value: &OsString) -> Result<u32, String> {
    value
        .to_str()
        .and_then(|v| v.parse().ok())
        .filter(|&n| n > 0)
        .ok_or_else(|| format!("'{name}' is a whole number of at least 1."))
}

fn scale(name: &str, value: &OsString) -> Result<Scale, String> {
    value.to_str().and_then(Scale::parse).ok_or_else(|| {
        format!("'{name}' is a number of at least 1 in quarters, such as 1.25, 1.5 or 2.")
    })
}

/// The names of `--themes`, each of which goes into a file name.
pub(super) fn theme_list(value: &OsString) -> Result<Vec<String>, String> {
    let names: Vec<String> = value
        .to_string_lossy()
        .split(',')
        .map(str::to_owned)
        .collect();
    let plain = |name: &String| {
        !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    };
    let twice = names
        .iter()
        .enumerate()
        .any(|(i, name)| names.iter().take(i).any(|before| before == name));
    if names.iter().all(plain) && !twice {
        Ok(names)
    } else {
        Err("'--themes' is a list of theme names such as light,dark.".to_owned())
    }
}

pub(super) fn once<T>(what: &str, slot: &mut Option<T>, value: T) -> Result<(), String> {
    match slot.replace(value) {
        None => Ok(()),
        Some(_) => Err(format!("'{what}' was given twice.")),
    }
}
