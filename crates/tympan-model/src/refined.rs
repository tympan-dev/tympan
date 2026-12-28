//! Decidable refinement types (`#[tauten::refined]`, Sovel `A82`) for bounded diagram
//! dimensions, track/padding sub-units, scale factors, and non-empty identifiers.
//!
//! Each type carries:
//! - `const fn check` and `const fn try_new` (or `fn try_new` for `String`),
//! - compile-time verified `const fn lit<const V>()` for scalar integers,
//! - validating `serde::Deserialize` that routes strictly through `try_new`, and
//! - `PREDICATE_LEAN` for Lean 4 specification alignment.

/// A bounded grid dimension (column or row count): at least 1, at most 4,096.
#[tauten::refined(value >= 1 && value <= 4096, serde)]
pub struct GridDim(usize);

/// A bounded total cell count across a figure's grids: at least 1, at most 16,384.
#[tauten::refined(value >= 1 && value <= 16384, serde)]
pub struct GridCells(usize);

/// A non-negative length in kernel sub-units (`1024` per scene unit), bounded by
/// `tympan_kernel::COORD_LIMIT` (`2^27 = 134_217_728`).
#[tauten::refined(value >= 0 && value <= 134_217_728, serde)]
pub struct NonNegSubUnits(i32);

/// A strictly positive length in kernel sub-units (`1024` per scene unit), bounded by
/// `tympan_kernel::COORD_LIMIT` (`2^27 = 134_217_728`).
#[tauten::refined(value >= 1 && value <= 134_217_728, serde)]
pub struct PositiveSubUnits(i32);

/// A raster export device scale factor (`1x` through `8x`).
#[tauten::refined(value >= 1 && value <= 8, serde)]
pub struct ScaleFactor(u8);

/// A figure reveal frame index (`1` through `64`).
#[tauten::refined(value >= 1 && value <= 64, serde)]
pub struct RevealFrame(u8);

/// A non-empty, bounded identifier for nodes, edges, groups, or kits.
#[tauten::refined(!value.is_empty() && value.len() <= 256, serde)]
pub struct NonEmptyId(String);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalar_refinements_enforce_bounds_and_const_lit() {
        assert_eq!(GridDim::lit::<1>().get(), 1);
        assert_eq!(GridDim::lit::<4096>().get(), 4096);
        assert!(GridDim::try_new(0).is_none());
        assert!(GridDim::try_new(4097).is_none());

        assert_eq!(GridCells::lit::<16384>().get(), 16384);
        assert!(GridCells::try_new(0).is_none());
        assert!(GridCells::try_new(16385).is_none());

        assert_eq!(NonNegSubUnits::lit::<0>().get(), 0);
        assert_eq!(NonNegSubUnits::lit::<1024>().get(), 1024);
        assert!(NonNegSubUnits::try_new(-1).is_none());
        assert!(NonNegSubUnits::try_new(134_217_729).is_none());

        assert_eq!(PositiveSubUnits::lit::<1>().get(), 1);
        assert!(PositiveSubUnits::try_new(0).is_none());
        assert!(PositiveSubUnits::try_new(-1024).is_none());

        assert_eq!(ScaleFactor::lit::<1>().get(), 1);
        assert_eq!(ScaleFactor::lit::<2>().get(), 2);
        assert!(ScaleFactor::try_new(0).is_none());
        assert!(ScaleFactor::try_new(9).is_none());
    }

    #[test]
    fn string_refinement_and_serde_validation() {
        assert!(NonEmptyId::try_new(String::new()).is_none());
        let id = NonEmptyId::try_new("observatory".to_owned()).unwrap();
        assert_eq!(id.get(), "observatory");

        let ok: GridDim = serde_json::from_str("12").unwrap();
        assert_eq!(ok.get(), 12);
        assert!(serde_json::from_str::<GridDim>("0").is_err());
        assert!(serde_json::from_str::<PositiveSubUnits>("0").is_err());
        assert!(serde_json::from_str::<ScaleFactor>("0").is_err());
        assert!(serde_json::from_str::<NonEmptyId>("\"\"").is_err());

        assert!(!GridDim::PREDICATE_LEAN.is_empty());
        assert!(!NonNegSubUnits::PREDICATE_LEAN.is_empty());
        assert!(!NonEmptyId::PREDICATE_LEAN.is_empty());
    }
}
