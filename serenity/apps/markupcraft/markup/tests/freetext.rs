//! `freetext.js` against the JS module run under node: compsHex, faceOfName, parseDA, parseCss, parseRC, apTextLook
//! (colour/size on q/Q, cm, Tm, Tf, k, rg, g, cs/sc scoping, Do into a form, invisible Tr 3) and freeTextLook
//! (the source order and the defaults).

use cc_markup::freetext::*;
use cc_markup::json::stringify;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_free_text_look() {
    assert_eq!(comps_hex(&want(r##"[0,0.5,1]"##)), Some("#0080ff".to_string()));
    assert_eq!(comps_hex(&want(r##"[0.25]"##)), Some("#404040".to_string()));
    assert_eq!(comps_hex(&want(r##"[0,0,0,0.5]"##)), Some("#808080".to_string()));
    assert_eq!(comps_hex(&want(r##"[0.2,0.3]"##)), None);
    assert_eq!(comps_hex(&want(r##""x""##)), None);
    assert_eq!(comps_hex(&want(r##"[1,2,3]"##)), Some("#ffffff".to_string()));
    assert_eq!(face_of_name("Helvetica"), Some("helv"));
    assert_eq!(face_of_name("Times-Roman"), Some("times"));
    assert_eq!(face_of_name("Courier-Bold"), Some("courier"));
    assert_eq!(face_of_name("Arial"), Some("helv"));
    assert_eq!(face_of_name("tiro"), Some("times"));
    assert_eq!(face_of_name("cobo"), Some("courier"));
    assert_eq!(face_of_name(""), None);
    assert_eq!(face_of_name(""), None);
    assert_eq!(face_of_name("Georgia"), Some("times"));
    assert_eq!(face_of_name("HeBo"), Some("helv"));
    assert_eq!(face_of_name("TiBI"), Some("times"));
    assert_eq!(face_of_name("monospace"), Some("courier"));
    assert_eq!(
        stringify(&parse_da(&Value::from("/Helv 12 Tf 1 0 0 rg"))),
        stringify(&want(r##"{"face":"helv","size":12,"color":"#ff0000"}"##))
    );
    assert_eq!(
        stringify(&parse_da(&Value::from("/TiBo 9 Tf 0.5 g"))),
        stringify(&want(r##"{"face":"times","bold":true,"size":9,"color":"#808080"}"##))
    );
    assert_eq!(
        stringify(&parse_da(&Value::from("/CoOb 10 Tf 0 0 0 0.5 k"))),
        stringify(&want(r##"{"face":"courier","italic":true,"size":10,"color":"#808080"}"##))
    );
    assert_eq!(
        stringify(&parse_da(&Value::from("/HeBO 0 Tf 0.2 0.4 0.6 rg"))),
        stringify(&want(r##"{"face":"helv","bold":true,"italic":true,"color":"#336699"}"##))
    );
    assert_eq!(
        stringify(&parse_da(&Value::from("/Arial-BoldMT 11 Tf 0 0 0 rg"))),
        stringify(&want(r##"{"face":"helv","bold":true,"size":11,"color":"#000000"}"##))
    );
    assert_eq!(stringify(&parse_da(&Value::from(""))), stringify(&want(r##"{}"##)));
    assert_eq!(stringify(&parse_da(&Value::Null)), stringify(&want(r##"{}"##)));
    assert_eq!(stringify(&parse_da(&Value::from("/F1 12 Tf 1 0 0 rg 2 2 2 RG"))), stringify(&want(r##"{"size":12,"color":"#ff0000"}"##)));
    assert_eq!(stringify(&parse_css(&Value::from("color: #ff0; font-size: 16px"))), stringify(&want(r##"{"color":"#ffff00","size":12}"##)));
    assert_eq!(
        stringify(&parse_css(&Value::from("color: rgb(255, 0, 128); font: bold italic 12pt Arial; font-weight: 700"))),
        stringify(&want(r##"{"color":"#ff0080","face":"helv","italic":true,"bold":true,"size":12}"##))
    );
    assert_eq!(
        stringify(&parse_css(&Value::from("font-family: Courier New; font-style: oblique; color: blue"))),
        stringify(&want(r##"{"face":"courier","italic":true,"color":"#0000ff"}"##))
    );
    assert_eq!(
        stringify(&parse_css(&Value::from("color: #AABBCC; font-size: 1.2em; font-weight: 400"))),
        stringify(&want(r##"{"color":"#aabbcc","size":14.399999999999999,"bold":false}"##))
    );
    assert_eq!(stringify(&parse_css(&Value::from("color: red"))), stringify(&want(r##"{"color":"#ff0000"}"##)));
    assert_eq!(stringify(&parse_css(&Value::from("color: nope; font-size: 0"))), stringify(&want(r##"{}"##)));
    assert_eq!(stringify(&parse_css(&Value::from(""))), stringify(&want(r##"{}"##)));
    assert_eq!(stringify(&parse_css(&Value::from("color: rgb(10%, 50%, 100%)"))), stringify(&want(r##"{"color":"#1a7fff"}"##)));
    assert_eq!(
        stringify(&parse_rc(&Value::from(
            "<body style=\"color: #000; font-size: 10pt\"><p style=\"font-weight: bold; color:#fff\"><span style=\"color: rgb(1,2,3); font-style: italic; font-size: 14pt\">Hi</span></p></body>"
        ))),
        stringify(&want(r##"{"color":"#010203","size":14,"italic":true,"bold":true}"##))
    );
    assert_eq!(stringify(&parse_rc(&Value::from("<span>no style</span>"))), stringify(&want(r##"{}"##)));
    assert_eq!(
        stringify(&parse_rc(&Value::from("<span style='font-family: Georgia; color: #123456'>x</span>"))),
        stringify(&want(r##"{"color":"#123456","face":"times"}"##))
    );
    assert_eq!(stringify(&parse_rc(&Value::Null)), stringify(&want(r##"{}"##)));
    assert_eq!(
        stringify(&parse_rc(&Value::from("<p style=\"color: red &amp; blue; font-size: 12pt\">a</p>"))),
        stringify(&want(r##"{"size":12}"##))
    );
    let exp = stringify(&want(r##"{"color":"#ff0000","size":12}"##));
    let got = ap_text_look("BT /F1 12 Tf 1 0 0 rg 10 20 Td (Hello) Tj ET".as_bytes(), &|_| None, 0, None);
    assert_eq!(stringify(&got.unwrap_or(Value::Null)), exp);
    let exp = stringify(&want(r##"{"color":"#0000ff","size":20}"##));
    let got = ap_text_look("q 2 0 0 2 0 0 cm BT /F1 10 Tf 0 0 1 rg 0 0 Td (Hi) Tj ET Q".as_bytes(), &|_| None, 0, None);
    assert_eq!(stringify(&got.unwrap_or(Value::Null)), exp);
    let exp = stringify(&want(r##"null"##));
    let got = ap_text_look("BT 3 Tr /F1 12 Tf 1 0 0 rg (x) Tj ET".as_bytes(), &|_| None, 0, None);
    assert!(got.is_none());
    let exp = stringify(&want(r##"{"color":"#808080","size":10}"##));
    let got = ap_text_look("BT /F1 10 Tf 0.5 g (a) Tj ET".as_bytes(), &|_| None, 0, None);
    assert_eq!(stringify(&got.unwrap_or(Value::Null)), exp);
    let exp = stringify(&want(r##"{"color":"#ff0000","size":12}"##));
    let got = ap_text_look("BT /F1 12 Tf 1 0 0 rg 5 5 Tm (Hi) Tj ET".as_bytes(), &|_| None, 0, None);
    assert_eq!(stringify(&got.unwrap_or(Value::Null)), exp);
    let exp = stringify(&want(r##"{"color":"#00bfbf","size":12}"##));
    let got = ap_text_look("BT /F1 12 Tf 0 0 0 0.5 k 1 0 0 0.25 k (Hi) Tj ET".as_bytes(), &|_| None, 0, None);
    assert_eq!(stringify(&got.unwrap_or(Value::Null)), exp);
    let exp = stringify(&want(r##"{"color":"#ff0000","size":12}"##));
    let got = ap_text_look("BT /F1 12 Tf 1 0 0 rg (Hello) TJ ET".as_bytes(), &|_| None, 0, None);
    assert_eq!(stringify(&got.unwrap_or(Value::Null)), exp);
    let form = || -> Option<XObj> { Some(XObj { bytes: b"BT /F1 10 Tf 0 1 0 rg (form) Tj ET".to_vec(), xobject: None }) };
    assert_eq!(
        stringify(&ap_text_look(b"BT /F1 12 Tf 1 0 0 rg (a) Tj ET", &|_| form(), 0, None).unwrap_or(Value::Null)),
        stringify(&want(r##"{"color":"#ff0000","size":12}"##))
    );
    assert_eq!(
        stringify(
            &ap_text_look(
                b"/Fm1 Do BT /F1 12 Tf (x) Tj ET",
                &|_| Some(XObj { bytes: b"BT /F1 10 Tf 0 0 1 rg (form) Tj ET".to_vec(), xobject: None }),
                0,
                None
            )
            .unwrap_or(Value::Null)
        ),
        stringify(&want(r##"{"color":"#0000ff","size":10}"##))
    );
    assert!(ap_text_look(b"/Fm1 Do", &|_| None, 0, None).is_none());
    assert!(ap_text_look(b"", &|_| None, 0, None).is_none());
    assert_eq!(
        stringify(&ap_text_look(b"BT /F1 12 Tf 0 0 0 rg (a) Tj ET", &|_| None, 0, None).unwrap_or(Value::Null)),
        stringify(&want(r##"{"color":"#000000","size":12}"##))
    );
    assert_eq!(
        stringify(&ap_text_look(b"BT /F1 12 Tf 1 0 0 rg 10 10 Td 0.5 g (b) Tj ET", &|_| None, 0, None).unwrap_or(Value::Null)),
        stringify(&want(r##"{"color":"#808080","size":12}"##))
    );
    assert_eq!(
        stringify(&ap_text_look(b"BT /F1 12 Tf 1 0 0 rg 100 Tz 0.5 g (b) Tj ET", &|_| None, 0, None).unwrap_or(Value::Null)),
        stringify(&want(r##"{"color":"#808080","size":12}"##))
    );
    assert_eq!(
        stringify(&free_text_look(&want(r##"{}"##))),
        stringify(&want(r##"{"color":"#000000","size":12,"bold":false,"italic":false,"face":"helv"}"##))
    );
    assert_eq!(
        stringify(&free_text_look(&want(r##"{"da":"/Helv 12 Tf 1 0 0 rg"}"##))),
        stringify(&want(r##"{"color":"#ff0000","size":12,"bold":false,"italic":false,"face":"helv"}"##))
    );
    assert_eq!(
        stringify(&free_text_look(&want(r##"{"ds":"color: #00ff00; font-size: 14pt","da":"/Helv 12 Tf 0 0 1 rg"}"##))),
        stringify(&want(r##"{"color":"#00ff00","size":14,"bold":false,"italic":false,"face":"helv"}"##))
    );
    assert_eq!(
        stringify(&free_text_look(&want(r##"{"rc":"<span style=\"font-size: 18pt; font-weight: bold; color: #123456\">x</span>"}"##))),
        stringify(&want(r##"{"color":"#123456","size":18,"bold":true,"italic":false,"face":"helv"}"##))
    );
    assert_eq!(
        stringify(&free_text_look(&want(
            r##"{"ap":{"color":"#ff0000","size":10},"ds":"color: #00ff00; font-size: 14pt","da":"/TiBo 12 Tf 0 0 1 rg"}"##
        ))),
        stringify(&want(r##"{"color":"#ff0000","size":10,"bold":true,"italic":false,"face":"times"}"##))
    );
    assert_eq!(
        stringify(&free_text_look(&want(r##"{"ap":null,"rc":"","ds":"","da":""}"##))),
        stringify(&want(r##"{"color":"#000000","size":12,"bold":false,"italic":false,"face":"helv"}"##))
    );
}
