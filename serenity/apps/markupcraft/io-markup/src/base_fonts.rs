//! `base-fonts.js` of 0.16.0: what a PDF font's codes mean, how wide they are, and which letters it can print.
//! ISO 32000 §9.6 (simple fonts, encodings, Annex D), §9.7 (Type0 / CID fonts) and §9.10.3 (ToUnicode CMaps).
//!
//! `font_info(doc, dict)` (dict = the `/Font` resource dictionary) gives the base name, subtype, subset and two-byte
//! flags, `codes(bytes)`, `text(bytes)`, `width(code)` (1/1000 em), `have()` (letters this font can print for sure),
//! `encode(str)` → `{bytes, missing, runs}`, and `problem` (`"cmap"` for a predefined CJK CMap, `"metrics"` for a
//! standard-14 font with no `/Widths` we cannot measure). `have` is conservative on purpose: for an embedded subset
//! font only the codes its ToUnicode lists (or that `seen()` saw used on a page) count, because a subset font has no
//! glyph for any other letter. A letter not in `have` is "missing": the caller falls back to a standard font and says
//! so, never prints a blank.
//!
//! Ported for MRK-001 because `read_page` lays out text runs with it (the whole `fontInfo` API: the content tool's
//! text editing reads `have`/`encode`/`seen`). `glyph_unicode` and `parse_to_unicode` were already ported for the
//! text reader in [`crate::text`] (private there); the richer Annex D name table and `type1Encoding` are here.
//! Spec gap: a font program's own built-in encoding is read with a byte scan of `dup N /Name put` (no regex crate in
//! this crate); `MacRomanEncoding` uses the WHATWG table (as the browser's TextDecoder does).

use crate::base_lex::{Kind, Token, next_token};
use crate::libdoc::{LibDoc, decode_stream};
use crate::obj::{Dict, Obj};
use cc_markup::font::char_advance;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::LazyLock;

/// WinAnsiEncoding glyph names, codes 32–255 (Annex D); `-` where Windows-1252 has no name.
const WIN_NAMES: [&str; 224] = [
    "space",
    "exclam",
    "quotedbl",
    "numbersign",
    "dollar",
    "percent",
    "ampersand",
    "quotesingle",
    "parenleft",
    "parenright",
    "asterisk",
    "plus",
    "comma",
    "hyphen",
    "period",
    "slash",
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "colon",
    "semicolon",
    "less",
    "equal",
    "greater",
    "question",
    "at",
    "A",
    "B",
    "C",
    "D",
    "E",
    "F",
    "G",
    "H",
    "I",
    "J",
    "K",
    "L",
    "M",
    "N",
    "O",
    "P",
    "Q",
    "R",
    "S",
    "T",
    "U",
    "V",
    "W",
    "X",
    "Y",
    "Z",
    "bracketleft",
    "backslash",
    "bracketright",
    "asciicircum",
    "underscore",
    "grave",
    "a",
    "b",
    "c",
    "d",
    "e",
    "f",
    "g",
    "h",
    "i",
    "j",
    "k",
    "l",
    "m",
    "n",
    "o",
    "p",
    "q",
    "r",
    "s",
    "t",
    "u",
    "v",
    "w",
    "x",
    "y",
    "z",
    "braceleft",
    "bar",
    "braceright",
    "asciitilde",
    "-",
    "Euro",
    "-",
    "quotesinglbase",
    "florin",
    "quotedblbase",
    "ellipsis",
    "dagger",
    "daggerdbl",
    "circumflex",
    "perthousand",
    "Scaron",
    "guilsinglleft",
    "OE",
    "-",
    "Zcaron",
    "-",
    "-",
    "quoteleft",
    "quoteright",
    "quotedblleft",
    "quotedblright",
    "bullet",
    "endash",
    "emdash",
    "tilde",
    "trademark",
    "scaron",
    "guilsinglright",
    "oe",
    "-",
    "zcaron",
    "Ydieresis",
    "space",
    "exclamdown",
    "cent",
    "sterling",
    "currency",
    "yen",
    "brokenbar",
    "section",
    "dieresis",
    "copyright",
    "ordfeminine",
    "guillemotleft",
    "logicalnot",
    "hyphen",
    "registered",
    "macron",
    "degree",
    "plusminus",
    "twosuperior",
    "threesuperior",
    "acute",
    "mu",
    "paragraph",
    "periodcentered",
    "cedilla",
    "onesuperior",
    "ordmasculine",
    "guillemotright",
    "onequarter",
    "onehalf",
    "threequarters",
    "questiondown",
    "Agrave",
    "Aacute",
    "Acircumflex",
    "Atilde",
    "Adieresis",
    "Aring",
    "AE",
    "Ccedilla",
    "Egrave",
    "Eacute",
    "Ecircumflex",
    "Edieresis",
    "Igrave",
    "Iacute",
    "Icircumflex",
    "Idieresis",
    "Eth",
    "Ntilde",
    "Ograve",
    "Oacute",
    "Ocircumflex",
    "Otilde",
    "Odieresis",
    "multiply",
    "Oslash",
    "Ugrave",
    "Uacute",
    "Ucircumflex",
    "Udieresis",
    "Yacute",
    "Thorn",
    "germandbls",
    "agrave",
    "aacute",
    "acircumflex",
    "atilde",
    "adieresis",
    "aring",
    "ae",
    "ccedilla",
    "egrave",
    "eacute",
    "ecircumflex",
    "edieresis",
    "igrave",
    "iacute",
    "icircumflex",
    "idieresis",
    "eth",
    "ntilde",
    "ograve",
    "oacute",
    "ocircumflex",
    "otilde",
    "odieresis",
    "divide",
    "oslash",
    "ugrave",
    "uacute",
    "ucircumflex",
    "udieresis",
    "yacute",
    "thorn",
    "ydieresis",
];

