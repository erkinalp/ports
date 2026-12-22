//! Oracle from node with app/render/looks.js (cleanSettings, DEFAULTS, applyScene, sceneOf, nightSun, viewHints,
//! defaultScene), app/render/engines.js (cleanEngineId, engineFor, modeFor, isGplEngine, tables) and
//! app/render/keep-copy.js (cleanKeep) at modelcraft-v0.14.0.
use cc_m3d::engines::{
    BUILTIN, ENGINE_KEY, ENGINE_KINDS, FIELD_TYPES, GPL_PROGRAMS, WHERES, clean_engine_id, engine_for, is_gpl_engine, mode_for,
};
use cc_m3d::js::num_str;
use cc_m3d::keep_copy::clean_keep;
use cc_m3d::looks::{SCENE_KEYS, apply_scene, clean_settings, default_scene, night_sun, scene_of, view_hints};
use cc_m3d::pt_pack::{CamPair, Plane, SceneBounds};
use serde_json::{Value, json};

const ORACLE: &str = r###"{"defaults": {"mode": "fast", "minutes": 5, "engine": "", "engineOpts": {}, "size": "view2", "quality": "good", "sky": "clear", "exposure": 0, "edges": false, "ground": true, "sun": null, "looks": {}, "disp": {}, "turbidity": 3, "envRotation": 0, "envExposure": 0, "hdriName": "", "ies": {}, "exposureMode": "slider", "fstop": 8, "shutter": 0.008, "iso": 100, "dof": false, "focus": 0, "blades": 0, "bladeRot": 0, "twoPoint": false, "whiteBalance": 6500, "projection": "normal", "elements": false, "lightMix": false, "denoise": true, "mix": {}, "mixPresets": {}, "post": {"view": "aces", "contrast": 0, "highlights": 0, "bloom": 0, "bloomSize": 0.02, "glare": 0, "streaks": 6, "vignette": 0, "lutName": "", "lutStrength": 1}, "fog": {"on": false, "visibility": 300, "top": 40, "g": 0.5, "color": "#ffffff"}, "volume": {"on": false, "kind": "cloud", "name": "", "dx": 0, "dy": 0, "dz": 0, "size": 0, "yaw": 0, "density": 0.5, "g": 0.3, "color": "#ffffff", "res": 48, "seed": 1}, "adaptive": {"on": false, "noise": 0.02, "min": 16}, "caustics": false}, "clean": {"none": {"mode": "fast", "minutes": 5, "engine": "", "engineOpts": {}, "size": "view2", "quality": "good", "sky": "clear", "exposure": 0, "edges": false, "ground": true, "sun": null, "looks": {}, "disp": {}, "turbidity": 3, "envRotation": 0, "envExposure": 0, "hdriName": "", "ies": {}, "exposureMode": "slider", "fstop": 8, "shutter": 0.008, "iso": 100, "dof": false, "focus": 0, "blades": 0, "bladeRot": 0, "twoPoint": false, "whiteBalance": 6500, "projection": "normal", "elements": false, "denoise": true, "lightMix": false, "mix": {}, "mixPresets": {}, "post": {"view": "aces", "contrast": 0, "highlights": 0, "bloom": 0, "bloomSize": 0.02, "glare": 0, "streaks": 6, "vignette": 0, "lutName": "", "lutStrength": 1}, "fog": {"on": false, "visibility": 300, "top": 40, "g": 0.5, "color": "#ffffff"}, "volume": {"on": false, "kind": "cloud", "name": "", "dx": 0, "dy": 0, "dz": 0, "size": 0, "yaw": 0, "density": 0.5, "g": 0.3, "color": "#ffffff", "res": 48, "seed": 1}, "adaptive": {"on": false, "noise": 0.02, "min": 16}, "caustics": false}, "empty": {"mode": "fast", "minutes": 5, "engine": "", "engineOpts": {}, "size": "view2", "quality": "good", "sky": "clear", "exposure": 0, "edges": false, "ground": true, "sun": null, "looks": {}, "disp": {}, "turbidity": 3, "envRotation": 0, "envExposure": 0, "hdriName": "", "ies": {}, "exposureMode": "slider", "fstop": 8, "shutter": 0.008, "iso": 100, "dof": false, "focus": 0, "blades": 0, "bladeRot": 0, "twoPoint": false, "whiteBalance": 6500, "projection": "normal", "elements": false, "denoise": true, "lightMix": false, "mix": {}, "mixPresets": {}, "post": {"view": "aces", "contrast": 0, "highlights": 0, "bloom": 0, "bloomSize": 0.02, "glare": 0, "streaks": 6, "vignette": 0, "lutName": "", "lutStrength": 1}, "fog": {"on": false, "visibility": 300, "top": 40, "g": 0.5, "color": "#ffffff"}, "volume": {"on": false, "kind": "cloud", "name": "", "dx": 0, "dy": 0, "dz": 0, "size": 0, "yaw": 0, "density": 0.5, "g": 0.3, "color": "#ffffff", "res": 48, "seed": 1}, "adaptive": {"on": false, "noise": 0.02, "min": 16}, "caustics": false}, "full": {"mode": "hq", "minutes": 15, "engine": "pt", "engineOpts": {"pt": {"samples": 64, "note": "hithere", "flag": true}}, "size": "square", "quality": "best", "sky": "dusk", "exposure": 1.3, "edges": true, "ground": false, "sun": {"month": 2, "day": 29, "hour": 6.25}, "looks": {"default": "glass", "#aabbcc": "glossy"}, "disp": {"default": "diamond", "#00ff00": "own:55.3"}, "turbidity": 6, "envRotation": 34, "envExposure": 1.5, "hdriName": "sky.hdr", "ies": {"a": {"file": "a.ies", "text": "IESNA:LM-63-2002\nTILT=NONE\n1 1000 1 2 1 1 1 0 0 0\n1 1 1\n0 90\n0\n100 50\n"}, "b": {"file": "b.ies", "text": "bad"}}, "exposureMode": "camera", "fstop": 2.8, "shutter": 0.004, "iso": 1600, "dof": true, "focus": 12.35, "blades": 7, "bladeRot": 46, "twoPoint": true, "whiteBalance": 6500, "projection": "cube", "elements": true, "denoise": false, "lightMix": true, "mix": {"lamp:a": {"on": false, "color": "#aabbcc", "stops": 2.3}, "sky": {"on": true, "color": "#ffffff", "stops": 6}}, "mixPresets": {"My Mix": {"lamp:a": {"on": true, "color": "#112233", "stops": -1.3}}}, "post": {"view": "agx", "contrast": 0.13, "highlights": 0, "bloom": 1, "bloomSize": 0.05, "glare": 0, "streaks": 8, "vignette": 0, "lutName": "lut", "lutStrength": 0.55}, "fog": {"on": true, "visibility": 123, "top": 12.3, "g": 0.35, "color": "#abcdef"}, "volume": {"on": true, "kind": "plume", "name": "cloud", "dx": 1.23, "dy": -2, "dz": 0.01, "size": 3.01, "yaw": -46, "density": 0.123, "g": -0.35, "color": "#00ff00", "res": 64, "seed": 8}, "adaptive": {"on": true, "noise": 0.023, "min": 16}, "caustics": true, "keepCopy": {"file": "C:tmpout.glb", "format": "usd", "when": "pause", "secs": 33}}, "untrusted": {"mode": "fast", "minutes": 5, "engine": "", "engineOpts": {"pt": {"ok": 1, "num": 2.5}}, "size": "view2", "quality": "good", "sky": "clear", "exposure": 3, "edges": false, "ground": true, "sun": {"month": 12, "day": 1, "hour": 1}, "looks": {}, "disp": {"default": "own:10", "#ffffff": "own:100"}, "turbidity": 10, "envRotation": -180, "envExposure": 5, "hdriName": "", "ies": {}, "exposureMode": "slider", "fstop": 2.8, "shutter": 0.25, "iso": 400, "dof": false, "focus": 0, "blades": 0, "bladeRot": 0, "twoPoint": false, "whiteBalance": 12000, "projection": "normal", "elements": false, "denoise": true, "lightMix": false, "mix": {}, "mixPresets": {}, "post": {"view": "aces", "contrast": 0, "highlights": 0, "bloom": 0, "bloomSize": 0.1, "glare": 0, "streaks": 6, "vignette": 0, "lutName": "", "lutStrength": 1}, "fog": {"on": false, "visibility": 300, "top": 40, "g": 0.5, "color": "#ffffff"}, "volume": {"on": false, "kind": "cloud", "name": "", "dx": 0, "dy": 0, "dz": 0, "size": 0, "yaw": 0, "density": 0.5, "g": 0.3, "color": "#ffffff", "res": 48, "seed": 1}, "adaptive": {"on": false, "noise": 0.2, "min": 256}, "caustics": false}, "sunOverflow": {"mode": "fast", "minutes": 5, "engine": "", "engineOpts": {}, "size": "view2", "quality": "good", "sky": "clear", "exposure": 0, "edges": false, "ground": true, "sun": {"month": 2, "day": 29, "hour": 1.25}, "looks": {}, "disp": {}, "turbidity": 3, "envRotation": 0, "envExposure": 0, "hdriName": "", "ies": {}, "exposureMode": "slider", "fstop": 8, "shutter": 0.008, "iso": 100, "dof": false, "focus": 0, "blades": 0, "bladeRot": 0, "twoPoint": false, "whiteBalance": 6500, "projection": "normal", "elements": false, "denoise": true, "lightMix": false, "mix": {}, "mixPresets": {}, "post": {"view": "aces", "contrast": 0, "highlights": 0, "bloom": 0, "bloomSize": 0.02, "glare": 0, "streaks": 6, "vignette": 0, "lutName": "", "lutStrength": 1}, "fog": {"on": false, "visibility": 300, "top": 40, "g": 0.5, "color": "#ffffff"}, "volume": {"on": false, "kind": "cloud", "name": "", "dx": 0, "dy": 0, "dz": 0, "size": 0, "yaw": 0, "density": 0.5, "g": 0.3, "color": "#ffffff", "res": 48, "seed": 1}, "adaptive": {"on": false, "noise": 0.02, "min": 16}, "caustics": false}, "keep": [{"file": "C:tmpout.glb", "format": "usd", "when": "pause", "secs": 33}, {"file": "x.glb", "format": "glb", "when": "save", "secs": 13}, {"file": "x", "format": "glb", "when": "save", "secs": 20}, null, null, {"file": "abc.usd", "format": "usd", "when": "pause", "secs": 5}]}, "nightSun": [{"month": 12, "day": 21, "hour": 0}, {"month": 6, "day": 21, "hour": 0}, {"month": 12, "day": 21, "hour": 0}], "apply": {"exterior": {"mode": "fast", "minutes": 5, "engine": "", "engineOpts": {}, "size": "view2", "quality": "good", "sky": "clear", "exposure": 0, "edges": false, "ground": true, "sun": null, "looks": {}, "disp": {}, "turbidity": 3, "envRotation": 0, "envExposure": 0, "hdriName": "", "ies": {}, "exposureMode": "slider", "fstop": 8, "shutter": 0.008, "iso": 100, "dof": false, "focus": 0, "blades": 0, "bladeRot": 0, "twoPoint": false, "whiteBalance": 6500, "projection": "normal", "elements": false, "denoise": true, "lightMix": false, "mix": {}, "mixPresets": {}, "post": {"view": "aces", "contrast": 0, "highlights": 0, "bloom": 0, "bloomSize": 0.02, "glare": 0, "streaks": 6, "vignette": 0, "lutName": "", "lutStrength": 1}, "fog": {"on": false, "visibility": 300, "top": 40, "g": 0.5, "color": "#ffffff"}, "volume": {"on": false, "kind": "cloud", "name": "", "dx": 0, "dy": 0, "dz": 0, "size": 0, "yaw": 0, "density": 0.5, "g": 0.3, "color": "#ffffff", "res": 48, "seed": 1}, "adaptive": {"on": false, "noise": 0.02, "min": 16}, "caustics": false}, "interior": {"mode": "fast", "minutes": 5, "engine": "", "engineOpts": {}, "size": "view2", "quality": "good", "sky": "overcast", "exposure": 0.5, "edges": false, "ground": true, "sun": null, "looks": {"default": "metal"}, "disp": {}, "turbidity": 3, "envRotation": 0, "envExposure": 0, "hdriName": "", "ies": {}, "exposureMode": "slider", "fstop": 8, "shutter": 0.008, "iso": 100, "dof": false, "focus": 0, "blades": 0, "bladeRot": 0, "twoPoint": false, "whiteBalance": 6500, "projection": "normal", "elements": false, "denoise": true, "lightMix": false, "mix": {}, "mixPresets": {}, "post": {"view": "aces", "contrast": 0, "highlights": 0, "bloom": 0, "bloomSize": 0.02, "glare": 0, "streaks": 6, "vignette": 0, "lutName": "", "lutStrength": 1}, "fog": {"on": false, "visibility": 300, "top": 40, "g": 0.5, "color": "#ffffff"}, "volume": {"on": false, "kind": "cloud", "name": "", "dx": 0, "dy": 0, "dz": 0, "size": 0, "yaw": 0, "density": 0.5, "g": 0.3, "color": "#ffffff", "res": 48, "seed": 1}, "adaptive": {"on": false, "noise": 0.02, "min": 16}, "caustics": false}, "section": {"mode": "fast", "minutes": 5, "engine": "", "engineOpts": {}, "size": "view2", "quality": "good", "sky": "white", "exposure": 0, "edges": true, "ground": false, "sun": null, "looks": {}, "disp": {}, "turbidity": 3, "envRotation": 0, "envExposure": 0, "hdriName": "", "ies": {}, "exposureMode": "slider", "fstop": 8, "shutter": 0.008, "iso": 100, "dof": false, "focus": 0, "blades": 0, "bladeRot": 0, "twoPoint": false, "whiteBalance": 6500, "projection": "normal", "elements": false, "denoise": true, "lightMix": false, "mix": {}, "mixPresets": {}, "post": {"view": "aces", "contrast": 0, "highlights": 0, "bloom": 0, "bloomSize": 0.02, "glare": 0, "streaks": 6, "vignette": 0, "lutName": "", "lutStrength": 1}, "fog": {"on": false, "visibility": 300, "top": 40, "g": 0.5, "color": "#ffffff"}, "volume": {"on": false, "kind": "cloud", "name": "", "dx": 0, "dy": 0, "dz": 0, "size": 0, "yaw": 0, "density": 0.5, "g": 0.3, "color": "#ffffff", "res": 48, "seed": 1}, "adaptive": {"on": false, "noise": 0.02, "min": 16}, "caustics": false}, "nightN": {"mode": "fast", "minutes": 5, "engine": "", "engineOpts": {}, "size": "view2", "quality": "good", "sky": "clear", "exposure": 1, "edges": false, "ground": true, "sun": {"month": 12, "day": 21, "hour": 0}, "looks": {}, "disp": {}, "turbidity": 3, "envRotation": 0, "envExposure": 0, "hdriName": "", "ies": {}, "exposureMode": "slider", "fstop": 8, "shutter": 0.008, "iso": 100, "dof": false, "focus": 0, "blades": 0, "bladeRot": 0, "twoPoint": false, "whiteBalance": 6500, "projection": "normal", "elements": false, "denoise": true, "lightMix": false, "mix": {}, "mixPresets": {}, "post": {"view": "aces", "contrast": 0, "highlights": 0, "bloom": 0, "bloomSize": 0.02, "glare": 0, "streaks": 6, "vignette": 0, "lutName": "", "lutStrength": 1}, "fog": {"on": false, "visibility": 300, "top": 40, "g": 0.5, "color": "#ffffff"}, "volume": {"on": false, "kind": "cloud", "name": "", "dx": 0, "dy": 0, "dz": 0, "size": 0, "yaw": 0, "density": 0.5, "g": 0.3, "color": "#ffffff", "res": 48, "seed": 1}, "adaptive": {"on": false, "noise": 0.02, "min": 16}, "caustics": false}, "nightS": {"mode": "fast", "minutes": 5, "engine": "", "engineOpts": {}, "size": "view2", "quality": "good", "sky": "clear", "exposure": 1, "edges": false, "ground": true, "sun": {"month": 6, "day": 21, "hour": 0}, "looks": {}, "disp": {}, "turbidity": 3, "envRotation": 0, "envExposure": 0, "hdriName": "", "ies": {}, "exposureMode": "slider", "fstop": 8, "shutter": 0.008, "iso": 100, "dof": false, "focus": 0, "blades": 0, "bladeRot": 0, "twoPoint": false, "whiteBalance": 6500, "projection": "normal", "elements": false, "denoise": true, "lightMix": false, "mix": {}, "mixPresets": {}, "post": {"view": "aces", "contrast": 0, "highlights": 0, "bloom": 0, "bloomSize": 0.02, "glare": 0, "streaks": 6, "vignette": 0, "lutName": "", "lutStrength": 1}, "fog": {"on": false, "visibility": 300, "top": 40, "g": 0.5, "color": "#ffffff"}, "volume": {"on": false, "kind": "cloud", "name": "", "dx": 0, "dy": 0, "dz": 0, "size": 0, "yaw": 0, "density": 0.5, "g": 0.3, "color": "#ffffff", "res": 48, "seed": 1}, "adaptive": {"on": false, "noise": 0.02, "min": 16}, "caustics": false}, "unknown": {"mode": "fast", "minutes": 5, "engine": "", "engineOpts": {}, "size": "view2", "quality": "good", "sky": "dusk", "exposure": 0, "edges": false, "ground": true, "sun": null, "looks": {}, "disp": {}, "turbidity": 3, "envRotation": 0, "envExposure": 0, "hdriName": "", "ies": {}, "exposureMode": "slider", "fstop": 8, "shutter": 0.008, "iso": 100, "dof": false, "focus": 0, "blades": 0, "bladeRot": 0, "twoPoint": false, "whiteBalance": 6500, "projection": "normal", "elements": false, "denoise": true, "lightMix": false, "mix": {}, "mixPresets": {}, "post": {"view": "aces", "contrast": 0, "highlights": 0, "bloom": 0, "bloomSize": 0.02, "glare": 0, "streaks": 6, "vignette": 0, "lutName": "", "lutStrength": 1}, "fog": {"on": false, "visibility": 300, "top": 40, "g": 0.5, "color": "#ffffff"}, "volume": {"on": false, "kind": "cloud", "name": "", "dx": 0, "dy": 0, "dz": 0, "size": 0, "yaw": 0, "density": 0.5, "g": 0.3, "color": "#ffffff", "res": 48, "seed": 1}, "adaptive": {"on": false, "noise": 0.02, "min": 16}, "caustics": false}}, "sceneOf": ["exterior", "exterior", "interior", "section", "night", "", "exterior", "", ""], "viewHints": [{"section": true, "inside": true}, {"section": false, "inside": false}, {"section": false, "inside": false}, {"section": false, "inside": false}, {"section": false, "inside": false}, {"section": true, "inside": false}], "defaultScene": ["section", "interior", "exterior", "exterior"], "engineIds": [["fast", "fast"], ["pt", "pt"], ["my.engine-1", "my.engine-1"], ["Bad", ""], ["", ""], ["a", "a"], ["aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"], ["aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", ""], [" open.blender", ""], ["x\u0001", ""]], "engineFor": ["fast", "fast", "pt", "fast", "my.engine", "pt"], "modeFor": [["fast", "fast"], ["pt", "hq"], ["my.engine", "hq"], ["", "hq"]], "gpl": [["blender", true], ["open.blender", true], ["my-addon.Blender", true], ["fast", false], ["blender.x", false], ["", false]], "dims": [0, ["fast", "pt"], ["internal", "render", "link", "open"], ["web", "studio"], ["select", "number", "check", "text"], "cc-render:engine", ["blender"]], "inputs": {"full": {"mode": "hq", "minutes": 15, "engine": "pt", "engineOpts": {"pt": {"samples": 64, "note": "hi\u0001there", "flag": true, "bad": [1], "bad key": 1}}, "size": "square", "quality": "best", "sky": "dusk", "exposure": 1.26, "edges": true, "ground": false, "sun": {"month": 2, "day": 31, "hour": 6.24}, "looks": {"default": "glass", "#ABC": "glossy", "brick-red": "metal", "#123456": "nope"}, "disp": {"default": "diamond", "#00ff00": "own:55.25", "#000000": "none", "#111111": "own:101"}, "turbidity": 5.76, "envRotation": 33.6, "envExposure": 1.26, "hdriName": "sky\u0002.hdr", "ies": {"a": {"file": "a.ies", "text": "IESNA:LM-63-2002\nTILT=NONE\n1 1000 1 2 1 1 1 0 0 0\n1 1 1\n0 90\n0\n100 50\n"}, "b": {"file": "b.ies", "text": "bad"}}, "exposureMode": "camera", "fstop": 2.9, "shutter": 0.005, "iso": 1200, "dof": true, "focus": 12.345, "blades": 7, "bladeRot": 45.6, "twoPoint": true, "whiteBalance": 6540, "projection": "cube", "elements": true, "lightMix": true, "denoise": false, "mix": {"lamp:a": {"on": false, "color": "#AABBCC", "stops": 2.34}, "sky": {"color": "bad", "stops": 99}}, "mixPresets": {" My Mix ": {"lamp:a": {"on": true, "color": "#112233", "stops": -1.26}}, "": {}}, "post": {"view": "agx", "contrast": 0.126, "bloom": 1.5, "bloomSize": 0.05, "streaks": 8, "lutName": "l\u0001ut", "lutStrength": 0.55}, "fog": {"on": true, "visibility": 123.4, "top": 12.34, "g": 0.33, "color": "#ABCDEF"}, "volume": {"on": true, "kind": "plume", "name": "c\u0003loud", "dx": 1.234, "dy": -2, "dz": 0.005, "size": 3.005, "yaw": -45.6, "density": 0.1234, "g": -0.333, "color": "#00ff00", "res": 64, "seed": 7.6}, "adaptive": {"on": true, "noise": 0.0234, "min": 17}, "caustics": true, "keepCopy": {"file": "C:\\tmp\\out\u0001.glb", "format": "usd", "when": "pause", "secs": 33.4}}, "untrusted": {"mode": "nope", "minutes": 7, "engine": "Bad Engine", "engineOpts": {"bad id": {"a": 1}, "fast": "nope", "pt": {"ok": 1, "num": 2.5, "bad": null}}, "size": "huge", "quality": "ultra", "sky": "night", "exposure": 9, "edges": 1, "ground": 0, "turbidity": 99, "envRotation": -999, "envExposure": 9, "hdriName": 42, "exposureMode": "other", "fstop": 3, "shutter": 0.3, "iso": 333, "focus": -4, "blades": 4, "bladeRot": -9, "whiteBalance": 99999, "projection": "wide", "denoise": 0, "sun": {"month": 13, "day": 1, "hour": 1}, "looks": [], "disp": {"default": "own:10", "#fff": "own:100"}, "ies": {"": {"text": "x"}, "ok": {"text": 5}}, "mix": [], "mixPresets": [], "post": {"view": "x", "streaks": 5, "bloomSize": 9}, "fog": "x", "volume": [], "adaptive": {"on": 1, "min": 1000, "noise": 5}, "keepCopy": {"file": "", "format": "x", "when": "x", "secs": 1000}, "caustics": "yes"}, "sunOverflow": {"sun": {"month": 2, "day": 31, "hour": 1.125}}, "keep": {"file": "C:\\tmp\\out\u0001.glb", "format": "usd", "when": "pause", "secs": 33.4}}}"###;

