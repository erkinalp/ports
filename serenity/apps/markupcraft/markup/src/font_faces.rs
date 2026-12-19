//! `font-faces.js` — the three standard PDF faces MarkupCraft offers for text (FX.960): Helvetica, Times and Courier,
//! each in regular, bold, italic (oblique) and bold italic. Every PDF reader has these, so nothing is embedded.
//! What is here: the PostScript names to write into a PDF, the keys and the /DA names, the CSS families, and the
//! advance widths (1/1000 em) of Times in its four styles, indexed by the WinAnsi byte 32..255 (Adobe's published
//! core-font metrics, read from the pdf-lib standard fonts the app already bundles). Helvetica's tables stay in
//! font.js (Oblique shares the upright widths); Courier is 600 everywhere. No DOM.
//!
//!   FACES · cleanFace(v) · baseFont(face, bold, italic) · fontKey(face, bold, italic) · daName(face, bold, italic)
//!   CSS_FAMILY · byteAdvance(face, byte, bold, italic)

/// Face ids a markup may carry in `style.face`. Absent = 'helv' (what every older file uses).
pub const FACES: [&str; 3] = ["helv", "times", "courier"];

/// A style value from a file or the panel → a known face id ('helv' for anything else).
pub fn clean_face(v: Option<&str>) -> &'static str {
    match v {
        Some("times") => "times",
        Some("courier") => "courier",
        _ => "helv",
    }
}

fn idx(bold: bool, italic: bool) -> usize {
    (if bold { 1 } else { 0 }) + (if italic { 2 } else { 0 })
}

const BASE: [[&str; 4]; 3] = [
    ["Helvetica", "Helvetica-Bold", "Helvetica-Oblique", "Helvetica-BoldOblique"],
    ["Times-Roman", "Times-Bold", "Times-Italic", "Times-BoldItalic"],
    ["Courier", "Courier-Bold", "Courier-Oblique", "Courier-BoldOblique"],
];

const DA: [[&str; 4]; 3] = [["Helv", "HeBo", "HeOb", "HeBO"], ["TiRo", "TiBo", "TiIt", "TiBI"], ["Cour", "CoBo", "CoOb", "CoBO"]];