/// Windows-1252's decode of one byte (WHATWG: undefined C1 bytes map to themselves).
fn cp1252_char(b: u8) -> char {
    const HIGH: [u32; 32] = [
        0x20AC, 0x0081, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0x008D, 0x017D, 0x008F,
        0x0090, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x009D, 0x017E, 0x0178,
    ];
    match b {
        0x80..=0x9F => {
            let i = usize::from(b - 0x80);
            HIGH.get(i).and_then(|u| char::from_u32(*u)).unwrap_or(char::from(b))
        }
        _ => char::from(b),
    }
}

/// glyph name → Unicode text
static NAME_UNI: LazyLock<HashMap<&'static str, String>> = LazyLock::new(|| {
    let mut m: HashMap<&'static str, String> = HashMap::new();
    for (k, nm) in WIN_NAMES.iter().enumerate() {
        if *nm != "-" && !m.contains_key(nm) {
            let b = u8::try_from(k + 32).unwrap_or(0);
            m.insert(nm, cp1252_char(b).to_string());
        }
    }
    let extras: [(&str, &str); 35] = [
        ("fi", "ﬁ"),
        ("fl", "ﬂ"),
        ("ff", "ﬀ"),
        ("ffi", "ﬃ"),
        ("ffl", "ﬄ"),
        ("dotlessi", "ı"),
        ("minus", "−"),
        ("fraction", "⁄"),
        ("Lslash", "Ł"),
        ("lslash", "ł"),
        ("breve", "˘"),
        ("dotaccent", "˙"),
        ("ring", "˚"),
        ("ogonek", "˛"),
        ("caron", "ˇ"),
        ("hungarumlaut", "˝"),
        ("quotesingle", "'"),
        ("nbspace", "\u{a0}"),
        ("sfthyphen", "\u{ad}"),
        ("middot", "·"),
        ("Omega", "Ω"),
        ("mu", "µ"),
        ("pi", "π"),
        ("Delta", "∆"),
        ("approxequal", "≈"),
        ("notequal", "≠"),
        ("lessequal", "≤"),
        ("greaterequal", "≥"),
        ("infinity", "∞"),
        ("radical", "√"),
        ("summation", "∑"),
        ("product", "∏"),
        ("integral", "∫"),
        ("partialdiff", "∂"),
        ("lozenge", "◊"),
    ];
    for (nm, u) in extras {
        m.insert(nm, u.to_string());
    }
    m
});

/// A glyph name → its Unicode text (Annex D names, `uniXXXX`, `uXXXX[XX]`), or `None`.
pub fn glyph_unicode(name: &str) -> Option<String> {
    if let Some(u) = NAME_UNI.get(name) {
        return Some(u.clone());
    }
    let base = name.split('.').next().unwrap_or(name);
    if base != name {
        if let Some(u) = NAME_UNI.get(base) {
            return Some(u.clone());
        }
    }
    if let Some(hex) = base.strip_prefix("uni") {
        if !hex.is_empty() && hex.len() % 4 == 0 && hex.bytes().all(|c| c.is_ascii_digit() || (b'A'..=b'F').contains(&c)) {
            let mut s = String::new();
            let mut i = 0usize;
            while i + 4 <= hex.len() {
                if let Some(h) = hex.get(i..i + 4) {
                    if let Ok(n) = u32::from_str_radix(h, 16) {
                        if let Some(ch) = char::from_u32(n) {
                            s.push(ch);
                        }
                    }
                }
                i += 4;
            }
            return Some(s);
        }
    }
    if let Some(hex) = base.strip_prefix('u') {
        if (4..=6).contains(&hex.len()) && hex.bytes().all(|c| c.is_ascii_digit() || (b'A'..=b'F').contains(&c)) {
            if let Ok(cp) = u32::from_str_radix(hex, 16) {
                if cp <= 0x10ffff {
                    if let Some(ch) = char::from_u32(cp) {
                        return Some(ch.to_string());
                    }
                }
            }
        }
    }
    None
}

