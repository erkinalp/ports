//! `quantities/curtains.js` against the JS module run under node: the constants, cleanCurtainSettings (defaults, bad
//! values), emptyCurtains, cleanCurtains (format error, window key/choice errors), choiceFor, groupRods (sharing and
//! not), curtainFor (single, pair, group, below, no room), blindFor (inside/over/floor-clamped), curtainRows.

use cc_takeoff::curtains::*;
use cc_takeoff::jv::stringify;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_curtains_and_blinds() {
    assert_eq!(CURTAIN_FORMAT, "cadcraft-curtains");
    assert_eq!(CHOICES.to_vec(), ["curtain", "blind", "both", "none"]);
    assert_eq!(ENDS.to_vec(), ["floor", "sill", "below"]);
    assert_eq!(FITS.to_vec(), ["inside", "over"]);
    assert_eq!(
        stringify(&curtain_defaults()),
        stringify(&want(
            r##"{"past":150,"above":100,"end":"floor","below":150,"floorGap":10,"fullness":2,"fabricWidth":1400,"hem":150,"heading":100,"sideHem":50,"hookSpacing":100,"shareGap":300,"pair":false,"blind":{"fit":"inside","side":50,"top":75,"inset":5}}"##
        ))
    );
    assert_eq!(
        stringify(&clean_curtain_settings(&want(r##"null"##))),
        stringify(&want(
            r##"{"past":150,"above":100,"end":"floor","below":150,"floorGap":10,"fullness":2,"fabricWidth":1400,"hem":150,"heading":100,"sideHem":50,"hookSpacing":100,"shareGap":300,"pair":false,"blind":{"fit":"inside","side":50,"top":75,"inset":5}}"##
        ))
    );
    assert_eq!(
        stringify(&clean_curtain_settings(&want(r##"{}"##))),
        stringify(&want(
            r##"{"past":150,"above":100,"end":"floor","below":150,"floorGap":10,"fullness":2,"fabricWidth":1400,"hem":150,"heading":100,"sideHem":50,"hookSpacing":100,"shareGap":300,"pair":false,"blind":{"fit":"inside","side":50,"top":75,"inset":5}}"##
        ))
    );
    assert_eq!(
        stringify(&clean_curtain_settings(&want(
            r##"{"past":200,"above":80,"end":"sill","below":120,"floorGap":5,"fullness":2.5,"fabricWidth":1600,"hem":100,"heading":50,"sideHem":40,"hookSpacing":80,"shareGap":0,"pair":true,"blind":{"fit":"over","side":60,"top":90,"inset":10}}"##
        ))),
        stringify(&want(
            r##"{"past":200,"above":80,"end":"sill","below":120,"floorGap":5,"fullness":2.5,"fabricWidth":1600,"hem":100,"heading":50,"sideHem":40,"hookSpacing":80,"shareGap":0,"pair":true,"blind":{"fit":"over","side":60,"top":90,"inset":10}}"##
        ))
    );
    assert_eq!(
        stringify(&clean_curtain_settings(&want(
            r##"{"past":-1,"above":0,"end":"x","fullness":11,"fabricWidth":0,"shareGap":1000000,"blind":{"fit":"x","side":-1,"top":1000000,"inset":0}}"##
        ))),
        stringify(&want(
            r##"{"past":150,"above":0,"end":"floor","below":150,"floorGap":10,"fullness":2,"fabricWidth":1400,"hem":150,"heading":100,"sideHem":50,"hookSpacing":100,"shareGap":300,"pair":false,"blind":{"fit":"inside","side":50,"top":75,"inset":0}}"##
        ))
    );
    assert_eq!(
        stringify(&empty_curtains()),
        stringify(&want(
            r##"{"format":"cadcraft-curtains","version":1,"settings":{"past":150,"above":100,"end":"floor","below":150,"floorGap":10,"fullness":2,"fabricWidth":1400,"hem":150,"heading":100,"sideHem":50,"hookSpacing":100,"shareGap":300,"pair":false,"blind":{"fit":"inside","side":50,"top":75,"inset":5}},"windows":{}}"##
        ))
    );
    assert_eq!(
        stringify(&clean_curtains(&want(r##"null"##))),
        stringify(&want(
            r##"{"doc":{"format":"cadcraft-curtains","version":1,"settings":{"past":150,"above":100,"end":"floor","below":150,"floorGap":10,"fullness":2,"fabricWidth":1400,"hem":150,"heading":100,"sideHem":50,"hookSpacing":100,"shareGap":300,"pair":false,"blind":{"fit":"inside","side":50,"top":75,"inset":5}},"windows":{}},"errors":[]}"##
        ))
    );
    assert_eq!(
        stringify(&clean_curtains(&want(r##"[]"##))),
        stringify(&want(
            r##"{"doc":{"format":"cadcraft-curtains","version":1,"settings":{"past":150,"above":100,"end":"floor","below":150,"floorGap":10,"fullness":2,"fabricWidth":1400,"hem":150,"heading":100,"sideHem":50,"hookSpacing":100,"shareGap":300,"pair":false,"blind":{"fit":"inside","side":50,"top":75,"inset":5}},"windows":{}},"errors":[]}"##
        ))
    );
    assert_eq!(
        stringify(&clean_curtains(&want(r##"{"format":"x"}"##))),
        stringify(&want(
            r##"{"doc":{"format":"cadcraft-curtains","version":1,"settings":{"past":150,"above":100,"end":"floor","below":150,"floorGap":10,"fullness":2,"fabricWidth":1400,"hem":150,"heading":100,"sideHem":50,"hookSpacing":100,"shareGap":300,"pair":false,"blind":{"fit":"inside","side":50,"top":75,"inset":5}},"windows":{}},"errors":[{"code":"format","at":"format"}]}"##
        ))
    );
    assert_eq!(
        stringify(&clean_curtains(&want(
            r##"{"format":"cadcraft-curtains","version":1,"settings":{"past":200},"windows":{"w1":"blind","w2":"both","":"none","kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk":"curtain","w3":"x"}}"##
        ))),
        stringify(&want(
            r##"{"doc":{"format":"cadcraft-curtains","version":1,"settings":{"past":200,"above":100,"end":"floor","below":150,"floorGap":10,"fullness":2,"fabricWidth":1400,"hem":150,"heading":100,"sideHem":50,"hookSpacing":100,"shareGap":300,"pair":false,"blind":{"fit":"inside","side":50,"top":75,"inset":5}},"windows":{"w1":"blind","w2":"both"}},"errors":[{"code":"window","at":""},{"code":"window","at":"kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk"},{"code":"choice","at":"w3"}]}"##
        ))
    );
    let doc = want(
        r##"{"format":"cadcraft-curtains","version":1,"settings":{"past":150,"above":100,"end":"sill","below":120,"floorGap":10,"fullness":2,"fabricWidth":1400,"hem":150,"heading":100,"sideHem":50,"hookSpacing":100,"shareGap":300,"pair":false,"blind":{"fit":"inside","side":50,"top":75,"inset":5}},"windows":{"w1":"curtain","w2":"both","w3":"blind","w4":"none","d1":"curtain"}}"##,
    );
    let settings = doc["settings"].clone();
    let wins = want(
        r##"[{"offset":500,"width":1200,"sill":900,"height":1500},{"offset":0,"width":800,"sill":600,"height":1400},{"offset":2000,"width":1000,"sill":1000,"height":1000},{"offset":3300,"width":600,"sill":800,"height":900}]"##,
    );
    assert_eq!(choice_for(Some(&doc), &want(r##"{"key":"w1"}"##)), "curtain");
    assert_eq!(choice_for(Some(&doc), &want(r##"{"key":"w2"}"##)), "both");
    assert_eq!(choice_for(Some(&doc), &want(r##"{"key":"w4"}"##)), "none");
    assert_eq!(choice_for(Some(&doc), &want(r##"{"key":"zz"}"##)), "curtain");
    assert_eq!(choice_for(Some(&doc), &want(r##"{"key":"zz","door":true}"##)), "none");
    assert_eq!(choice_for(None, &want(r##"{"key":"w1"}"##)), "curtain");
    assert_eq!(
        stringify(&Value::Array(group_rods(&wins, &settings))),
        stringify(&want(
            r##"[{"items":[{"offset":0,"width":800,"sill":600,"height":1400},{"offset":500,"width":1200,"sill":900,"height":1500}],"left":0,"right":1700,"rod":2000,"top":2400,"sill":600},{"items":[{"offset":2000,"width":1000,"sill":1000,"height":1000}],"left":2000,"right":3000,"rod":1300,"top":2000,"sill":1000},{"items":[{"offset":3300,"width":600,"sill":800,"height":900}],"left":3300,"right":3900,"rod":900,"top":1700,"sill":800}]"##
        ))
    );
    let groups = group_rods(&wins, &settings);
    let w0 = wins[0].clone();
    assert_eq!(
        stringify(&curtain_for(&w0, &want(r##"{"height":2700}"##), &settings, None)),
        stringify(&want(
            r##"{"rod":1500,"width":1500,"drop":1600,"hangsTo":900,"rodHeight":2500,"widths":3,"cut":1850,"fabric":5550,"tape":4200,"hooks":43,"panels":1}"##
        ))
    );
    assert_eq!(
        stringify(&curtain_for(&w0, &want(r##"{"height":2000}"##), &settings, Some(2.0))),
        stringify(&want(
            r##"{"rod":1500,"width":1500,"drop":1100,"hangsTo":900,"rodHeight":2000,"widths":4,"cut":1350,"fabric":5400,"tape":5600,"hooks":58,"panels":2}"##
        ))
    );
    assert_eq!(
        stringify(&curtain_for(&groups[0], &want(r##"{"height":2700}"##), &settings, None)),
        stringify(&want(
            r##"{"rod":2000,"width":2000,"drop":1900,"hangsTo":600,"rodHeight":2500,"widths":3,"cut":2150,"fabric":6450,"tape":4200,"hooks":43,"panels":1}"##
        ))
    );
    let mut s_pair = settings.clone();
    s_pair["pair"] = Value::Bool(true);
    let mut s_below = settings.clone();
    s_below["end"] = Value::from("below");
    assert_eq!(
        stringify(&curtain_for(&wins[2], &want(r##"{"height":2700}"##), &s_pair, None)),
        stringify(&want(
            r##"{"rod":1300,"width":1300,"drop":1100,"hangsTo":1000,"rodHeight":2100,"widths":2,"cut":1350,"fabric":2700,"tape":2800,"hooks":30,"panels":2}"##
        ))
    );
    assert_eq!(
        stringify(&curtain_for(&wins[2], &want(r##"{"height":2700}"##), &s_below, None)),
        stringify(&want(
            r##"{"rod":1300,"width":1300,"drop":1220,"hangsTo":880,"rodHeight":2100,"widths":2,"cut":1470,"fabric":2940,"tape":2800,"hooks":29,"panels":1}"##
        ))
    );
    assert_eq!(
        stringify(&curtain_for(&wins[2], &want("{}"), &settings, None)),
        stringify(&want(
            r##"{"rod":1300,"width":1300,"drop":1100,"hangsTo":1000,"rodHeight":2100,"widths":2,"cut":1350,"fabric":2700,"tape":2800,"hooks":29,"panels":1}"##
        ))
    );
    assert_eq!(stringify(&blind_for(&w0, &settings)), stringify(&want(r##"{"width":1190,"drop":1500}"##)));
    let mut s_over = settings.clone();
    s_over["blind"] = want(r##"{"fit":"over","side":50,"top":75,"inset":5}"##);
    assert_eq!(stringify(&blind_for(&w0, &s_over)), stringify(&want(r##"{"width":1300,"drop":1575}"##)));
    assert_eq!(stringify(&blind_for(&want(r##"{"width":8,"height":100}"##), &settings)), stringify(&want(r##"{"width":0,"drop":100}"##)));
    let rooms = want(
        r##"[{"key":"r1","height":2700,"edges":[{"wall":"w1","length":4000,"openings":[{"key":"w1","mark":"W1","offset":500,"width":1200,"sill":900,"height":1500},{"key":"w2","mark":"W2","offset":2000,"width":1000,"sill":1000,"height":1000},{"key":"d1","mark":"D1","offset":3000,"width":900,"sill":0,"height":2100,"door":true},{"mark":"X","offset":0,"width":500,"sill":0,"height":500}]},{"wall":"w2","length":3000,"openings":[{"key":"w3","mark":"W3","offset":100,"width":1500,"sill":800,"height":1200}]}]}]"##,
    );
    assert_eq!(
        stringify(&Value::Array(curtain_rows(&rooms, &doc))),
        stringify(&want(
            r##"[{"room":{"key":"r1","height":2700,"edges":[{"wall":"w1","length":4000,"openings":[{"key":"w1","mark":"W1","offset":500,"width":1200,"sill":900,"height":1500},{"key":"w2","mark":"W2","offset":2000,"width":1000,"sill":1000,"height":1000},{"key":"d1","mark":"D1","offset":3000,"width":900,"sill":0,"height":2100,"door":true},{"mark":"X","offset":0,"width":500,"sill":0,"height":500}]},{"wall":"w2","length":3000,"openings":[{"key":"w3","mark":"W3","offset":100,"width":1500,"sill":800,"height":1200}]}]},"kind":"curtain","windows":[{"key":"w1","mark":"W1","offset":500,"width":1200,"sill":900,"height":1500}],"curtain":{"rod":1500,"width":1500,"drop":1600,"hangsTo":900,"rodHeight":2500,"widths":3,"cut":1850,"fabric":5550,"tape":4200,"hooks":43,"panels":1}},{"room":{"key":"r1","height":2700,"edges":[{"wall":"w1","length":4000,"openings":[{"key":"w1","mark":"W1","offset":500,"width":1200,"sill":900,"height":1500},{"key":"w2","mark":"W2","offset":2000,"width":1000,"sill":1000,"height":1000},{"key":"d1","mark":"D1","offset":3000,"width":900,"sill":0,"height":2100,"door":true},{"mark":"X","offset":0,"width":500,"sill":0,"height":500}]},{"wall":"w2","length":3000,"openings":[{"key":"w3","mark":"W3","offset":100,"width":1500,"sill":800,"height":1200}]}]},"kind":"curtain","windows":[{"key":"w2","mark":"W2","offset":2000,"width":1000,"sill":1000,"height":1000},{"key":"d1","mark":"D1","offset":3000,"width":900,"sill":0,"height":2100,"door":true}],"curtain":{"rod":2200,"width":2200,"drop":2200,"hangsTo":0,"rodHeight":2200,"widths":4,"cut":2450,"fabric":9800,"tape":5600,"hooks":57,"panels":1}},{"room":{"key":"r1","height":2700,"edges":[{"wall":"w1","length":4000,"openings":[{"key":"w1","mark":"W1","offset":500,"width":1200,"sill":900,"height":1500},{"key":"w2","mark":"W2","offset":2000,"width":1000,"sill":1000,"height":1000},{"key":"d1","mark":"D1","offset":3000,"width":900,"sill":0,"height":2100,"door":true},{"mark":"X","offset":0,"width":500,"sill":0,"height":500}]},{"wall":"w2","length":3000,"openings":[{"key":"w3","mark":"W3","offset":100,"width":1500,"sill":800,"height":1200}]}]},"kind":"blind","windows":[{"key":"w2","mark":"W2","offset":2000,"width":1000,"sill":1000,"height":1000}],"blind":{"width":990,"drop":1000}},{"room":{"key":"r1","height":2700,"edges":[{"wall":"w1","length":4000,"openings":[{"key":"w1","mark":"W1","offset":500,"width":1200,"sill":900,"height":1500},{"key":"w2","mark":"W2","offset":2000,"width":1000,"sill":1000,"height":1000},{"key":"d1","mark":"D1","offset":3000,"width":900,"sill":0,"height":2100,"door":true},{"mark":"X","offset":0,"width":500,"sill":0,"height":500}]},{"wall":"w2","length":3000,"openings":[{"key":"w3","mark":"W3","offset":100,"width":1500,"sill":800,"height":1200}]}]},"kind":"blind","windows":[{"key":"w3","mark":"W3","offset":100,"width":1500,"sill":800,"height":1200}],"blind":{"width":1490,"drop":1200}}]"##
        ))
    );
    assert_eq!(stringify(&Value::Array(curtain_rows(&want("[]"), &doc))), stringify(&want(r##"[]"##)));
}