fn num_key(x: f64) -> String {
    if x.is_nan() {
        "NaN".into()
    } else if x.is_infinite() {
        if x > 0.0 { "Inf".into() } else { "-Inf".into() }
    } else {
        num_str(x)
    }
}
fn canon(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(b) => format!("b:{b}"),
        Value::Number(n) => format!("n:{}", num_key(n.as_f64().unwrap_or(f64::NAN))),
        Value::String(s) => format!("s{}:{}", s.chars().count(), s),
        Value::Array(a) => format!("[{}]", a.iter().map(canon).collect::<Vec<_>>().join(",")),
        Value::Object(o) => {
            let mut keys: Vec<&String> = o.keys().collect();
            keys.sort();
            format!("{{{}}}", keys.iter().map(|k| format!("{}={}", k, canon(&o[*k]))).collect::<Vec<_>>().join(","))
        }
    }
}
fn eq(name: &str, got: Value, exp: &Value) {
    let (g, e) = (canon(&got), canon(exp));
    if g != e {
        let i = g.bytes().zip(e.bytes()).position(|(a, b)| a != b).unwrap_or(g.len().min(e.len()));
        let lo = i.saturating_sub(200);
        panic!("{name} mismatch at {i}:\n got: {}\nwant: {}", &g[lo..(i + 300).min(g.len())], &e[lo..(i + 300).min(e.len())]);
    }
}

