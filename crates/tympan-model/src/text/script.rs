//! Unicode script names for T001 missing-glyph diagnostics.
//!
//! Common, Inherited and Unknown characters (punctuation, digits, arrows, geometric symbols,
//! emoji and combining marks) return `None` so T001 omits a script suffix for them.

/// The Unicode script name of `c`, or `None` for Common, Inherited and Unknown characters.
#[must_use]
pub fn script_name(c: char) -> Option<&'static str> {
    let cp = u32::from(c);
    let name = match cp {
        // Latin
        0x0041..=0x005A
        | 0x0061..=0x007A
        | 0x00AA
        | 0x00BA
        | 0x00C0..=0x00D6
        | 0x00D8..=0x00F6
        | 0x00F8..=0x02B8
        | 0x02E0..=0x02E4
        | 0x1D00..=0x1D25
        | 0x1D2C..=0x1D5C
        | 0x1D62..=0x1D65
        | 0x1D6B..=0x1D77
        | 0x1D79..=0x1DBE
        | 0x1E00..=0x1EFF
        | 0x2071
        | 0x207F
        | 0x2090..=0x209C
        | 0x212A..=0x212B
        | 0x2132
        | 0x214E
        | 0x2160..=0x2188
        | 0x2C60..=0x2C7F
        | 0xA722..=0xA787
        | 0xA78B..=0xA7CA
        | 0xA7D0..=0xA7DC
        | 0xA7F2..=0xA7FF
        | 0xAB30..=0xAB5A
        | 0xAB5C..=0xAB64
        | 0xAB66..=0xAB69
        | 0xFB00..=0xFB06
        | 0xFF21..=0xFF3A
        | 0xFF41..=0xFF5A
        | 0x1DF00..=0x1DFFF => "Latin",

        // Greek (U+0374, U+037E, U+0385, U+0387 are Common; U+03E2..=U+03EF are Coptic)
        0x0370..=0x0373
        | 0x0375..=0x0377
        | 0x037A..=0x037D
        | 0x037F
        | 0x0384
        | 0x0386
        | 0x0388..=0x038A
        | 0x038C
        | 0x038E..=0x03A1
        | 0x03A3..=0x03E1
        | 0x03F0..=0x03FF
        | 0x1D26..=0x1D2A
        | 0x1D5D..=0x1D61
        | 0x1D66..=0x1D6A
        | 0x1DBF
        | 0x1F00..=0x1FFF
        | 0x2126
        | 0xAB65
        | 0x10140..=0x1018E
        | 0x101A0
        | 0x1D200..=0x1D245 => "Greek",

        // Coptic
        0x03E2..=0x03EF | 0x2C80..=0x2CFF => "Coptic",

        // Cyrillic (U+0485..=U+0486 are Inherited)
        0x0400..=0x0484
        | 0x0487..=0x052F
        | 0x1C80..=0x1C8A
        | 0x1D2B
        | 0x1D78
        | 0x2DE0..=0x2DFF
        | 0xA640..=0xA69F
        | 0xFE2E..=0xFE2F
        | 0x1E030..=0x1E08F => "Cyrillic",

        // Armenian (U+0589 is Common)
        0x0531..=0x0588 | 0x058A | 0x058D..=0x058F | 0xFB13..=0xFB17 => "Armenian",

        // Hebrew
        0x0591..=0x05F4
        | 0xFB1D..=0xFB36
        | 0xFB38..=0xFB3C
        | 0xFB3E
        | 0xFB40..=0xFB41
        | 0xFB43..=0xFB44
        | 0xFB46..=0xFB4F => "Hebrew",

        // Arabic (U+060C, U+061B, U+061F, U+0640 are Common; U+064B..=U+0655, U+0670 Inherited)
        0x0600..=0x0604
        | 0x0606..=0x060B
        | 0x060D..=0x061A
        | 0x061C..=0x061E
        | 0x0620..=0x063F
        | 0x0641..=0x064A
        | 0x0656..=0x066F
        | 0x0671..=0x06DC
        | 0x06DE..=0x06FF
        | 0x0750..=0x077F
        | 0x0870..=0x08E1
        | 0x08E3..=0x08FF
        | 0xFB50..=0xFD3D
        | 0xFD40..=0xFDCF
        | 0xFDF0..=0xFDFF
        | 0xFE70..=0xFE74
        | 0xFE76..=0xFEFC
        | 0x10E60..=0x10E7E
        | 0x10EC2..=0x10EFF
        | 0x1EE00..=0x1EEFF => "Arabic",

        // Syriac and Thaana
        0x0700..=0x074F | 0x0860..=0x086A => "Syriac",
        0x0780..=0x07B1 => "Thaana",

        // Indic scripts (U+0951..=U+0954 are Inherited; U+0964..=U+0965 are Common)
        0x0900..=0x0950
        | 0x0955..=0x0963
        | 0x0966..=0x097F
        | 0xA8E0..=0xA8FF
        | 0x11B00..=0x11B09 => "Devanagari",
        0x0980..=0x09FE => "Bengali",
        0x0A01..=0x0A76 => "Gurmukhi",
        0x0A81..=0x0AFF => "Gujarati",
        0x0B01..=0x0B77 => "Oriya",
        0x0B82..=0x0BFA | 0x11FC0..=0x11FFF => "Tamil",
        0x0C00..=0x0C7F => "Telugu",
        0x0C80..=0x0CF3 => "Kannada",
        0x0D00..=0x0D7F => "Malayalam",
        0x0D81..=0x0DF4 | 0x111E1..=0x111F4 => "Sinhala",

        // Southeast Asian and Tibetan (U+0E3F Thai Baht is Common)
        0x0E01..=0x0E3A | 0x0E40..=0x0E5B => "Thai",
        0x0E81..=0x0EDF => "Lao",
        0x0F00..=0x0FDA => "Tibetan",
        0x1000..=0x109F | 0xA9E0..=0xA9FE | 0xAA60..=0xAA7F | 0x116D0..=0x116E3 => "Myanmar",
        0x1780..=0x17F9 | 0x19E0..=0x19FF => "Khmer",

        // Georgian (U+10FB is Common), Ethiopic, Cherokee, Mongolian
        0x10A0..=0x10FA | 0x10FC..=0x10FF | 0x1C90..=0x1CBF | 0x2D00..=0x2D2D => "Georgian",
        0x1200..=0x1399 | 0x2D80..=0x2DDE | 0xAB01..=0xAB2E | 0x1E7E0..=0x1E7FE => "Ethiopic",
        0x13A0..=0x13FD | 0xAB70..=0xABBF => "Cherokee",
        0x1800..=0x1801 | 0x1804 | 0x1806..=0x18AA | 0x11660..=0x1166C => "Mongolian",

        // Braille
        0x2800..=0x28FF => "Braille",

        // Hiragana (U+3099..=U+309A are Inherited; U+309B..=U+309C are Common)
        0x3041..=0x3096
        | 0x309D..=0x309F
        | 0x1B001..=0x1B11F
        | 0x1B132
        | 0x1B150..=0x1B152
        | 0x1F200 => "Hiragana",

        // Katakana (U+30A0, U+30FB..=U+30FC, U+FF70 are Common)
        0x30A1..=0x30FA
        | 0x30FD..=0x30FF
        | 0x31F0..=0x31FF
        | 0x32D0..=0x32FE
        | 0x3300..=0x3357
        | 0xFF66..=0xFF6F
        | 0xFF71..=0xFF9D
        | 0x1AFF0..=0x1B000
        | 0x1B120..=0x1B122
        | 0x1B155
        | 0x1B164..=0x1B167 => "Katakana",

        // Bopomofo
        0x3105..=0x312F | 0x31A0..=0x31BF => "Bopomofo",

        // Hangul
        0x1100..=0x11FF
        | 0x302E..=0x302F
        | 0x3131..=0x318E
        | 0x3200..=0x321E
        | 0x3260..=0x327E
        | 0xA960..=0xA97C
        | 0xAC00..=0xD7A3
        | 0xD7B0..=0xD7FB
        | 0xFFA0..=0xFFDC => "Hangul",

        // Han (CJK ideographs and radicals)
        0x2E80..=0x2EFF
        | 0x2F00..=0x2FD5
        | 0x3005
        | 0x3007
        | 0x3021..=0x3029
        | 0x3038..=0x303B
        | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF
        | 0xF900..=0xFAFF
        | 0x20000..=0x2A6DF
        | 0x2A700..=0x2B73F
        | 0x2B740..=0x2B81F
        | 0x2B820..=0x2CEAF
        | 0x2CEB0..=0x2EBEF
        | 0x2EBF0..=0x2EE5F
        | 0x2F800..=0x2FA1F
        | 0x30000..=0x3134F
        | 0x31350..=0x323AF => "Han",

        _ => return None,
    };
    Some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_scripts_are_named_accurately() {
        for (ch, expected) in [
            ('A', Some("Latin")),
            ('ə', Some("Latin")),
            ('Ω', Some("Greek")),
            ('\u{2126}', Some("Greek")),
            ('α', Some("Greek")),
            ('С', Some("Cyrillic")),
            ('д', Some("Cyrillic")),
            ('ש', Some("Hebrew")),
            ('ع', Some("Arabic")),
            ('中', Some("Han")),
            ('日', Some("Han")),
            ('あ', Some("Hiragana")),
            ('ア', Some("Katakana")),
            ('한', Some("Hangul")),
            ('न', Some("Devanagari")),
            ('ก', Some("Thai")),
            ('Ա', Some("Armenian")),
            ('ა', Some("Georgian")),
            ('ব', Some("Bengali")),
            ('த', Some("Tamil")),
        ] {
            assert_eq!(script_name(ch), expected, "{ch:?}");
        }
    }

    #[test]
    fn symbols_punctuation_and_combining_marks_have_no_script() {
        for ch in [
            '✓', '☃', '→', '±', '😀', ' ', '5', '.', '—', '\u{0301}', '\u{1AB0}', '\u{0E3F}',
            '\u{037E}',
        ] {
            assert_eq!(script_name(ch), None, "{ch:?}");
        }
    }
}
