//! The `GSUB` table: ligatures.

use std::collections::BTreeMap;

/// Builds a minimal `GSUB` v1.0 table with one LookupType 4 (Ligature Substitution) lookup
/// attached to the `liga` feature under `DFLT` and `latn` scripts.
pub(super) fn build_gsub(ligatures: &BTreeMap<Vec<u16>, u16>) -> Vec<u8> {
    // Group ligatures by first component GID (sorted ascending via BTreeMap).
    let mut by_first: BTreeMap<u16, Vec<(Vec<u16>, u16)>> = BTreeMap::new();
    for (components, &lig_gid) in ligatures {
        if let Some((&first, rest)) = components.split_first()
            && !rest.is_empty()
        {
            by_first
                .entry(first)
                .or_default()
                .push((rest.to_vec(), lig_gid));
        }
    }
    for group in by_first.values_mut() {
        // Longest ligatures first (required by OpenType GSUB LookupType 4 matching order).
        group.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.0.cmp(&b.0)));
    }

    // Coverage Format 1.
    let mut coverage = Vec::with_capacity(4_usize.saturating_add(by_first.len().saturating_mul(2)));
    coverage.extend_from_slice(&1_u16.to_be_bytes()); // coverageFormat = 1
    coverage.extend_from_slice(&u16::try_from(by_first.len()).unwrap_or(0).to_be_bytes());
    for &first_gid in by_first.keys() {
        coverage.extend_from_slice(&first_gid.to_be_bytes());
    }

    // Build each LigatureSet table.
    let mut lig_sets: Vec<Vec<u8>> = Vec::with_capacity(by_first.len());
    for group in by_first.values() {
        let count = u16::try_from(group.len()).unwrap_or(0);
        let mut lig_tables: Vec<Vec<u8>> = Vec::with_capacity(group.len());
        for (rest, lig_gid) in group {
            let mut tbl = Vec::with_capacity(4_usize.saturating_add(rest.len().saturating_mul(2)));
            tbl.extend_from_slice(&lig_gid.to_be_bytes());
            let comp_count = u16::try_from(rest.len().saturating_add(1)).unwrap_or(2);
            tbl.extend_from_slice(&comp_count.to_be_bytes());
            for &g in rest {
                tbl.extend_from_slice(&g.to_be_bytes());
            }
            lig_tables.push(tbl);
        }
        let header_len = 2_usize.saturating_add(usize::from(count).saturating_mul(2));
        let mut set_bytes = Vec::with_capacity(header_len);
        set_bytes.extend_from_slice(&count.to_be_bytes());
        let mut off = header_len;
        for tbl in &lig_tables {
            set_bytes.extend_from_slice(&u16::try_from(off).unwrap_or(0).to_be_bytes());
            off = off.saturating_add(tbl.len());
        }
        for tbl in lig_tables {
            set_bytes.extend_from_slice(&tbl);
        }
        lig_sets.push(set_bytes);
    }

    // LigatureSubstFormat1 subtable.
    let set_count = u16::try_from(lig_sets.len()).unwrap_or(0);
    let cov_offset = 6_usize.saturating_add(usize::from(set_count).saturating_mul(2));
    let mut subtable = Vec::new();
    subtable.extend_from_slice(&1_u16.to_be_bytes()); // substFormat = 1
    subtable.extend_from_slice(&u16::try_from(cov_offset).unwrap_or(0).to_be_bytes());
    subtable.extend_from_slice(&set_count.to_be_bytes());
    let mut set_off = cov_offset.saturating_add(coverage.len());
    for set in &lig_sets {
        subtable.extend_from_slice(&u16::try_from(set_off).unwrap_or(0).to_be_bytes());
        set_off = set_off.saturating_add(set.len());
    }
    subtable.extend_from_slice(&coverage);
    for set in lig_sets {
        subtable.extend_from_slice(&set);
    }

    // ScriptList: `DFLT` and `latn`, both pointing to the same ScriptTable + LangSysTable.
    let mut script_list = Vec::new();
    script_list.extend_from_slice(&2_u16.to_be_bytes()); // scriptCount = 2
    script_list.extend_from_slice(b"DFLT");
    script_list.extend_from_slice(&14_u16.to_be_bytes()); // offset to ScriptTable
    script_list.extend_from_slice(b"latn");
    script_list.extend_from_slice(&14_u16.to_be_bytes()); // offset to ScriptTable
    // ScriptTable at offset 14 (4 bytes): defaultLangSysOffset = 4, langSysCount = 0.
    script_list.extend_from_slice(&4_u16.to_be_bytes());
    script_list.extend_from_slice(&0_u16.to_be_bytes());
    // LangSysTable at offset 18 (8 bytes): lookupOrder=0, reqFeature=0xFFFF, count=1, [0].
    script_list.extend_from_slice(&0_u16.to_be_bytes());
    script_list.extend_from_slice(&0xffff_u16.to_be_bytes());
    script_list.extend_from_slice(&1_u16.to_be_bytes());
    script_list.extend_from_slice(&0_u16.to_be_bytes());

    // FeatureList: 1 feature (`liga`) -> Lookup 0.
    let mut feature_list = Vec::new();
    feature_list.extend_from_slice(&1_u16.to_be_bytes()); // featureCount = 1
    feature_list.extend_from_slice(b"liga");
    feature_list.extend_from_slice(&8_u16.to_be_bytes()); // offset to FeatureTable
    // FeatureTable at offset 8 (6 bytes): params=0, lookupCount=1, [0].
    feature_list.extend_from_slice(&0_u16.to_be_bytes());
    feature_list.extend_from_slice(&1_u16.to_be_bytes());
    feature_list.extend_from_slice(&0_u16.to_be_bytes());

    // LookupList: 1 lookup (Type 4) -> subtable.
    let mut lookup_list = Vec::new();
    lookup_list.extend_from_slice(&1_u16.to_be_bytes()); // lookupCount = 1
    lookup_list.extend_from_slice(&4_u16.to_be_bytes()); // offset to LookupTable
    // LookupTable at offset 4 (8 bytes): type=4, flag=0, subTableCount=1, subtableOffset=8.
    lookup_list.extend_from_slice(&4_u16.to_be_bytes());
    lookup_list.extend_from_slice(&0_u16.to_be_bytes());
    lookup_list.extend_from_slice(&1_u16.to_be_bytes());
    lookup_list.extend_from_slice(&8_u16.to_be_bytes());
    lookup_list.extend_from_slice(&subtable);

    let script_off = 10_u16;
    let feature_off = script_off.saturating_add(u16::try_from(script_list.len()).unwrap_or(0));
    let lookup_off = feature_off.saturating_add(u16::try_from(feature_list.len()).unwrap_or(0));

    let mut out = Vec::with_capacity(usize::from(lookup_off).saturating_add(lookup_list.len()));
    out.extend_from_slice(&0x0001_0000_u32.to_be_bytes()); // version 1.0
    out.extend_from_slice(&script_off.to_be_bytes());
    out.extend_from_slice(&feature_off.to_be_bytes());
    out.extend_from_slice(&lookup_off.to_be_bytes());
    out.extend_from_slice(&script_list);
    out.extend_from_slice(&feature_list);
    out.extend_from_slice(&lookup_list);
    out
}