#[test]
fn looks_scenes_oracle() {
    let all: Value = serde_json::from_str(ORACLE).unwrap();
    // cleanSettings: none, empty, full, untrusted, sun overflow
    eq("clean.none", clean_settings(None), &all["clean"]["none"]);
    eq("clean.empty", clean_settings(Some(&json!({}))), &all["clean"]["empty"]);
    eq("defaults", clean_settings(None), &all["defaults"]);
    eq("clean.full", clean_settings(Some(&all["inputs"]["full"])), &all["clean"]["full"]);
    eq("clean.untrusted", clean_settings(Some(&all["inputs"]["untrusted"])), &all["clean"]["untrusted"]);
    eq("clean.sunOverflow", clean_settings(Some(&all["inputs"]["sunOverflow"])), &all["clean"]["sunOverflow"]);
    // cleanKeep
    let keep = vec![
        clean_keep(Some(&all["inputs"]["keep"])),
        clean_keep(Some(&json!({"file": "x.glb", "secs": "12.6"}))),
        clean_keep(Some(&json!({"file": "x", "secs": "abc"}))),
        clean_keep(Some(&Value::Null)),
        clean_keep(Some(&json!([]))),
        clean_keep(Some(&json!({"file": "/a/b/c.usd", "format": "usd", "when": "pause", "secs": 2}))),
    ];
    eq("cleanKeep", Value::Array(keep.into_iter().map(|v| v.unwrap_or(Value::Null)).collect()), &all["clean"]["keep"].clone());
    // nightSun and applyScene / sceneOf
    eq("nightSun", json!([night_sun(0.0), night_sun(-33.0), night_sun(40.0)]), &all["nightSun"]);
    assert_eq!(SCENE_KEYS.to_vec(), vec!["exterior", "interior", "section", "night"]);
    eq(
        "apply.exterior",
        apply_scene("exterior", Some(&json!({"sky": "dusk", "exposure": 2, "custom": 1})), 0.0),
        &all["apply"]["exterior"],
    );
    eq("apply.interior", apply_scene("interior", Some(&json!({"looks": {"default": "metal"}})), 0.0), &all["apply"]["interior"]);
    eq("apply.section", apply_scene("section", Some(&json!({})), 0.0), &all["apply"]["section"]);
    eq("apply.nightN", apply_scene("night", Some(&json!({})), 40.0), &all["apply"]["nightN"]);
    eq("apply.nightS", apply_scene("night", Some(&json!({})), -33.0), &all["apply"]["nightS"]);
    eq("apply.unknown", apply_scene("nope", Some(&json!({"sky": "dusk"})), 0.0), &all["apply"]["unknown"]);
    let cases = [
        scene_of(Some(&json!({}))),
        scene_of(Some(&all["apply"]["exterior"])),
        scene_of(Some(&all["apply"]["interior"])),
        scene_of(Some(&all["apply"]["section"])),
        scene_of(Some(&all["apply"]["nightN"])),
        scene_of(Some(
            &json!({"sky": "clear", "exposure": 0, "ground": true, "edges": false, "quality": "good", "sun": {"month": 6, "day": 21, "hour": 0}}),
        )),
        scene_of(Some(&json!({"sky": "clear", "exposure": 0, "ground": true, "edges": false, "quality": "good", "sun": null}))),
        scene_of(Some(&json!({"sky": "clear", "exposure": 0.5}))),
        scene_of(Some(&json!({"sky": "overcast", "exposure": 0.5, "sun": {"month": 12, "day": 21, "hour": 0}}))),
    ];
    eq("sceneOf", json!(cases), &all["sceneOf"]);
    // viewHints / defaultScene
    let b = SceneBounds { min: [0.0, 0.0, 0.0], max: [1.0, 1.0, 1.0] };
    let persp = CamPair {
        world: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.5, 0.5, 0.5, 1.0],
        proj: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, -1.0, -1.0, 0.0, 0.0, -0.2, 0.0],
    };
    let far = CamPair { world: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 2.0, 0.5, 0.5, 1.0], ..persp };
    let ortho = CamPair { proj: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, -0.002, 0.0, 0.0, 0.0, -0.2, 1.0], ..persp };
    let h1 = view_hints(Some(&[Plane { n: [0.0, 0.0, 1.0], d: 0.0 }, Plane { n: [1.0, 0.0, 0.0], d: 0.0 }]), Some(&persp), Some(&b));
    let h2 = view_hints(Some(&[]), Some(&far), Some(&b));
    let h3 = view_hints(None, Some(&ortho), Some(&b));
    let h4 = view_hints(None, None, None);
    let h5 = view_hints(None, None, None);
    let h6 = view_hints(Some(&[Plane { n: [0.0, 0.0, 1.0], d: 0.0 }]), None, None);
    let wh: Vec<Value> = all["viewHints"].as_array().unwrap().iter().map(|o| json!([o["section"], o["inside"]])).collect();
    eq("viewHints", json!([[h1.0, h1.1], [h2.0, h2.1], [h3.0, h3.1], [h4.0, h4.1], [h5.0, h5.1], [h6.0, h6.1]]), &Value::Array(wh));
    eq(
        "defaultScene",
        json!([default_scene(true, true), default_scene(false, true), default_scene(false, false), default_scene(false, false)]),
        &all["defaultScene"],
    );
    // engines helpers
    let ids: Vec<Value> = all["engineIds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            let s = e[0].as_str().unwrap();
            json!([s, clean_engine_id(Some(&Value::String(s.to_string())))])
        })
        .collect();
    eq("engineIds", Value::Array(ids), &all["engineIds"].clone());
    eq(
        "engineFor",
        json!([
            engine_for(None),
            engine_for(Some(&json!({}))),
            engine_for(Some(&json!({"mode": "hq"}))),
            engine_for(Some(&json!({"mode": "hq", "engine": "fast"}))),
            engine_for(Some(&json!({"engine": "my.engine"}))),
            engine_for(Some(&json!({"engine": "BAD", "mode": "hq"})))
        ]),
        &all["engineFor"],
    );
    eq(
        "modeFor",
        json!([["fast", mode_for("fast")], ["pt", mode_for("pt")], ["my.engine", mode_for("my.engine")], ["", mode_for("")]]),
        &all["modeFor"],
    );
    let gpl: Vec<Value> = all["gpl"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            let s = e[0].as_str().unwrap();
            json!([s, is_gpl_engine(s)])
        })
        .collect();
    eq("gpl", Value::Array(gpl), &all["gpl"].clone());
    eq("dims", json!([0, BUILTIN, ENGINE_KINDS, WHERES, FIELD_TYPES, ENGINE_KEY, GPL_PROGRAMS]), &all["dims"]);
}
