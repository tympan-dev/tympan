//! A kit that extends the built-in one with a single symbol, `probe`, held in memory.

use tympan_kit::{KitFiles, resolve};
use tympan_model::diag::Diagnostic;
use tympan_model::id::Name;
use tympan_model::kit::{Kit, Symbol};

pub struct Probe {
    pub toml: String,
    pub svg: Vec<u8>,
}

impl KitFiles for Probe {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        match path {
            "kit.toml" => Some(self.toml.clone().into_bytes()),
            "f" => Some(b"x".to_vec()),
            "probe.svg" => Some(self.svg.clone()),
            _ => None,
        }
    }
}

/// Everything a kit must have besides symbols, with a stand-in for the font, which the kit
/// does not parse: reading the built-in kit's fonts for every probe would be slow.
pub const HEAD: &str = r##"kit = 1
name = "probe"
font.f = { file = "f", sha256 = "2d711642b726b04401627ca9fbac32f5c8530fb1903cc4db02258717921a4881" }
box.plain = { radius = 0, stroke = 0, padding = 0 }
box.container = { radius = 0, stroke = 0, padding = 0 }
edge.default = { stroke = 1, corner = 0, head = "none", label_gap = 0 }
spacing = { column_gap = 0, row_gap = 0, clearance = 0, lane_pitch = 1, margin = 0, title_gap = 0 }

[text]
title = { font = "f", size = 1, weight = 400, line_height = 1 }
box = { font = "f", size = 1, weight = 400, line_height = 1 }
note = { font = "f", size = 1, weight = 400, line_height = 1 }
group = { font = "f", size = 1, weight = 400, line_height = 1 }
edge = { font = "f", size = 1, weight = 400, line_height = 1 }

[theme.dark]
paper = "#000000"
ink = "#FFFFFF"
muted = "#888888"
neutral = "slate"
color.slate = { fill = "#111111", line = "#777777", text = "#EEEEEE" }

[symbol.probe]
"##;

/// A kit whose `probe` has these bounds (x, y, width, height) and this file.
pub fn probe(bounds: &str, svg: &[u8]) -> Probe {
    Probe {
        toml: format!(
            "{HEAD}file = \"probe.svg\"\nbounds = {bounds}\n\
             ports = {{ n = [0, 0], e = [0, 0], s = [0, 0], w = [0, 0] }}\n"
        ),
        svg: svg.to_vec(),
    }
}

pub fn read(kit: &Probe) -> Result<Symbol, Vec<Diagnostic>> {
    resolve(kit, "dark").map(|kit: Kit| {
        kit.symbols
            .get(&Name::new("probe").expect("a name"))
            .expect("the probe")
            .clone()
    })
}

/// `body` inside an `svg` element.
pub fn svg(body: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\">{body}</svg>")
}
