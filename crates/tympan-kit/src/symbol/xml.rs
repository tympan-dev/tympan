//! The XML a symbol file may use: elements and attributes, comments and the XML declaration.
//! Text, entities, document types, processing instructions and CDATA are refused, so nothing
//! is ever expanded or fetched. The reader is a loop over a stack and bounds its own work.

/// The most bytes a symbol file may have.
const MOST_BYTES: usize = 65_536;
/// The most elements in one file.
const MOST_ELEMENTS: usize = 512;
/// The deepest nesting, which also bounds every walk over the tree.
const MOST_DEPTH: usize = 32;

/// One element with its attributes in file order.
#[derive(Debug)]
pub(super) struct Element {
    pub(super) name: String,
    pub(super) attributes: Vec<(String, String)>,
    pub(super) children: Vec<Element>,
}

impl Element {
    pub(super) fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

/// The root element of a file, or why the file is refused.
pub(super) fn parse(bytes: &[u8]) -> Result<Element, String> {
    if bytes.len() > MOST_BYTES {
        return Err(format!("the file is larger than {MOST_BYTES} bytes"));
    }
    let text =
        std::str::from_utf8(bytes).map_err(|error| format!("the file is not UTF-8: {error}"))?;
    let mut rest = text.strip_prefix('\u{feff}').unwrap_or(text);
    if let Some(after) = rest.strip_prefix("<?xml ") {
        rest = skip_past(after, "?>", "the XML declaration")?;
    }
    let mut open: Vec<Element> = Vec::new();
    let mut root: Option<Element> = None;
    let mut elements = 0_usize;
    loop {
        rest = rest.trim_start_matches(space);
        if rest.is_empty() {
            break;
        }
        if let Some(after) = rest.strip_prefix("<!--") {
            rest = skip_past(after, "-->", "a comment")?;
        } else if rest.starts_with("<!") {
            return Err("a document type, entity or CDATA section is not allowed".to_owned());
        } else if rest.starts_with("<?") {
            return Err(
                "a processing instruction, such as a style sheet, is not allowed".to_owned(),
            );
        } else if let Some(after) = rest.strip_prefix("</") {
            let (name, after) = name(after)?;
            rest = after
                .trim_start_matches(space)
                .strip_prefix('>')
                .ok_or_else(|| format!("`</{name}` is not closed with `>`"))?;
            let element = open
                .pop()
                .filter(|element| element.name == name)
                .ok_or_else(|| format!("`</{name}>` closes nothing that is open"))?;
            close(element, &mut open, &mut root)?;
        } else if let Some(after) = rest.strip_prefix('<') {
            elements = elements.saturating_add(1);
            if elements > MOST_ELEMENTS {
                return Err(format!("more than {MOST_ELEMENTS} elements"));
            }
            if open.len() >= MOST_DEPTH {
                return Err(format!("elements nest deeper than {MOST_DEPTH}"));
            }
            let (element, empty, after) = start_tag(after)?;
            rest = after;
            if empty {
                close(element, &mut open, &mut root)?;
            } else {
                open.push(element);
            }
        } else {
            let within = open.last().map_or("the file", |e| e.name.as_str());
            return Err(format!("text is not allowed (in `{within}`)"));
        }
    }
    if let Some(element) = open.last() {
        return Err(format!("`<{}>` is never closed", element.name));
    }
    root.ok_or_else(|| "the file has no element".to_owned())
}

fn close(element: Element, open: &mut [Element], root: &mut Option<Element>) -> Result<(), String> {
    match open.last_mut() {
        Some(parent) => parent.children.push(element),
        None if root.is_none() => *root = Some(element),
        None => return Err(format!("a second root element `{}`", element.name)),
    }
    Ok(())
}

fn space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}

fn skip_past<'a>(text: &'a str, end: &str, what: &str) -> Result<&'a str, String> {
    text.split_once(end)
        .map(|(_, after)| after)
        .ok_or_else(|| format!("{what} is never closed"))
}

/// An element or attribute name. A colon is kept, so that `xlink:href` is named in the refusal.
fn name(text: &str) -> Result<(&str, &str), String> {
    let end = text
        .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':')))
        .unwrap_or(text.len());
    let (name, rest) = text.split_at_checked(end).unwrap_or((text, ""));
    if name.starts_with(|c: char| c.is_ascii_alphabetic()) {
        Ok((name, rest))
    } else {
        Err("`<` is not followed by a name".to_owned())
    }
}

/// The rest of a start tag: its name and attributes, whether it closes itself, what follows.
fn start_tag(text: &str) -> Result<(Element, bool, &str), String> {
    let (tag, mut rest) = name(text)?;
    let mut element = Element {
        name: tag.to_owned(),
        attributes: Vec::new(),
        children: Vec::new(),
    };
    loop {
        let trimmed = rest.trim_start_matches(space);
        if let Some(after) = trimmed.strip_prefix("/>") {
            return Ok((element, true, after));
        }
        if let Some(after) = trimmed.strip_prefix('>') {
            return Ok((element, false, after));
        }
        let malformed = || format!("`<{tag}>` is not well formed");
        if trimmed.len() == rest.len() {
            return Err(malformed());
        }
        let (key, after) = name(trimmed).map_err(|why| format!("{}: {why}", malformed()))?;
        let after = after
            .trim_start_matches(space)
            .strip_prefix('=')
            .ok_or_else(malformed)?
            .trim_start_matches(space);
        let quote = after
            .chars()
            .next()
            .filter(|c| matches!(c, '"' | '\''))
            .ok_or_else(malformed)?;
        let (value, after) = after
            .strip_prefix(quote)
            .and_then(|inner| inner.split_once(quote))
            .ok_or_else(malformed)?;
        if value.contains(['&', '<']) {
            return Err(format!(
                "`{key}` of `<{tag}>` uses an entity or `<`, which is not allowed"
            ));
        }
        if element.attribute(key).is_some() {
            return Err(format!("`<{tag}>` states `{key}` twice"));
        }
        element.attributes.push((key.to_owned(), value.to_owned()));
        rest = after;
    }
}