/// StandardEncoding's upper half (Annex D).
const STD_UPPER: [(u16, &str); 54] = [
    (0xa1, "exclamdown"),
    (0xa2, "cent"),
    (0xa3, "sterling"),
    (0xa4, "fraction"),
    (0xa5, "yen"),
    (0xa6, "florin"),
    (0xa7, "section"),
    (0xa8, "currency"),
    (0xa9, "quotesingle"),
    (0xaa, "quotedblleft"),
    (0xab, "guillemotleft"),
    (0xac, "guilsinglleft"),
    (0xad, "guilsinglright"),
    (0xae, "fi"),
    (0xaf, "fl"),
    (0xb1, "endash"),
    (0xb2, "dagger"),
    (0xb3, "daggerdbl"),
    (0xb4, "periodcentered"),
    (0xb6, "paragraph"),
    (0xb7, "bullet"),
    (0xb8, "quotesinglbase"),
    (0xb9, "quotedblbase"),
    (0xba, "quotedblright"),
    (0xbb, "guillemotright"),
    (0xbc, "ellipsis"),
    (0xbd, "perthousand"),
    (0xbf, "questiondown"),
    (0xc1, "grave"),
    (0xc2, "acute"),
    (0xc3, "circumflex"),
    (0xc4, "tilde"),
    (0xc5, "macron"),
    (0xc6, "breve"),
    (0xc7, "dotaccent"),
    (0xc8, "dieresis"),
    (0xca, "ring"),
    (0xcb, "cedilla"),
    (0xcd, "hungarumlaut"),
    (0xce, "ogonek"),
    (0xcf, "caron"),
    (0xd0, "emdash"),
    (0xe1, "AE"),
    (0xe3, "ordfeminine"),
    (0xe8, "Lslash"),
    (0xe9, "Oslash"),
    (0xea, "OE"),
    (0xeb, "ordmasculine"),
    (0xf1, "ae"),
    (0xf5, "dotlessi"),
    (0xf8, "lslash"),
    (0xf9, "oslash"),
    (0xfa, "oe"),
    (0xfb, "germandbls"),
];

/// WHATWG macintosh decoding of 0x80..0xFF.
const MAC_UPPER: [char; 128] = [
    'Ä', 'Å', 'Ç', 'É', 'Ñ', 'Ö', 'Ü', 'á', 'à', 'â', 'ä', 'ã', 'å', 'ç', 'é', 'è', 'ê', 'ë', 'í', 'ì', 'î', 'ï', 'ñ', 'ó', 'ò', 'ô', 'ö',
    'õ', 'ú', 'ù', 'û', 'ü', '†', '°', '¢', '£', '§', '•', '¶', 'ß', '®', '©', '™', '´', '¨', '≠', 'Æ', 'Ø', '∞', '±', '≤', '≥', '¥', 'µ',
    '∂', '∑', '∏', 'π', '∫', 'ª', 'º', 'Ω', 'æ', 'ø', '¿', '¡', '¬', '√', 'ƒ', '≈', '∆', '«', '»', '…', '\u{a0}', 'À', 'Ã', 'Õ', 'Œ', 'œ',
    '–', '—', '“', '”', '‘', '’', '÷', '◊', 'ÿ', 'Ÿ', '⁄', '€', '‹', '›', 'ﬁ', 'ﬂ', '‡', '·', '‚', '„', '‰', 'Â', 'Ê', 'Á', 'Ë', 'È', 'Í',
    'Î', 'Ï', 'Ì', 'Ó', 'Ô', '\u{f8ff}', 'Ò', 'Ú', 'Û', 'Ù', 'ı', 'ˆ', '˜', '¯', '˘', '˙', '˚', '¸', '˝', '˛', 'ˇ',
];

fn mac_roman_char(c: u8) -> char {
    if c < 128 { char::from(c) } else { MAC_UPPER.get(usize::from(c - 128)).copied().unwrap_or(char::from(c)) }
}

