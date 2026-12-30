//! The kit roles a box or key entry names, looked up, each unknown one reported.

use tympan_model::diag::{Code, Diagnostic};
use tympan_model::figure::{BoxDecl, Figure};
use tympan_model::id::{ItemRef, Name};
use tympan_model::kit::{BorderStyle, BoxStyle, ColorRole, Kit, Symbol, TextStyle};
use tympan_model::near;
use tympan_model::span::Located;

/// Where the roles of one item are looked up, and where the unknown ones are reported.
pub(super) struct Lookup<'f, 'a> {
    pub(super) figure: &'f Figure,
    pub(super) kit: &'a Kit,
    pub(super) item: ItemRef,
    pub(super) found: &'f mut Vec<Diagnostic>,
}

/// The roles of a box.
pub(super) struct Roles<'a> {
    pub(super) style: &'a BoxStyle,
    pub(super) border: Option<BorderStyle>,
    pub(super) color: Option<ColorRole>,
    pub(super) text: &'a TextStyle,
    pub(super) symbol: Option<&'a Symbol>,
}

impl<'a> Lookup<'_, 'a> {
    pub(super) fn unknown(&mut self, kind: &str, name: &Located<Name>, ending: String) {
        let mut diagnostic = Diagnostic::new(
            Code::K003,
            format!(
                "The kit '{}' has no {kind} '{}'{ending}",
                self.kit.identity.name, name.value
            ),
        );
        diagnostic
            .subjects
            .push(self.figure.subject(Some(&self.item), &name.path, name.span));
        self.found.push(diagnostic);
    }

    /// The colour `name` names, if any: `None` when the kit has no such colour.
    pub(super) fn color(&mut self, name: Option<&Located<Name>>) -> Option<Option<ColorRole>> {
        let Some(name) = name else {
            return Some(None);
        };
        let kit = self.kit;
        match kit.palette.colors.get(&name.value) {
            Some(color) => Some(Some(*color)),
            None => {
                self.unknown("colour", name, kit.color_ending(name.value.as_str()));
                None
            }
        }
    }

    pub(super) fn border(&mut self, name: Option<&Located<Name>>) -> Option<Option<BorderStyle>> {
        let Some(name) = name else {
            return Some(None);
        };
        let kit = self.kit;
        kit.border(name.value.as_str()).map(Some).or_else(|| {
            let ending = near::ending(name.value.as_str(), kit.border_names());
            self.unknown("border", name, ending);
            None
        })
    }

    fn style(&mut self, decl: &BoxDecl) -> Option<&'a BoxStyle> {
        let kit = self.kit;
        let default_style = if decl.inside.container.is_some() {
            &kit.boxes.container
        } else if decl.inside.table.is_some() {
            kit.table_box()
        } else {
            &kit.boxes.plain
        };
        let Some(name) = &decl.look.style else {
            return Some(default_style);
        };
        kit.box_style(name.value.as_str()).or_else(|| {
            let ending = kit.box_style_ending(name.value.as_str());
            self.unknown("box style", name, ending);
            None
        })
    }

    fn text(&mut self, decl: &BoxDecl) -> Option<&'a TextStyle> {
        let kit = self.kit;
        let default_text: &TextStyle = if decl.inside.container.is_some() {
            &kit.typography.text.group
        } else if decl.inside.table.is_some() {
            &kit.boxes.table.head_text
        } else {
            &kit.typography.text.label
        };
        let Some(name) = &decl.look.text else {
            return Some(default_text);
        };
        kit.text_style(name.value.as_str()).or_else(|| {
            let ending = near::ending(name.value.as_str(), kit.text_style_names());
            self.unknown("text role", name, ending);
            None
        })
    }

    fn symbol(&mut self, name: Option<&Located<Name>>) -> Option<Option<&'a Symbol>> {
        let Some(name) = name else {
            return Some(None);
        };
        let kit = self.kit;
        match kit.symbols.get(&name.value) {
            Some(symbol) => Some(Some(symbol)),
            None => {
                let symbols = kit.symbols.keys().map(Name::as_str);
                self.unknown("symbol", name, near::ending(name.value.as_str(), symbols));
                None
            }
        }
    }

    /// Every role of a box. All that are unknown are reported before it is refused.
    pub(super) fn roles(&mut self, decl: &'a BoxDecl) -> Option<Roles<'a>> {
        let style = self.style(decl);
        let border = self.border(decl.look.border.as_ref());
        let color = match &decl.look.color {
            Some(_) => self.color(decl.look.color.as_ref()),
            None => Some(style.and_then(|s| s.color)),
        };
        let text = self.text(decl);
        let symbol = self.symbol(decl.look.symbol.as_ref());
        Some(Roles {
            style: style?,
            border: border?,
            color: color?,
            text: text?,
            symbol: symbol?,
        })
    }
}
