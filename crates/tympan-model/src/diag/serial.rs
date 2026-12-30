//! The serialisations that are written out by hand: what is not a field by field copy.

use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};
use tympan_kernel::{Rect, SUBUNITS_PER_UNIT};

use super::{Bounds, Excused, Ratio, Subject, Units};

impl Serialize for Units {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // The divisor is a positive constant, so neither operation can fail or saturate.
        if self.0.checked_rem(SUBUNITS_PER_UNIT) == Some(0) {
            serializer.serialize_i32(self.0.saturating_div(SUBUNITS_PER_UNIT))
        } else {
            // Every i32 over 1024 is exact in a double.
            serializer.serialize_f64(f64::from(self.0) / f64::from(SUBUNITS_PER_UNIT))
        }
    }
}

impl Serialize for Subject {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut s = serializer.serialize_struct("Subject", 6)?;
        s.serialize_field("id", &self.id)?;
        s.serialize_field("path", &self.path)?;
        s.serialize_field("file", &self.file)?;
        s.serialize_field("line", &self.location.map(|l| l.line))?;
        s.serialize_field("column", &self.location.map(|l| l.column))?;
        s.serialize_field("span", &self.location.map(|l| l.span))?;
        s.end()
    }
}

impl Serialize for Excused {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let finding = &self.finding;
        let mut s = serializer.serialize_struct("Excused", 7)?;
        s.serialize_field("code", &finding.code)?;
        s.serialize_field("slug", &finding.slug)?;
        s.serialize_field("severity", &finding.severity())?;
        s.serialize_field("message", &finding.message)?;
        s.serialize_field("subjects", &finding.subjects)?;
        s.serialize_field("measurements", &finding.measurements)?;
        s.serialize_field("allow", &self.allow)?;
        s.end()
    }
}

impl From<Rect> for Bounds {
    fn from(r: Rect) -> Bounds {
        Bounds {
            x: Units(r.x0),
            y: Units(r.y0),
            width: Units(r.x1.saturating_sub(r.x0)),
            height: Units(r.y1.saturating_sub(r.y0)),
        }
    }
}

impl Serialize for Ratio {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // The divisor is a positive constant, so neither operation can fail or saturate.
        if self.0.checked_rem(10) == Some(0) {
            serializer.serialize_u32(self.0.saturating_div(10))
        } else {
            serializer.serialize_f64(f64::from(self.0) / 10.0)
        }
    }
}
