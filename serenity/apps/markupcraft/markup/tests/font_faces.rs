//! `font-faces.js` against the JS module run under node: the face ids, cleanFace, baseFont/fontKey/daName for the
//! four styles of each face (and a bogus face), the CSS families and byteAdvance (Times in its four styles,
//! Courier, Helvetica).

use cc_markup::font_faces::*;

#[test]
fn the_font_faces() {
    assert_eq!(FACES.to_vec(), ["helv", "times", "courier"]);
    assert_eq!(CSS_FAMILY.len(), 3);
    assert_eq!(CSS_FAMILY.iter().map(|(k, _)| *k).collect::<Vec<_>>(), ["helv", "times", "courier"]);
    assert_eq!(CSS_FAMILY[0].1, "Helvetica, Arial, \"Liberation Sans\", \"Nimbus Sans\", sans-serif");
    assert_eq!(CSS_FAMILY[1].1, "\"Times New Roman\", Times, \"Liberation Serif\", \"Nimbus Roman\", serif");
    assert_eq!(CSS_FAMILY[2].1, "\"Courier New\", Courier, \"Liberation Mono\", \"Nimbus Mono PS\", monospace");
    assert_eq!(clean_face(Some("helv")), "helv");
    assert_eq!(clean_face(Some("times")), "times");
    assert_eq!(clean_face(Some("courier")), "courier");
    assert_eq!(clean_face(Some("Times")), "helv");
    assert_eq!(clean_face(Some("")), "helv");
    assert_eq!(clean_face(None), "helv");
    assert_eq!(clean_face(Some("bogus")), "helv");
    assert_eq!(base_font(Some("helv"), false, false), "Helvetica");
    assert_eq!(font_key(Some("helv"), false, false), "Fhelv");
    assert_eq!(da_name(Some("helv"), false, false), "Helv");
    assert_eq!(base_font(Some("helv"), false, true), "Helvetica-Oblique");
    assert_eq!(font_key(Some("helv"), false, true), "Fhelvi");
    assert_eq!(da_name(Some("helv"), false, true), "HeOb");
    assert_eq!(base_font(Some("helv"), true, false), "Helvetica-Bold");
    assert_eq!(font_key(Some("helv"), true, false), "Fhelvb");
    assert_eq!(da_name(Some("helv"), true, false), "HeBo");
    assert_eq!(base_font(Some("helv"), true, true), "Helvetica-BoldOblique");
    assert_eq!(font_key(Some("helv"), true, true), "Fhelvbi");
    assert_eq!(da_name(Some("helv"), true, true), "HeBO");
    assert_eq!(base_font(Some("times"), false, false), "Times-Roman");
    assert_eq!(font_key(Some("times"), false, false), "Ftimes");
    assert_eq!(da_name(Some("times"), false, false), "TiRo");
    assert_eq!(base_font(Some("times"), false, true), "Times-Italic");
    assert_eq!(font_key(Some("times"), false, true), "Ftimesi");
    assert_eq!(da_name(Some("times"), false, true), "TiIt");
    assert_eq!(base_font(Some("times"), true, false), "Times-Bold");
    assert_eq!(font_key(Some("times"), true, false), "Ftimesb");
    assert_eq!(da_name(Some("times"), true, false), "TiBo");
    assert_eq!(base_font(Some("times"), true, true), "Times-BoldItalic");
    assert_eq!(font_key(Some("times"), true, true), "Ftimesbi");
    assert_eq!(da_name(Some("times"), true, true), "TiBI");
    assert_eq!(base_font(Some("courier"), false, false), "Courier");
    assert_eq!(font_key(Some("courier"), false, false), "Fcourier");
    assert_eq!(da_name(Some("courier"), false, false), "Cour");
    assert_eq!(base_font(Some("courier"), false, true), "Courier-Oblique");
    assert_eq!(font_key(Some("courier"), false, true), "Fcourieri");
    assert_eq!(da_name(Some("courier"), false, true), "CoOb");
    assert_eq!(base_font(Some("courier"), true, false), "Courier-Bold");
    assert_eq!(font_key(Some("courier"), true, false), "Fcourierb");
    assert_eq!(da_name(Some("courier"), true, false), "CoBo");
    assert_eq!(base_font(Some("courier"), true, true), "Courier-BoldOblique");
    assert_eq!(font_key(Some("courier"), true, true), "Fcourierbi");
    assert_eq!(da_name(Some("courier"), true, true), "CoBO");
    assert_eq!(base_font(Some("bogus"), false, false), "Helvetica");
    assert_eq!(font_key(Some("bogus"), false, false), "Fhelv");
    assert_eq!(da_name(Some("bogus"), false, false), "Helv");
    assert_eq!(base_font(Some("bogus"), false, true), "Helvetica-Oblique");
    assert_eq!(font_key(Some("bogus"), false, true), "Fhelvi");
    assert_eq!(da_name(Some("bogus"), false, true), "HeOb");
    assert_eq!(base_font(Some("bogus"), true, false), "Helvetica-Bold");
    assert_eq!(font_key(Some("bogus"), true, false), "Fhelvb");
    assert_eq!(da_name(Some("bogus"), true, false), "HeBo");
    assert_eq!(base_font(Some("bogus"), true, true), "Helvetica-BoldOblique");
    assert_eq!(font_key(Some("bogus"), true, true), "Fhelvbi");
    assert_eq!(da_name(Some("bogus"), true, true), "HeBO");
    assert_eq!(byte_advance(Some("helv"), 65, false, false), 722);
    assert_eq!(byte_advance(Some("courier"), 65, false, false), 600);
    assert_eq!(byte_advance(Some("times"), 65, false, false), 722);
    assert_eq!(byte_advance(Some("times"), 65, true, false), 722);
    assert_eq!(byte_advance(Some("times"), 65, false, true), 611);
    assert_eq!(byte_advance(Some("times"), 65, true, true), 667);
    assert_eq!(byte_advance(Some("times"), 32, false, false), 250);
    assert_eq!(byte_advance(Some("times"), 255, false, false), 500);
    assert_eq!(byte_advance(Some("times"), 127, true, false), 500);
    assert_eq!(byte_advance(Some("courier"), 200, true, true), 600);
}
