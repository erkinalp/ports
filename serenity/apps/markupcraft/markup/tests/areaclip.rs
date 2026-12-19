//! `areaclip.js` against the JS module run under node: the PNG header size, makeAreaClip/cleanAreaClip (the round trip,
//! the refusals, the odd fields cleaned), sizeMm (real and paper), sameImage (size and age), ellipsePoints, shapeBox,
//! overlayPixels (tint and no tint), pixelsFor (the dpi lowered to fit), fitTwoPoints and turnedSize.

use cc_markup::areaclip::*;
use cc_markup::json::stringify;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

fn set(v: &Value, k: &str, x: Value) -> Value {
    let mut o = v.as_object().cloned().unwrap_or_default();
    o.insert(k.to_string(), x);
    Value::Object(o)
}

const SRC: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACgAAAAU";

fn clip_json() -> String {
    format!(
        r##"{{"format":"cadcraft-area-clip","v":1,"app":"markupcraft","source":"tab-1","sheet":"f1:0","at":"2026-01-02T03:04:05.000Z","label":"Copied area","src":"{SRC}","px":[40,20],"ptPerPx":0.48,"real":{{"mmPerPx":8.466666666666665,"unit":"mm"}},"overlay":{{"opacity":0.4,"tint":"#d0312d"}},"shape":"ellipse"}}"##
    )
}