/// The CSS family name for the screen and for the DS string.
pub const CSS_FAMILY: [(&str, &str); 3] = [
    ("helv", r#"Helvetica, Arial, "Liberation Sans", "Nimbus Sans", sans-serif"#),
    ("times", r#""Times New Roman", Times, "Liberation Serif", "Nimbus Roman", serif"#),
    ("courier", r#""Courier New", Courier, "Liberation Mono", "Nimbus Mono PS", monospace"#),
];

fn face_idx(face: Option<&str>) -> usize {
    match clean_face(face) {
        "times" => 1,
        "courier" => 2,
        _ => 0,
    }
}

/// The PDF BaseFont name of a face in a style.
pub fn base_font(face: Option<&str>, bold: bool, italic: bool) -> String {
    BASE[face_idx(face)][idx(bold, italic)].to_string()
}

/// The key a face/style has in the saved page's font resources (F<face><style>).
pub fn font_key(face: Option<&str>, bold: bool, italic: bool) -> String {
    format!("F{}{}{}", clean_face(face), if bold { "b" } else { "" }, if italic { "i" } else { "" })
}

/// The /DA font name other readers know (Helv, TiRo, Cour and their bold/italic forms).
pub fn da_name(face: Option<&str>, bold: bool, italic: bool) -> String {
    DA[face_idx(face)][idx(bold, italic)].to_string()
}

pub const TIMES: [u32; 225] = [
    250, 333, 408, 500, 500, 833, 778, 180, 333, 333, 500, 564, 250, 333, 250, 278, 500, 500, 500, 500, 500, 500, 500, 500, 500, 500, 278,
    278, 564, 564, 564, 444, 921, 722, 667, 667, 722, 611, 556, 722, 722, 333, 389, 722, 611, 889, 722, 722, 556, 722, 667, 556, 611, 722,
    722, 944, 722, 722, 611, 333, 278, 333, 469, 500, 333, 444, 500, 444, 500, 444, 333, 500, 500, 278, 278, 500, 278, 778, 500, 500, 500,
    500, 333, 389, 278, 500, 500, 722, 500, 500, 444, 480, 200, 480, 541, 0, 500, 0, 333, 500, 444, 1000, 500, 500, 333, 1000, 556, 333,
    889, 0, 611, 0, 0, 333, 333, 444, 444, 350, 500, 1000, 333, 980, 389, 333, 722, 0, 444, 500, 250, 333, 500, 500, 500, 500, 200, 500,
    333, 760, 276, 500, 564, 333, 760, 333, 400, 564, 300, 300, 333, 500, 453, 250, 333, 300, 310, 500, 750, 750, 750, 444, 722, 722, 722,
    722, 722, 722, 889, 667, 611, 611, 611, 611, 333, 333, 333, 333, 722, 722, 722, 722, 722, 722, 722, 564, 722, 722, 722, 722, 722, 722,
    556, 500, 444, 444, 444, 444, 444, 444, 667, 444, 444, 444, 444, 444, 278, 278, 278, 278, 500, 500, 500, 500, 500, 500, 500, 564, 500,
    500, 500, 500, 500, 500, 500, 500, 0,
];

pub const TIMES_BOLD: [u32; 225] = [
    250, 333, 555, 500, 500, 1000, 833, 278, 333, 333, 500, 570, 250, 333, 250, 278, 500, 500, 500, 500, 500, 500, 500, 500, 500, 500, 333,
    333, 570, 570, 570, 500, 930, 722, 667, 722, 722, 667, 611, 778, 778, 389, 500, 778, 667, 944, 722, 778, 611, 778, 722, 556, 667, 722,
    722, 1000, 722, 722, 667, 333, 278, 333, 581, 500, 333, 500, 556, 444, 556, 444, 333, 500, 556, 278, 333, 556, 278, 833, 556, 500, 556,
    556, 444, 389, 333, 556, 500, 722, 500, 500, 444, 394, 220, 394, 520, 0, 500, 0, 333, 500, 500, 1000, 500, 500, 333, 1000, 556, 333,
    1000, 0, 667, 0, 0, 333, 333, 500, 500, 350, 500, 1000, 333, 1000, 389, 333, 722, 0, 444, 500, 250, 333, 500, 500, 500, 500, 220, 500,
    333, 747, 300, 500, 570, 333, 747, 333, 400, 570, 300, 300, 333, 556, 540, 250, 333, 300, 330, 500, 750, 750, 750, 500, 722, 722, 722,
    722, 722, 722, 1000, 722, 667, 667, 667, 667, 389, 389, 389, 389, 722, 722, 778, 778, 778, 778, 778, 570, 778, 722, 722, 722, 722, 722,
    611, 556, 500, 500, 500, 500, 500, 500, 722, 444, 444, 444, 444, 444, 278, 278, 278, 278, 500, 556, 500, 500, 500, 500, 500, 570, 500,
    556, 556, 556, 556, 500, 556, 500, 0,
];

pub const TIMES_ITALIC: [u32; 225] = [
    250, 333, 420, 500, 500, 833, 778, 214, 333, 333, 500, 675, 250, 333, 250, 278, 500, 500, 500, 500, 500, 500, 500, 500, 500, 500, 333,
    333, 675, 675, 675, 500, 920, 611, 611, 667, 722, 611, 611, 722, 722, 333, 444, 667, 556, 833, 667, 722, 611, 722, 611, 500, 556, 722,
    611, 833, 611, 556, 556, 389, 278, 389, 422, 500, 333, 500, 500, 444, 500, 444, 278, 500, 500, 278, 278, 444, 278, 722, 500, 500, 500,
    500, 389, 389, 278, 500, 444, 667, 444, 444, 389, 400, 275, 400, 541, 0, 500, 0, 333, 500, 556, 889, 500, 500, 333, 1000, 500, 333,
    944, 0, 556, 0, 0, 333, 333, 556, 556, 350, 500, 889, 333, 980, 389, 333, 667, 0, 389, 444, 250, 389, 500, 500, 500, 500, 275, 500,
    333, 760, 276, 500, 675, 333, 760, 333, 400, 675, 300, 300, 333, 500, 523, 250, 333, 300, 310, 500, 750, 750, 750, 500, 611, 611, 611,
    611, 611, 611, 889, 667, 611, 611, 611, 611, 333, 333, 333, 333, 722, 667, 722, 722, 722, 722, 722, 675, 722, 722, 722, 722, 722, 556,
    611, 500, 500, 500, 500, 500, 500, 500, 667, 444, 444, 444, 444, 444, 278, 278, 278, 278, 500, 500, 500, 500, 500, 500, 500, 675, 500,
    500, 500, 500, 500, 444, 500, 444, 0,
];

pub const TIMES_BOLD_ITALIC: [u32; 225] = [
    250, 389, 555, 500, 500, 833, 778, 278, 333, 333, 500, 570, 250, 333, 250, 278, 500, 500, 500, 500, 500, 500, 500, 500, 500, 500, 333,
    333, 570, 570, 570, 500, 832, 667, 667, 667, 722, 667, 667, 722, 778, 389, 500, 667, 611, 889, 722, 722, 611, 722, 667, 556, 611, 722,
    667, 889, 667, 611, 611, 333, 278, 333, 570, 500, 333, 500, 500, 444, 500, 444, 333, 500, 556, 278, 278, 500, 278, 778, 556, 500, 500,
    500, 389, 389, 278, 556, 444, 667, 500, 444, 389, 348, 220, 348, 570, 0, 500, 0, 333, 500, 500, 1000, 500, 500, 333, 1000, 556, 333,
    944, 0, 611, 0, 0, 333, 333, 500, 500, 350, 500, 1000, 333, 1000, 389, 333, 722, 0, 389, 444, 250, 389, 500, 500, 500, 500, 220, 500,
    333, 747, 266, 500, 606, 333, 747, 333, 400, 570, 300, 300, 333, 576, 500, 250, 333, 300, 300, 500, 750, 750, 750, 500, 667, 667, 667,
    667, 667, 667, 944, 667, 667, 667, 667, 667, 389, 389, 389, 389, 722, 722, 722, 722, 722, 722, 722, 570, 722, 722, 722, 722, 722, 611,
    611, 500, 500, 500, 500, 500, 500, 500, 722, 444, 444, 444, 444, 444, 278, 278, 278, 278, 500, 556, 500, 500, 500, 500, 500, 570, 500,
    556, 556, 556, 556, 444, 500, 444, 0,
];

fn times_set(idx: usize) -> &'static [u32; 225] {
    match idx {
        0 => &TIMES,
        1 => &TIMES_BOLD,
        2 => &TIMES_ITALIC,
        _ => &TIMES_BOLD_ITALIC,
    }
}

/// Advance (1/1000 em) of one WinAnsi byte in a non-Helvetica face.
pub fn byte_advance(face: Option<&str>, byte: i64, bold: bool, italic: bool) -> u32 {
    if face == Some("courier") {
        return 600;
    }
    let k = byte - 32;
    if !(0..225).contains(&k) {
        return 500;
    }
    let w = times_set(idx(bold, italic))[k as usize];
    if w == 0 { 500 } else { w }
}
