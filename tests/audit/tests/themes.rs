//! The scenes judged in every theme (#384). Place and snap afresh from each theme's kit:
//! comparing two reports would not catch the engine reusing the first theme's geometry.

use std::collections::BTreeSet;

use crate::support::{generate, parallel, passing, root, setting};
use tympan_engine::{DataFiles, Diagnostic, KitFiles};
use tympan_export::{ExportError, snapped_figure, snapped_scene};
use tympan_kernel::Scene;
use tympan_kit::Builtin;
use tympan_model::figure::Figure;
use tympan_model::id::Name;
use tympan_model::kit::Kit;
use tympan_model::placed::Placed;
use tympan_text::Fonts;

struct Directory(&'static str);

impl DataFiles for Directory {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        std::fs::read(root().join(self.0).join(path)).ok()
    }
}

impl KitFiles for Directory {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        DataFiles::read(self, path)
    }
}

fn colors(figure: &Figure) -> Vec<(&Name, &str)> {
    figure
        .style
        .colors
        .iter()
        .map(|c| (&c.name.value, c.value.value.as_str()))
        .collect()
}

fn themes(files: &dyn KitFiles, colors: &[(&Name, &str)]) -> Vec<Kit> {
    let names = tympan_kit::themes(files);
    for required in ["light", "dark"] {
        assert!(names.iter().any(|name| name == required), "{names:?}");
    }
    names
        .iter()
        .map(|name| {
            let (kit, refused) =
                tympan_kit::resolve_with(files, name, colors).expect("a valid kit");
            assert!(refused.is_empty(), "{name}: {refused:?}");
            assert_eq!(&kit.identity.theme, name);
            kit
        })
        .collect()
}

fn place(figure: &Figure, kit: &Kit) -> Result<Placed, Vec<Diagnostic>> {
    let fonts = Fonts::new(&kit.typography.fonts)
        .with_math(kit.typography.math.filter(|_| figure.settings.math));
    let placed = if let Some(chart) = figure.charts().standalone() {
        tympan_chart::place(figure, chart, kit, &fonts)
    } else if let Some(sequence) = figure.sequence() {
        tympan_sequence::place(figure, sequence, kit, &fonts)
    } else if let Some(timeline) = figure.timeline() {
        tympan_chart::place_timeline(figure, timeline, kit, &fonts)
    } else {
        tympan_engine::place_diagram(figure, kit, &fonts)
    }?;
    assert_eq!(
        placed.drawing().background,
        kit.palette.paper,
        "{} theme",
        kit.identity.theme
    );
    Ok(tympan_engine::outlines::dressed(figure, kit, placed))
}

fn on_grid(figure: &Figure, placed: &Placed, pixels: i32) -> Result<Scene, ExportError> {
    let drawing = placed.drawing();
    let grid = snapped_figure(placed.scene(), drawing, pixels)?;
    let mut scene = snapped_scene(placed.scene(), drawing, &grid, pixels)?;
    // The exporter leaves strokes for the stage that knows how to read them.
    if !placed.scene().strokes.is_empty() {
        scene.strokes = if figure.sequence().is_some() {
            tympan_sequence::strokes(&grid)
        } else {
            tympan_chart::stroke::of_scene(&grid)
        };
    }
    Ok(scene)
}

/// Compare even the scenes the checker would refuse. Generated figures may fail to place or
/// snap, but never in just one theme. Return whether every width gave a scene to compare.
fn compare(name: &str, figure: &Figure, kits: &[Kit]) -> bool {
    let first = place(figure, &kits[0]);
    let mut complete = first.is_ok();
    for kit in &kits[1..] {
        let pair = format!(
            "{name}: {} and {}",
            kits[0].identity.theme, kit.identity.theme
        );
        let next = place(figure, kit);
        assert_eq!(first.is_ok(), next.is_ok(), "{pair}: placement");
        let (Ok(a), Ok(b)) = (&first, &next) else {
            continue;
        };
        assert_eq!(a.items(), b.items(), "{pair}: identity");
        assert_eq!(a.scene(), b.scene(), "{pair}: placed");
        let whole = |units: i32| (units.saturating_add(512) / 1024).max(1);
        let page = figure
            .settings
            .target
            .as_ref()
            .and_then(|t| t.screen.as_ref())
            .map_or(830, |t| whole(t.width_px.value));
        let shown = page.min(whole(a.drawing().width));
        // The page at 1x and 2x, and fixed device widths even for a small canvas.
        for width in BTreeSet::from([shown, 2 * shown, 600, 830, 1200]) {
            let left = on_grid(figure, a, width);
            let right = on_grid(figure, b, width);
            assert_eq!(left, right, "{pair}: {width} pixels");
            complete &= left.is_ok();
        }
    }
    complete
}

#[test]
fn committed_figures_have_the_same_scene_in_every_theme() {
    let mut figures = passing();
    assert!(
        figures
            .iter()
            .any(|(name, _)| name.starts_with("gallery/tympan/"))
    );
    let showcase = Directory("gallery/showcase");
    let before = figures.len();
    for entry in std::fs::read_dir(root().join(showcase.0)).expect("the showcase") {
        let path = entry.expect("an entry").path();
        if path.extension().is_some_and(|e| e == "toml") {
            let name = path.file_name().unwrap().to_string_lossy();
            figures.push((
                format!("{}/{name}", showcase.0),
                std::fs::read(&path).expect("a figure"),
            ));
        }
    }
    assert!(figures.len() > before, "no showcase figures");
    figures.sort();
    parallel(figures.len(), |i| {
        let (name, source) = &figures[i];
        let figure = tympan_source::parse_with(name, source, &showcase).expect("a figure");
        let kits = themes(&Builtin, &colors(&figure));
        assert!(compare(name, &figure, &kits), "{name}: missing scene");
    });
    println!("{} figures compared in every theme", figures.len());
}

#[test]
fn a_third_theme_keeps_the_scene_even_at_a_failing_width() {
    let fixtures = "crates/tympan-engine/tests/fixtures";
    let dusk = Directory("crates/tympan-engine/tests/fixtures/accept/dusk");
    for name in ["carpark.toml", "accept/w011.toml"] {
        let source = std::fs::read(root().join(fixtures).join(name)).expect("a fixture");
        let figure = tympan_source::parse(name, &source).expect("a figure");
        let kits = themes(&dusk, &colors(&figure));
        assert!(kits.iter().any(|kit| kit.identity.theme == "dusk"));
        assert!(compare(name, &figure, &kits), "{name}: missing scene");
    }
}

#[test]
fn generated_figures_keep_their_scene_on_blueprint_paper() {
    let kits = themes(&Directory("kits/drafting"), &[]);
    let seed = setting("AUDIT_SEED", 28);
    let count = setting("AUDIT_FIGURES", 240) as usize;
    let grids = parallel(count, |i| {
        let write = [generate::numbered, generate::tabled, generate::worded][i % 3];
        let source = write(seed, (i / 3) as u64);
        let Ok(figure) = tympan_source::parse("figure.toml", source.as_bytes()) else {
            return false;
        };
        compare(&format!("seed {seed}, figure {i}"), &figure, &kits)
    });
    let placed = grids.into_iter().filter(|&complete| complete).count();
    println!("seed {seed}: {placed} of {count} figures snapped in every theme");
    assert!(placed * 8 > count, "only {placed} figures snapped");
}