fn png_head(w: u32, h: u32) -> String {
    let mut b = [0u8; 24];
    let sig = [0x89u8, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
    b[..8].copy_from_slice(&sig);
    b[8..12].copy_from_slice(&13u32.to_be_bytes());
    b[12..16].copy_from_slice(b"IHDR");
    b[16..20].copy_from_slice(&w.to_be_bytes());
    b[20..24].copy_from_slice(&h.to_be_bytes());
    format!("data:image/png;base64,{}", cc_markup::imagestamp::b64_encode(&b))
}

#[test]
fn the_constants() {
    assert_eq!(AREA_FORMAT, "cadcraft-area-clip");
    assert_eq!(AREA_KEY, "cadcraft.areaclip");
    assert_eq!(AREA_MAX_BYTES, 3_145_728);
    assert_eq!(AREA_MAX_PX, 8000);
    assert_eq!(AREA_DPI, [72.0, 150.0, 300.0]);
    assert_eq!(MM_PER_PT, 25.4 / 72.0);
    assert_eq!(TINTS, ["", "#d0312d", "#1e48c8", "#1b8a3a", "#c06a00", "#7a2fb5"]);
}

#[test]
fn the_png_header_size() {
    assert_eq!(png_size(SRC), Some([40, 20]));
    assert_eq!(png_size("data:image/jpeg;base64,/9j/"), None);
    assert_eq!(png_size(&png_head(9000, 2)), None);
    assert_eq!(png_size(&png_head(0, 10)), None);
    assert_eq!(png_size(&png_head(8000, 8000)), Some([8000, 8000]));
    assert_eq!(png_size(&png_head(8001, 1)), None);
    assert_eq!(png_size(""), None);
    assert_eq!(png_size("data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACgAAAAU"), Some([40, 20]));
}

#[test]
fn the_clip_and_its_cleaning() {
    let clip = want(&clip_json());
    // makeAreaClip: the defaults, the fixed time, and the passing through of nulls
    let fields = want(&format!(
        r##"{{"source":"tab-1","sheet":"f1:0","label":"Copied area","src":"{SRC}","ptPerPx":0.48,"real":{{"mmPerPx":8.466666666666665,"unit":"mm"}},"overlay":{{"opacity":0.4,"tint":"#D0312D"}},"shape":"ellipse","at":"2026-01-02T03:04:05.000Z"}}"##
    ));
    assert_eq!(stringify(&make_area_clip(&fields, "2026-12-17T00:00:00.000Z")), stringify(&clip));
    let made_default =
        make_area_clip(&want(&format!(r##"{{"src":"{SRC}","ptPerPx":1,"at":"2026-01-02T03:04:05.000Z"}}"##)), "2026-12-17T00:00:00.000Z");
    assert_eq!(
        stringify(&made_default),
        stringify(&want(&format!(
            r##"{{"format":"cadcraft-area-clip","v":1,"app":"markupcraft","source":"","sheet":"","at":"2026-01-02T03:04:05.000Z","label":"","src":"{SRC}","px":[40,20],"ptPerPx":1,"real":null,"overlay":null,"shape":"rect"}}"##
        )))
    );
    let made_at_empty = make_area_clip(&want(&format!(r##"{{"src":"{SRC}","ptPerPx":1,"at":""}}"##)), "2026-12-17T00:00:00.000Z");
    assert_eq!(made_at_empty["at"], Value::from("2026-12-17T00:00:00.000Z"));
    let made_nulls = make_area_clip(
        &want(&format!(
            r##"{{"app":null,"source":null,"sheet":5,"label":true,"src":"{SRC}","ptPerPx":1,"real":[],"overlay":[],"shape":7,"at":"X"}}"##
        )),
        "2026-12-17T00:00:00.000Z",
    );
    assert_eq!(
        stringify(&made_nulls),
        stringify(&want(&format!(
            r##"{{"format":"cadcraft-area-clip","v":1,"app":"","source":"","sheet":"5","at":"X","label":"true","src":"{SRC}","px":[40,20],"ptPerPx":1,"real":null,"overlay":{{"opacity":0.5,"tint":""}},"shape":"rect"}}"##
        )))
    );
    // cleanAreaClip: the JSON round trip, a bare JSON text, v and the refusals
    assert_eq!(stringify(&clean_area_clip(&Value::from(clip_json()))), stringify(&clip));
    assert_eq!(stringify(&clean_area_clip(&clip)), stringify(&clip));
    let bare = format!(r##"{{"format":"cadcraft-area-clip","v":1,"app":"a","src":"{SRC}","ptPerPx":2}}"##);
    assert_eq!(
        stringify(&clean_area_clip(&Value::from(bare))),
        stringify(&want(&format!(
            r##"{{"format":"cadcraft-area-clip","v":1,"app":"a","source":"","sheet":"","at":"","label":"","src":"{SRC}","px":[40,20],"ptPerPx":2,"real":null,"overlay":null,"shape":"rect"}}"##
        )))
    );
    assert_eq!(clean_area_clip(&set(&clip, "v", Value::from("1"))), Value::Null);
    assert_eq!(stringify(&clean_area_clip(&set(&clip, "v", want("1.0")))), stringify(&clip));
    for bad in [
        set(&clip, "ptPerPx", want("-1")),
        set(&clip, "ptPerPx", want("0")),
        set(&clip, "ptPerPx", want("\"x\"")),
        set(&clip, "src", want("\"javascript:alert(1)\"")),
        set(&clip, "format", want("\"x\"")),
        Value::from("{oops"),
        Value::Null,
        want("[]"),
        Value::from("5"),
        Value::from("x".repeat(5_000_000)),
    ] {
        assert_eq!(clean_area_clip(&bad), Value::Null);
    }
    // odd fields cleaned: shape, scale, strength, colour, control characters, the caps
    let odd_in = set(
        &set(
            &set(
                &set(
                    &set(
                        &set(
                            &set(&set(&clip, "shape", want("\"star\"")), "real", want(r##"{"mmPerPx":"big"}"##)),
                            "overlay",
                            want(r##"{"opacity":9,"tint":"red"}"##),
                        ),
                        "label",
                        Value::from("a\u{0}b"),
                    ),
                    "app",
                    Value::from("x".repeat(50)),
                ),
                "source",
                Value::from(" s\tource "),
            ),
            "sheet",
            Value::from("12"),
        ),
        "label",
        Value::from("a\u{0}b"),
    );
    let odd = clean_area_clip(&odd_in);
    assert_eq!(
        stringify(&odd),
        stringify(&want(&format!(
            r##"{{"format":"cadcraft-area-clip","v":1,"app":"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx","source":" source ","sheet":"12","at":"2026-01-02T03:04:05.000Z","label":"ab","src":"{SRC}","px":[40,20],"ptPerPx":0.48,"real":null,"overlay":{{"opacity":1,"tint":""}},"shape":"rect"}}"##
        )))
    );
    let odd2 = clean_area_clip(&set(
        &set(&clip, "overlay", want(r##"{"opacity":0.01,"tint":"#ABCDEF"}"##)),
        "real",
        want(r##"{"mmPerPx":2,"unit":"ft-in"}"##),
    ));
    assert_eq!(
        stringify(&odd2),
        stringify(&want(&format!(
            r##"{{"format":"cadcraft-area-clip","v":1,"app":"markupcraft","source":"tab-1","sheet":"f1:0","at":"2026-01-02T03:04:05.000Z","label":"Copied area","src":"{SRC}","px":[40,20],"ptPerPx":0.48,"real":{{"mmPerPx":2,"unit":"ft-in"}},"overlay":{{"opacity":0.05,"tint":"#abcdef"}},"shape":"ellipse"}}"##
        )))
    );
    let odd3 = clean_area_clip(&set(&set(&set(&clip, "overlay", Value::Null), "real", Value::Null), "at", Value::Null));
    assert_eq!(
        stringify(&odd3),
        stringify(&want(&format!(
            r##"{{"format":"cadcraft-area-clip","v":1,"app":"markupcraft","source":"tab-1","sheet":"f1:0","at":"","label":"Copied area","src":"{SRC}","px":[40,20],"ptPerPx":0.48,"real":null,"overlay":null,"shape":"ellipse"}}"##
        )))
    );
}

#[test]
fn the_sizes_in_mm() {
    let clip = want(&clip_json());
    assert_eq!(size_mm(&clip, "real"), Some([40.0 * 0.48 * 25.4 / 72.0 * 50.0, 20.0 * 0.48 * 25.4 / 72.0 * 50.0]));
    assert_eq!(size_mm(&clip, "paper"), Some([40.0 * (0.48 * MM_PER_PT), 20.0 * (0.48 * MM_PER_PT)]));
    assert_eq!(
        size_mm(&clip, "real").map(|v| stringify(&Value::from(v))),
        Some(stringify(&want("[338.66666666666663,169.33333333333331]")))
    );
    assert_eq!(
        size_mm(&clip, "paper").map(|v| stringify(&Value::from(v))),
        Some(stringify(&want("[6.7733333333333325,3.3866666666666663]")))
    );
    let odd = set(&clip, "real", Value::Null);
    assert_eq!(size_mm(&odd, "real"), None);
    assert_eq!(size_mm(&Value::Null, "paper"), None);
    assert_eq!(size_mm(&Value::Null, "real"), None);
}

#[test]
fn the_clipboard_picture_recent_and_the_same_size() {
    let clip = want(&clip_json());
    let t = cc_markup::js::parse_date("2026-01-02T03:04:05.000Z");
    let m = SAME_IMAGE_MAX_AGE_MS;
    assert!(same_image(&clip, 40.0, 20.0, t, m));
    assert!(!same_image(&clip, 41.0, 20.0, t, m));
    assert!(same_image(&clip, 40.0, 20.0, t + 1e12, 0.0));
    assert!(!same_image(&clip, 40.0, 20.0, t + 7.0 * 3600.0 * 1000.0, m));
    assert!(same_image(&clip, 40.0, 20.0, t + 6.0 * 3600.0 * 1000.0, m));
    assert!(same_image(&clip, 40.0, 20.0, t - 30000.0, m));
    assert!(same_image(&clip, 40.0, 20.0, t - 60000.0, m));
    assert!(!same_image(&clip, 40.0, 20.0, t - 60001.0, m));
    assert!(!same_image(&set(&clip, "at", Value::from("nope")), 40.0, 20.0, t, m));
    assert!(!same_image(&Value::Null, 40.0, 20.0, t, m));
}

#[test]
fn the_ellipse_and_its_box() {
    let e = ellipse_points([0.0, 0.0, 10.0, 4.0], 8);
    assert_eq!(
        stringify(&serde_json::to_value(&e).unwrap_or(Value::Null)),
        stringify(&want(
            r##"[[10,2],[8.535533905932738,3.414213562373095],[5,4],[1.4644660940672627,3.414213562373095],[0,2.0000000000000004],[1.4644660940672614,0.5857864376269051],[4.999999999999999,0],[8.535533905932738,0.5857864376269046]]"##
        ))
    );
    assert!(ellipse_points([0.0, 0.0, 10.0, 4.0], 0).is_empty());
    let e96 = ellipse_points([0.0, 0.0, 10.0, 4.0], 96);
    assert_eq!(e96.len(), 96);
    assert_eq!(
        stringify(&serde_json::to_value(e96.get(..3).unwrap_or(&[])).unwrap_or(Value::Null)),
        stringify(&want(r##"[[10,2],[9.989294616193018,2.1308062584602863],[9.957224306869051,2.261052384440103]]"##))
    );
    assert_eq!(shape_box(&e), Some([0.0, 0.0, 10.0, 4.0]));
    assert_eq!(shape_box(&[]), None);
    assert_eq!(shape_box(&[[3.0, -4.0]]), Some([3.0, -4.0, 3.0, -4.0]));
}

#[test]
fn the_overlay_pixels() {
    let mut px = vec![
        255, 255, 255, 255, 0, 0, 0, 255, 120, 120, 120, 255, 200, 0, 0, 255, 235, 235, 235, 255, 234, 234, 234, 255, 36, 36, 36, 255, 10,
        20, 30, 128,
    ];
    overlay_pixels(&mut px, 235.0, "#1e48c8");
    assert_eq!(
        px,
        vec![
            30, 72, 200, 0, 30, 72, 200, 255, 30, 72, 200, 150, 30, 72, 200, 229, 30, 72, 200, 0, 30, 72, 200, 1, 30, 72, 200, 255, 30, 72,
            200, 128
        ]
    );
    let mut own = vec![200, 0, 0, 255, 120, 120, 120, 255, 255, 255, 255, 0, 0, 0, 0, 128, 50, 100, 150, 200];
    overlay_pixels(&mut own, 235.0, "");
    assert_eq!(own, vec![194, 0, 0, 229, 26, 26, 26, 150, 255, 255, 255, 0, 0, 0, 0, 128, 0, 45, 113, 148]);
    let mut p200 = vec![255, 255, 255, 255, 200, 200, 200, 255, 160, 160, 160, 255, 100, 100, 100, 255];
    overlay_pixels(&mut p200, 200.0, "#ffffff");
    assert_eq!(p200, vec![255, 255, 255, 0, 255, 255, 255, 0, 255, 255, 255, 64, 255, 255, 255, 159]);
}

#[test]
fn the_render_size() {
    assert_eq!(
        stringify(&serde_json::to_value(pixels_for(36.0 * 72.0, 24.0 * 72.0, 300.0, None)).unwrap_or(Value::Null)),
        stringify(&want("[8000,5333,222.2222222222222]"))
    );
    assert_eq!(pixels_for(72.0, 36.0, 150.0, None), [150.0, 75.0, 150.0]);
    assert_eq!(pixels_for(72.0, 36.0, 150.0, Some(10.0)), [10.0, 5.0, 10.0]);
    assert_eq!(pixels_for(0.0, 0.0, 150.0, None), [1.0, 1.0, 150.0]);
    assert_eq!(pixels_for(100.0, 50.0, 0.0, None), [1.0, 1.0, 1.0]);
    assert_eq!(pixels_for(100.0, 50.0, -5.0, None), [1.0, 1.0, 1.0]);
    assert_eq!(pixels_for(72.0, 36.0, 300.0, Some(8000.0)), [300.0, 150.0, 300.0]);
}

#[test]
fn the_two_points_and_turned_size() {
    let fitted = fit_two_points([0.0, 0.0], [10.0, 0.0], [100.0, 100.0], [100.0, 120.0]);
    assert!(fitted.is_some());
    let Some(fit) = fitted else { return };
    assert_eq!(fit.scale, 2.0);
    assert_eq!(fit.angle, std::f64::consts::FRAC_PI_2);
    assert_eq!(fit.map([10.0, 0.0]), [100.0, 120.0]);
    assert_eq!(fit.map([3.0, 7.0]), [86.0, 106.0]);
    let Some(fit2) = fit_two_points([1.0, 2.0], [3.0, 5.0], [-4.0, 2.0], [-8.0, -2.0]) else { return };
    assert_eq!(fit2.scale, 1.5689290811054721);
    assert_eq!(fit2.angle, 2.9441970937399127);
    assert_eq!(fit2.map([1.0, 2.0]), [-4.0, 2.0]);
    assert_eq!(fit2.map([7.0, -3.0]), [-11.692307692307692, 11.538461538461538]);
    assert!(fit_two_points([1.0, 1.0], [1.0, 1.0], [0.0, 0.0], [1.0, 0.0]).is_none());
    assert!(fit_two_points([0.0, 0.0], [1.0, 0.0], [0.0, 0.0], [0.0, 0.0]).is_none());
    assert_eq!(turned_size(10.0, 4.0, std::f64::consts::FRAC_PI_2).iter().map(|v| *v).collect::<Vec<_>>(), vec![4.000000000000001, 10.0]);
    let ts = turned_size(10.0, 4.0, 0.3);
    assert_eq!(ts, [10.735445717901417, 6.7765480231158195]);
    let tc = turned_size(5.0, 5.0, -std::f64::consts::FRAC_PI_4);
    assert_eq!(tc, [7.0710678118654755, 7.0710678118654755]);
}