fn base_encoding(name: &str) -> Vec<Option<String>> {
    let mut names: Vec<Option<String>> = vec![None; 256];
    if name == "none" {
        return names;
    }
    if name == "WinAnsiEncoding" {
        for (k, nm) in WIN_NAMES.iter().enumerate() {
            if *nm != "-" {
                if let Some(slot) = names.get_mut(k + 32) {
                    *slot = Some((*nm).to_string());
                }
            }
        }
        return names;
    }
    if name == "MacRomanEncoding" {
        // the reverse of NAME_UNI (JS `new Map([...NAME_UNI].map(([nm, u]) => [u, nm]))`: later names win)
        let mut rev: HashMap<String, &'static str> = HashMap::new();
        for (nm, u) in NAME_UNI.iter() {
            rev.insert(u.clone(), *nm);
        }
        for c in 32usize..256 {
            let Ok(b) = u8::try_from(c) else { continue };
            let u = mac_roman_char(b).to_string();
            if let Some(slot) = names.get_mut(c) {
                *slot = rev.get(&u).map(|s| (*s).to_string());
            }
        }
        if let Some(slot) = names.get_mut(32) {
            *slot = Some("space".into());
        }
        return names;
    }
    // StandardEncoding (also the default for a non-symbolic Type 1 with no encoding).
    for c in 32usize..127 {
        if let (Some(slot), Some(nm)) = (names.get_mut(c), WIN_NAMES.get(c - 32)) {
            if *nm != "-" {
                *slot = Some((*nm).to_string());
            }
        }
    }
    if let Some(slot) = names.get_mut(0x27) {
        *slot = Some("quoteright".into());
    }
    if let Some(slot) = names.get_mut(0x60) {
        *slot = Some("quoteleft".into());
    }
    for (c, nm) in STD_UPPER {
        if let Some(slot) = names.get_mut(usize::from(c)) {
            *slot = Some(nm.to_string());
        }
    }
    names
}

/// "bytes → string" of UTF-16BE (a ToUnicode destination).
fn utf16(bytes: &[u8]) -> String {
    let mut units: Vec<u16> = Vec::new();
    let mut i = 0usize;
    while i + 1 < bytes.len() {
        let hi = u16::from(*bytes.get(i).unwrap_or(&0));
        let lo = u16::from(*bytes.get(i + 1).unwrap_or(&0));
        units.push((hi << 8) | lo);
        i += 2;
    }
    String::from_utf16_lossy(&units)
}

fn code_of(bytes: &[u8]) -> u32 {
    let mut v: f64 = 0.0;
    for x in bytes {
        v = v * 256.0 + f64::from(*x);
    }
    if v.is_finite() && v >= 0.0 { u32::try_from(cc_markup::js::f2u(v)).unwrap_or(u32::MAX) } else { 0 }
}

/// A ToUnicode CMap → `{map: Map(code → text), lens: Set(byte lengths)}`.
#[derive(Debug, Clone, Default)]
pub struct ToUnicode {
    pub map: Vec<(u32, String)>,
    pub lens: Vec<usize>,
}

impl ToUnicode {
    pub fn get(&self, code: u32) -> Option<&str> {
        self.map.iter().find(|(c, _)| *c == code).map(|(_, s)| s.as_str())
    }
    fn set(&mut self, code: u32, text: String) {
        if let Some(slot) = self.map.iter_mut().find(|(c, _)| *c == code) {
            slot.1 = text;
        } else {
            self.map.push((code, text));
        }
    }
    fn add_len(&mut self, n: usize) {
        if !self.lens.contains(&n) {
            self.lens.push(n);
        }
    }
}

/// `parseToUnicode(b)`.
pub fn parse_to_unicode(b: &[u8]) -> ToUnicode {
    let mut map = ToUnicode::default();
    let mut toks: Vec<Token> = Vec::new();
    let mut i = 0usize;
    while let Some(tk) = next_token(b, i, b.len()) {
        i = tk.e;
        toks.push(tk);
    }
    let is_hex = |t: Option<&Token>| t.is_some_and(Token::is_hex);
    let mut k = 0usize;
    while k < toks.len() {
        let tk = toks.get(k).cloned().unwrap_or(Token { kind: Kind::Null, s: 0, e: 0, open: false });
        if !matches!(tk.kind, Kind::Op(_)) {
            k += 1;
            continue;
        }
        let v = tk.as_op().unwrap_or("");
        if v == "begincodespacerange" {
            k += 1;
            while k + 1 < toks.len() && is_hex(toks.get(k)) {
                if let Some(t) = toks.get(k) {
                    if let Some(bytes) = t.string_bytes() {
                        map.add_len(bytes.len());
                    }
                }
                k += 2;
            }
            k = k.saturating_sub(1);
        } else if v == "beginbfchar" {
            k += 1;
            while k + 1 < toks.len() && is_hex(toks.get(k)) {
                let lo = toks.get(k).map(|t| code_of(t.string_bytes().unwrap_or(&[]))).unwrap_or(0);
                let text = match toks.get(k + 1) {
                    Some(t) if t.is_hex() => utf16(t.string_bytes().unwrap_or(&[])),
                    _ => String::new(),
                };
                if let Some(t) = toks.get(k) {
                    if let Some(bytes) = t.string_bytes() {
                        map.add_len(bytes.len());
                    }
                }
                map.set(lo, text);
                k += 2;
            }
            k = k.saturating_sub(1);
        } else if v == "beginbfrange" {
            k += 1;
            while k + 2 < toks.len() && is_hex(toks.get(k)) {
                let lo = toks.get(k).map(|t| code_of(t.string_bytes().unwrap_or(&[]))).unwrap_or(0);
                let hi = toks.get(k + 1).map(|t| code_of(t.string_bytes().unwrap_or(&[]))).unwrap_or(0);
                if let Some(t) = toks.get(k) {
                    if let Some(bytes) = t.string_bytes() {
                        map.add_len(bytes.len());
                    }
                }
                if hi.saturating_sub(lo) > 65535 {
                    k += 3;
                    continue;
                }
                let third = toks.get(k + 2);
                if third.is_some_and(Token::is_hex) {
                    let d = third.and_then(Token::string_bytes).unwrap_or(&[]).to_vec();
                    let mut c = lo;
                    while c <= hi {
                        let mut dd = d.clone();
                        let delta = c - lo;
                        let last_i = dd.len().wrapping_sub(1);
                        if let Some(last) = dd.get_mut(last_i) {
                            *last = last.wrapping_add(u8::try_from(delta & 255).unwrap_or(0));
                        }
                        map.set(c, utf16(&dd));
                        if c == u32::MAX {
                            break;
                        }
                        c += 1;
                    }
                    k += 3;
                } else if third.is_some_and(|t| matches!(t.kind, Kind::LBracket)) {
                    let mut c = lo;
                    let mut j = k + 3;
                    while j < toks.len() && !toks.get(j).is_some_and(|t| matches!(t.kind, Kind::RBracket)) {
                        if let Some(t) = toks.get(j) {
                            if t.is_hex() {
                                map.set(c, utf16(t.string_bytes().unwrap_or(&[])));
                                c = c.saturating_add(1);
                            }
                        }
                        j += 1;
                    }
                    k = j + 1;
                } else {
                    k += 3;
                }
            }
            k = k.saturating_sub(1);
        }
        k += 1;
    }
    map
}

