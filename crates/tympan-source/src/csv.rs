//! CSV with a header row and RFC 4180 quoting, as columns of cells. The fields are separated
//! by commas unless the chart declares another separator.

use std::iter::Peekable;
use std::str::Chars;

/// A header and its cells, `None` for an empty one.
pub(crate) type Column = (String, Vec<Option<String>>);

/// The most columns of a data file. Names are compared with one another, so this bounds the work.
pub(crate) const MOST_COLUMNS: usize = 1000;

/// The columns of a CSV file: each header with its cells, `None` for an empty one. `most` bounds
/// the cells read.
///
/// # Errors
///
/// Why the bytes are not such a file, naming the line.
pub(crate) fn columns(bytes: &[u8], most: usize, separator: char) -> Result<Vec<Column>, String> {
    let text = std::str::from_utf8(bytes).map_err(|_bytes| "the file is not UTF-8.".to_owned())?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut read = Read {
        columns: Vec::new(),
        cells: 0,
        most,
    };
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut line = 1_usize;
    let mut chars = text.chars().peekable();
    loop {
        let c = chars.next();
        match c {
            Some('"') if field.is_empty() => quoted(&mut chars, &mut field, &mut line)?,
            Some(c) if c == separator => row.push(std::mem::take(&mut field)),
            Some('\r') if chars.peek() == Some(&'\n') => {}
            Some('\n') | None => {
                let blank = row.is_empty() && field.is_empty();
                if !(blank && (c.is_none() || chars.peek().is_none())) {
                    row.push(std::mem::take(&mut field));
                    read.row(&mut row, line)?;
                }
                line = line.saturating_add(1);
                if c.is_none() {
                    break;
                }
            }
            Some(c) => field.push(c),
        }
    }
    if read.columns.is_empty() {
        return Err("the file is empty; it needs a header row.".to_owned());
    }
    Ok(read.columns)
}

/// What follows an opening quote, up to the quote that closes it.
fn quoted(
    chars: &mut Peekable<Chars<'_>>,
    field: &mut String,
    line: &mut usize,
) -> Result<(), String> {
    loop {
        match chars.next() {
            Some('"') if chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            Some('"') => return Ok(()),
            Some(c) => {
                *line = line.saturating_add(usize::from(c == '\n'));
                field.push(c);
            }
            None => return Err(format!("line {line} opens a quote that is never closed.")),
        }
    }
}

/// The columns read so far and the cells they hold.
struct Read {
    columns: Vec<Column>,
    cells: usize,
    most: usize,
}

impl Read {
    /// The fields of one row: the header when there is none yet. Leaves `row` empty.
    fn row(&mut self, row: &mut Vec<String>, line: usize) -> Result<(), String> {
        if self.columns.is_empty() {
            return self.header(row);
        }
        if row.len() != self.columns.len() {
            return Err(format!(
                "line {line} has {} fields and the header has {}.",
                row.len(),
                self.columns.len()
            ));
        }
        self.cells = self.cells.saturating_add(row.len());
        // One column of them is the x axis.
        if self.cells > self.most.saturating_mul(2) {
            return Err(format!("the file has more than {} values.", self.most));
        }
        for ((_, column), cell) in self.columns.iter_mut().zip(row.drain(..)) {
            column.push((!cell.trim().is_empty()).then_some(cell));
        }
        Ok(())
    }

    fn header(&mut self, row: &mut Vec<String>) -> Result<(), String> {
        if row.len() > MOST_COLUMNS {
            return Err(format!("it has more than {MOST_COLUMNS} columns."));
        }
        for name in row.drain(..) {
            if self.columns.iter().any(|(n, _)| *n == name) {
                return Err(format!("the header names `{name}` twice."));
            }
            self.columns.push((name, Vec::new()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Column;

    /// A comma-separated file's columns.
    fn columns(bytes: &[u8], most: usize) -> Result<Vec<Column>, String> {
        super::columns(bytes, most, ',')
    }

    #[test]
    fn quoting_line_ends_and_empty_cells() {
        let file = b"\xef\xbb\xbfmonth,\"Visits, all\"\r\n2026-01,\"1\"\r\n2026-02,\r\n";
        let read = columns(file, 100).expect("CSV");
        assert_eq!(read[0].0, "month");
        assert_eq!(read[1].0, "Visits, all");
        assert_eq!(read[1].1, [Some("1".to_owned()), None]);
        assert_eq!(
            columns(b"a\n\"x\"\"y\"", 100).expect("CSV")[0].1,
            [Some("x\"y".to_owned())]
        );
    }

    #[test]
    fn what_is_not_csv_is_refused_by_line() {
        let wide: Vec<String> = (0..1001).map(|n| format!("c{n}")).collect();
        assert!(
            columns(wide.join(",").as_bytes(), 100)
                .expect_err("wide")
                .contains("1000 columns")
        );
        assert_eq!(
            columns(wide[..1000].join(",").as_bytes(), 100).map(|c| c.len()),
            Ok(1000)
        );
        assert!(
            columns(b"a,b\n1\n", 100)
                .expect_err("short")
                .contains("line 2")
        );
        assert!(
            columns(b"a\n\"1", 100)
                .expect_err("open")
                .contains("never closed")
        );
        assert!(columns(b"a,a\n", 100).is_err());
        assert!(columns(b"", 100).is_err());
        assert!(columns(b"a\n1\n2\n3\n", 1).is_err());
    }
}