fn latin1(b: &[u8]) -> String {
    b.iter().map(|c| char::from(*c)).collect()
}

/// `/Encoding\s+StandardEncoding\s+def/` in the cleartext head.
fn has_std_encoding_def(head: &str) -> bool {
    let bytes = head.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes.get(i) == Some(&b'/') {
            let rest = head.get(i..).unwrap_or("");
            if rest.starts_with("/Encoding") {
                let mut j = i + "/Encoding".len();
                let ws_at = |b: &[u8], j: usize| b.get(j).is_some_and(|c| c.is_ascii_whitespace());
                if ws_at(bytes, j) {
                    while ws_at(bytes, j) {
                        j += 1;
                    }
                    if head.get(j..).unwrap_or("").starts_with("StandardEncoding") {
                        j += "StandardEncoding".len();
                        if ws_at(bytes, j) {
                            while ws_at(bytes, j) {
                                j += 1;
                            }
                            if head.get(j..).unwrap_or("").starts_with("def") {
                                return true;
                            }
                        }
                    }
                }
            }
        }
        i += 1;
    }
    false
}

/// Type 1 font program (cleartext part) → its own encoding: code → glyph name, or `None` when StandardEncoding.
pub fn type1_encoding(b: &[u8]) -> Option<Vec<Option<String>>> {
    let head_bytes = b.get(..b.len().min(65536)).unwrap_or(b);
    let head = latin1(head_bytes);
    if has_std_encoding_def(&head) {
        return None;
    }
    let mut out: Vec<Option<String>> = vec![None; 256];
    let mut any = false;
    let bytes = head.as_bytes();
    let mut i = 0usize;
    while i + 3 <= bytes.len() {
        if head.get(i..).unwrap_or("").starts_with("dup") {
            {
                let mut j = i + 3;
                let mut ok = bytes.get(j).is_some_and(|c| c.is_ascii_whitespace());
                while bytes.get(j).is_some_and(|c| c.is_ascii_whitespace()) {
                    j += 1;
                }
                let digits_start = j;
                while bytes.get(j).is_some_and(|c| c.is_ascii_digit()) {
                    j += 1;
                }
                let digits = head.get(digits_start..j).unwrap_or("");
                ok = ok && !digits.is_empty();
                while bytes.get(j).is_some_and(|c| c.is_ascii_whitespace()) {
                    j += 1;
                }
                if ok && bytes.get(j) == Some(&b'/') {
                    j += 1;
                    let name_start = j;
                    while let Some(c) = bytes.get(j) {
                        if c.is_ascii_whitespace() || matches!(c, b'/' | b'[' | b']' | b'{' | b'}' | b'(' | b')' | b'<' | b'>') {
                            break;
                        }
                        j += 1;
                    }
                    let name = head.get(name_start..j).unwrap_or("");
                    while bytes.get(j).is_some_and(|c| c.is_ascii_whitespace()) {
                        j += 1;
                    }
                    if !name.is_empty() && head.get(j..).unwrap_or("").starts_with("put") {
                        if let Ok(c) = digits.parse::<usize>() {
                            if c < 256 {
                                if let Some(slot) = out.get_mut(c) {
                                    *slot = Some(name.to_string());
                                    any = true;
                                }
                            }
                        }
                        i = j + 3;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    if any { Some(out) } else { None }
}

fn is_std14(base: &str) -> bool {
    matches!(
        base,
        "Times-Roman"
            | "Times-Bold"
            | "Times-Italic"
            | "Times-BoldItalic"
            | "Helvetica"
            | "Helvetica-Bold"
            | "Helvetica-Oblique"
            | "Helvetica-BoldOblique"
            | "Courier"
            | "Courier-Bold"
            | "Courier-Oblique"
            | "Courier-BoldOblique"
            | "Symbol"
            | "ZapfDingbats"
    )
}

/// A font's name without its six-letter subset tag (`ABCDEF+Name`).
fn strip_subset(base: &str) -> &str {
    let b = base.as_bytes();
    if b.len() > 7 && b.get(..6).is_some_and(|p| p.iter().all(u8::is_ascii_uppercase)) && b.get(6) == Some(&b'+') {
        base.get(7..).unwrap_or(base)
    } else {
        base
    }
}

fn is_subset(base: &str) -> bool {
    let b = base.as_bytes();
    b.len() >= 7 && b.get(..6).is_some_and(|p| p.iter().all(u8::is_ascii_uppercase)) && b.get(6) == Some(&b'+')
}

/// What one text run's font can do (the JS `fontInfo` object).
#[derive(Debug)]
pub struct FontInfo {
    pub base: String,
    pub subtype: String,
    pub subset: bool,
    pub two_byte: bool,
    /// `"cmap"` | `"metrics"` | `None`
    pub problem: Option<String>,
    /// the resource name (`/F1`) it was asked for under (set by the page reader)
    pub res_name: String,
    to_uni: ToUnicode,
    names: Vec<Option<String>>,
    widths: HashMap<u32, f64>,
    first_char: i64,
    dw: f64,
    missing_width: f64,
    std: bool,
    bold: bool,
    known: RefCell<Vec<u32>>,
}

/// What `encode` returns: the font's bytes, the letters it lacks, and runs for a fallback font.
#[derive(Debug, Clone, PartialEq)]
pub struct Encoded {
    pub bytes: Vec<u8>,
    pub missing: Vec<char>,
    pub runs: Vec<EncodeRun>,
}

/// One run of `encode`: text that either stays in the font (`have`) or prints in a fallback font.
#[derive(Debug, Clone, PartialEq)]
pub struct EncodeRun {
    pub text: String,
    pub have: bool,
}

fn get<'a>(doc: &'a LibDoc, d: Option<&'a Dict>, k: &str) -> Option<&'a Obj> {
    let v = d?.get(k)?;
    Some(doc.lookup(v))
}

fn num_of(doc: &LibDoc, o: Option<&Obj>) -> Option<f64> {
    o.map(|v| doc.lookup(v)).and_then(Obj::as_num)
}

fn name_of(doc: &LibDoc, o: Option<&Obj>) -> Option<String> {
    o.map(|v| doc.lookup(v)).and_then(Obj::as_name).map(str::to_string)
}

fn stream_bytes(doc: &LibDoc, o: Option<&Obj>) -> Option<Vec<u8>> {
    let v = doc.lookup(o?);
    match v {
        Obj::Stream(s) => decode_stream(s),
        _ => None,
    }
}

/// `fontInfo(lib, dict)`: everything the page-content code needs to know about one font resource.
pub fn font_info(doc: &LibDoc, dict: &Dict) -> FontInfo {
    let subtype = name_of(doc, get(doc, Some(dict), "Subtype")).unwrap_or_else(|| "?".into());
    let base = name_of(doc, get(doc, Some(dict), "BaseFont")).unwrap_or_default();
    let subset = is_subset(&base);
    let mut info = FontInfo {
        base: base.clone(),
        subtype: subtype.clone(),
        subset,
        two_byte: false,
        problem: None,
        res_name: String::new(),
        to_uni: ToUnicode::default(),
        names: vec![None; 256],
        widths: HashMap::new(),
        first_char: 0,
        dw: 0.0,
        missing_width: 0.0,
        std: false,
        bold: false,
        known: RefCell::new(Vec::new()),
    };
    let tu = stream_bytes(doc, get(doc, Some(dict), "ToUnicode"));
    if let Some(tu) = tu {
        info.to_uni = parse_to_unicode(&tu);
    }
    if subtype == "Type0" {
        let enc = name_of(doc, get(doc, Some(dict), "Encoding"));
        info.two_byte = true;
        if enc.as_deref() != Some("Identity-H") && enc.as_deref() != Some("Identity-V") {
            info.problem = Some("cmap".into());
        }
        let cid = get(doc, Some(dict), "DescendantFonts").and_then(Obj::as_arr).and_then(|a| a.first()).map(|r| doc.lookup(r));
        let cid_dict = cid.and_then(Obj::as_dict);
        info.dw = num_of(doc, get(doc, cid_dict, "DW")).unwrap_or(1000.0);
        let w = get(doc, cid_dict, "W");
        if let Some(Obj::Arr(w)) = w {
            let mut k = 0usize;
            while k < w.len() {
                let first = num_of(doc, w.get(k)).map_or(0i64, super::base_lex::to_i64);
                let next = w.get(k + 1).map(|x| doc.lookup(x));
                if let Some(Obj::Arr(list)) = next {
                    let mut j = 0usize;
                    while j < list.len() {
                        let v = num_of(doc, list.get(j)).unwrap_or(info.dw);
                        if let Ok(code) = u32::try_from(first.saturating_add(i64::try_from(j).unwrap_or(i64::MAX))) {
                            info.widths.insert(code, v);
                        }
                        j += 1;
                    }
                    k += 2;
                } else {
                    let last = next.and_then(Obj::as_num).map_or(0i64, super::base_lex::to_i64);
                    let wd = num_of(doc, w.get(k + 2)).unwrap_or(info.dw);
                    let mut c = first;
                    while c <= last && c.saturating_sub(first) < 65536 {
                        if let Ok(code) = u32::try_from(c) {
                            info.widths.insert(code, wd);
                        }
                        c = c.saturating_add(1);
                    }
                    k += 3;
                }
            }
        }
        let known: Vec<u32> = info.to_uni.map.iter().map(|(c, _)| *c).collect();
        *info.known.borrow_mut() = known;
        return info;
    }
    // simple fonts
    let first_char = num_of(doc, get(doc, Some(dict), "FirstChar"));
    info.first_char = first_char.map_or(0, super::base_lex::to_i64);
    let ws_obj = get(doc, Some(dict), "Widths");
    let ws: Option<&[Obj]> = ws_obj.and_then(Obj::as_arr);
    let desc = get(doc, Some(dict), "FontDescriptor").and_then(Obj::as_dict);
    info.missing_width = num_of(doc, get(doc, desc, "MissingWidth")).unwrap_or(0.0);
    if let Some(ws) = ws {
        for (j, x) in ws.iter().enumerate() {
            let v = num_of(doc, Some(x)).unwrap_or(info.missing_width);
            if let Ok(code) = u32::try_from(info.first_char.saturating_add(i64::try_from(j).unwrap_or(i64::MAX))) {
                info.widths.insert(code, v);
            }
        }
    }
    // encoding: base (dict /BaseEncoding, a name, or the font's own) + /Differences
    let enc_obj = get(doc, Some(dict), "Encoding");
    let ff1 = stream_bytes(doc, get(doc, desc, "FontFile"));
    let builtin = ff1.as_deref().and_then(type1_encoding);
    let flags = num_of(doc, get(doc, desc, "Flags")).unwrap_or(0.0);
    let symbolic = (super::base_lex::to_i64(flags) & 4) != 0;
    let names: Vec<Option<String>> = match enc_obj {
        Some(Obj::Name(n)) => base_encoding(n),
        Some(Obj::Dict(ed)) => {
            let be = name_of(doc, get(doc, Some(ed), "BaseEncoding"));
            let mut names = if let Some(be) = be {
                base_encoding(&be)
            } else if let Some(b) = &builtin {
                b.clone()
            } else {
                base_encoding(if symbolic { "none" } else { "StandardEncoding" })
            };
            if let Some(Obj::Arr(diffs)) = get(doc, Some(ed), "Differences") {
                let mut c: i64 = 0;
                for d in diffs {
                    match doc.lookup(d) {
                        Obj::Num(n) => c = super::base_lex::to_i64(*n),
                        Obj::Name(g) => {
                            if (0..256).contains(&c) {
                                if let Some(slot) = names.get_mut(usize::try_from(c).unwrap_or(0)) {
                                    *slot = Some(g.clone());
                                }
                            }
                            c = c.saturating_add(1);
                        }
                        _ => {}
                    }
                }
            }
            names
        }
        _ => {
            if let Some(b) = &builtin {
                b.clone()
            } else if subtype == "Type3" {
                vec![None; 256]
            } else {
                base_encoding(if symbolic && !is_std14(strip_subset(&base)) { "none" } else { "StandardEncoding" })
            }
        }
    };
    info.names = names;
    // The standard 14 may come without /Widths: Helvetica's own metrics (font.js), Courier is fixed; Times and the
    // symbol fonts are measured as Helvetica (close enough to place a selection box, not to set type).
    let std = ws.is_none() && is_std14(strip_subset(&base));
    // Times, Symbol and ZapfDingbats with no /Widths: we have no letter widths for them (boxes use Helvetica's), so
    // new words could not keep the line's spacing — text edits refuse ('metrics') instead of guessing.
    if std && !(base.starts_with("Helvetica") || base.starts_with("Courier")) {
        info.problem = Some("metrics".into());
    }
    info.std = std;
    info.bold = base.contains("Bold");
    let mut known: Vec<u32> = Vec::new();
    if subtype == "Type3" {
        // drawn glyphs: text edits refuse
    } else if !subset {
        let std14 = is_std14(&base);
        for c in 0..256u32 {
            let has_name = info.names.get(usize::try_from(c).unwrap_or(0)).is_some_and(|n| n.is_some());
            if has_name && (ws.is_none() || info.widths.get(&c).is_some_and(|w| *w > 0.0) || std14) {
                known.push(c);
            }
        }
    } else {
        for (c, _) in &info.to_uni.map {
            if !known.contains(c) {
                known.push(*c);
            }
        }
    }
    *info.known.borrow_mut() = known;
    info
}

impl FontInfo {
    /// The glyph name (simple fonts) for a code.
    fn name_of(&self, code: u32) -> Option<&str> {
        usize::try_from(code).ok().and_then(|i| self.names.get(i)).and_then(|n| n.as_deref())
    }
    /// The Unicode text of a code.
    pub fn unicode(&self, code: u32) -> Option<String> {
        if let Some(u) = self.to_uni.get(code) {
            return Some(u.to_string());
        }
        if self.two_byte {
            return None;
        }
        self.name_of(code).and_then(glyph_unicode)
    }
    /// The codes of a byte string.
    pub fn codes(&self, bytes: &[u8]) -> Vec<u32> {
        if self.two_byte {
            let mut out = Vec::new();
            let mut i = 0usize;
            while i + 1 < bytes.len() {
                let hi = u32::from(*bytes.get(i).unwrap_or(&0));
                let lo = u32::from(*bytes.get(i + 1).unwrap_or(&0));
                out.push((hi << 8) | lo);
                i += 2;
            }
            out
        } else {
            bytes.iter().map(|b| u32::from(*b)).collect()
        }
    }
    /// A code's width in 1/1000 em.
    pub fn width(&self, code: u32) -> f64 {
        if let Some(w) = self.widths.get(&code) {
            return *w;
        }
        if self.two_byte {
            return self.dw;
        }
        if self.std {
            if self.base.starts_with("Courier") {
                return 600.0;
            }
            if let Some(u) = self.unicode(code) {
                if let Some(ch) = u.chars().next() {
                    if u.chars().count() == 1 {
                        return char_advance(ch, self.bold);
                    }
                }
            }
            return self.missing_width;
        }
        self.missing_width
    }
    /// The bytes of one code in this font.
    pub fn code_bytes(&self, code: u32) -> Vec<u8> {
        if self.two_byte {
            vec![u8::try_from((code >> 8) & 255).unwrap_or(0), u8::try_from(code & 255).unwrap_or(0)]
        } else {
            vec![u8::try_from(code & 255).unwrap_or(0)]
        }
    }
    /// The text of a byte string (unmapped codes read as U+FFFD).
    pub fn text(&self, bytes: &[u8]) -> String {
        self.codes(bytes).into_iter().map(|c| self.unicode(c).unwrap_or_else(|| "\u{fffd}".into())).collect()
    }
    /// Codes used on a page: for a subset font they are glyphs the font surely has.
    pub fn seen(&self, bytes: &[u8]) {
        let mut known = self.known.borrow_mut();
        for c in self.codes(bytes) {
            if self.unicode(c).is_some() && !known.contains(&c) {
                known.push(c);
            }
        }
    }
    /// Letters this font can print for sure: char → code (first code wins).
    pub fn have(&self) -> HashMap<char, u32> {
        let known = self.known.borrow().clone();
        let mut m: HashMap<char, u32> = HashMap::new();
        for c in known {
            if let Some(u) = self.unicode(c) {
                let mut it = u.chars();
                if let (Some(ch), None) = (it.next(), it.next()) {
                    m.entry(ch).or_insert(c);
                }
            }
        }
        m
    }
    /// Text → this font's bytes. Letters it lacks are listed in `missing` (and left out of `bytes`).
    pub fn encode(&self, s: &str) -> Encoded {
        let have = self.have();
        let mut bytes: Vec<u8> = Vec::new();
        let mut missing: Vec<char> = Vec::new();
        let mut runs: Vec<EncodeRun> = Vec::new();
        for ch in s.chars() {
            let code = have.get(&ch).copied();
            let ok = code.is_some() && self.problem.is_none();
            if let Some(c) = code {
                if ok {
                    bytes.extend(self.code_bytes(c));
                }
            }
            if !ok {
                missing.push(ch);
            }
            match runs.last_mut() {
                Some(last) if last.have == ok => last.text.push(ch),
                _ => runs.push(EncodeRun { text: ch.to_string(), have: ok }),
            }
        }
        Encoded { bytes, missing, runs }
    }
}
