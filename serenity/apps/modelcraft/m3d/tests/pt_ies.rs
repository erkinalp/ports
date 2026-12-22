//! Oracle from node with ModelCraft's app/render/pt-ies.js at modelcraft-v0.14.0: five synthetic LM-63 files (2002, 1986
//! rotational, 1991 bilateral, 1995 full, TILT=INCLUDE), sixteen refused files with codes and messages, candelaAt,
//! profileGrid and gridLookup on the resulting grids. Canonical JSON dump.
use cc_m3d::pt_ies as I;
use serde_json::{Map, Value, json};

const ORACLE: &str = r#"{candela=[[[n:0.00000000000000000e0,n:0.00000000000000000e0,n:1.00000000000000000e2],[n:0.00000000000000000e0,n:4.50000000000000000e1,n:6.50000000000000000e1],[n:2.25000000000000000e1,n:3.00000000000000000e1,n:6.83333333333333428e1],[n:4.50000000000000000e1,n:0.00000000000000000e0,n:8.00000000000000000e1],[n:4.50000000000000000e1,n:9.00000000000000000e1,n:2.00000000000000000e1],[n:4.50000000000000000e1,n:1.35000000000000000e2,n:5.00000000000000000e1],[n:4.50000000000000000e1,n:1.80000000000000000e2,n:8.00000000000000000e1],[n:4.50000000000000000e1,n:2.70000000000000000e2,n:2.00000000000000000e1],[n:4.50000000000000000e1,n:3.15000000000000000e2,n:5.00000000000000000e1],[n:6.00000000000000000e1,n:4.50000000000000000e1,n:4.16666666666666714e1],[n:9.00000000000000000e1,n:0.00000000000000000e0,n:4.00000000000000000e1],[n:9.00000000000000000e1,n:9.00000000000000000e1,n:1.00000000000000000e1],[n:9.00000000000000000e1,n:3.00000000000000000e2,n:2.00000000000000000e1],[n:1.00000000000000000e2,n:0.00000000000000000e0,n:0.00000000000000000e0],[n:-1.00000000000000000e0,n:0.00000000000000000e0,n:0.00000000000000000e0],[n:0.00000000000000000e0,n:-3.00000000000000000e1,n:7.66666666666666714e1],[n:0.00000000000000000e0,n:3.70000000000000000e2,n:9.22222222222222143e1],[n:9.00000000000000000e1,n:4.50000000000000000e1,n:2.50000000000000000e1]],[[n:0.00000000000000000e0,n:0.00000000000000000e0,n:5.00000000000000000e0],[n:0.00000000000000000e0,n:4.50000000000000000e1,n:5.00000000000000000e0],[n:2.25000000000000000e1,n:3.00000000000000000e1,n:8.75000000000000000e0],[n:4.50000000000000000e1,n:0.00000000000000000e0,n:1.25000000000000000e1],[n:4.50000000000000000e1,n:9.00000000000000000e1,n:1.25000000000000000e1],[n:4.50000000000000000e1,n:1.35000000000000000e2,n:1.25000000000000000e1],[n:4.50000000000000000e1,n:1.80000000000000000e2,n:1.25000000000000000e1],[n:4.50000000000000000e1,n:2.70000000000000000e2,n:1.25000000000000000e1],[n:4.50000000000000000e1,n:3.15000000000000000e2,n:1.25000000000000000e1],[n:6.00000000000000000e1,n:4.50000000000000000e1,n:1.50000000000000000e1],[n:9.00000000000000000e1,n:0.00000000000000000e0,n:7.50000000000000000e0],[n:9.00000000000000000e1,n:9.00000000000000000e1,n:7.50000000000000000e0],[n:9.00000000000000000e1,n:3.00000000000000000e2,n:7.50000000000000000e0],[n:1.00000000000000000e2,n:0.00000000000000000e0,n:5.00000000000000089e0],[n:-1.00000000000000000e0,n:0.00000000000000000e0,n:0.00000000000000000e0],[n:0.00000000000000000e0,n:-3.00000000000000000e1,n:5.00000000000000000e0],[n:0.00000000000000000e0,n:3.70000000000000000e2,n:5.00000000000000000e0],[n:9.00000000000000000e1,n:4.50000000000000000e1,n:7.50000000000000000e0]],[[n:0.00000000000000000e0,n:0.00000000000000000e0,n:2.00000000000000000e0],[n:0.00000000000000000e0,n:4.50000000000000000e1,n:5.00000000000000000e0],[n:2.25000000000000000e1,n:3.00000000000000000e1,n:5.50000000000000000e0],[n:4.50000000000000000e1,n:0.00000000000000000e0,n:5.00000000000000000e0],[n:4.50000000000000000e1,n:9.00000000000000000e1,n:1.10000000000000000e1],[n:4.50000000000000000e1,n:1.35000000000000000e2,n:1.40000000000000000e1],[n:4.50000000000000000e1,n:1.80000000000000000e2,n:1.70000000000000000e1],[n:4.50000000000000000e1,n:2.70000000000000000e2,n:1.10000000000000000e1],[n:4.50000000000000000e1,n:3.15000000000000000e2,n:8.00000000000000000e0],[n:6.00000000000000000e1,n:4.50000000000000000e1,n:9.00000000000000000e0]],[[n:0.00000000000000000e0,n:0.00000000000000000e0,n:1.00000000000000000e1],[n:0.00000000000000000e0,n:4.50000000000000000e1,n:1.75000000000000000e1],[n:2.25000000000000000e1,n:3.00000000000000000e1,n:1.87500000000000000e1],[n:4.50000000000000000e1,n:0.00000000000000000e0,n:1.75000000000000000e1],[n:4.50000000000000000e1,n:9.00000000000000000e1,n:3.25000000000000000e1],[n:4.50000000000000000e1,n:1.35000000000000000e2,n:4.00000000000000000e1],[n:4.50000000000000000e1,n:1.80000000000000000e2,n:4.75000000000000000e1],[n:4.50000000000000000e1,n:2.70000000000000000e2,n:4.75000000000000000e1],[n:4.50000000000000000e1,n:3.15000000000000000e2,n:3.25000000000000000e1],[n:6.00000000000000000e1,n:4.50000000000000000e1,n:2.75000000000000000e1],[n:9.00000000000000000e1,n:0.00000000000000000e0,n:0.00000000000000000e0],[n:9.00000000000000000e1,n:9.00000000000000000e1,n:0.00000000000000000e0],[n:9.00000000000000000e1,n:3.00000000000000000e2,n:0.00000000000000000e0],[n:1.00000000000000000e2,n:0.00000000000000000e0,n:0.00000000000000000e0],[n:-1.00000000000000000e0,n:0.00000000000000000e0,n:0.00000000000000000e0],[n:0.00000000000000000e0,n:-3.00000000000000000e1,n:2.00000000000000000e1],[n:0.00000000000000000e0,n:3.70000000000000000e2,n:1.16666666666666661e1],[n:9.00000000000000000e1,n:4.50000000000000000e1,n:0.00000000000000000e0]]],errors=[{r={code=s:not_ies,message=s:empty,ok=false},text=s:},{r={code=s:not_ies,message=s:no TILT line,ok=false},text=s:IESNA:LM-63-2002
[K] v
1 2 3},{r={code=s:bad_numbers,message=s:not a number: abc,ok=false},text=s:IESNA:LM-63-2002
TILT=NONE
abc},{r={code=s:unsupported,message=s:TILT data in another file,ok=false},text=s:IESNA:LM-63-2002
TILT=LM-63
1 2 3},{r={code=s:bad_numbers,message=s:tilt angle count,ok=false},text=s:IESNA:LM-63-2002
TILT=INCLUDE
1
2.5
1 2 },{r={code=s:unsupported,message=s:photometric type 2 (only type C),ok=false},text=s:TILT=NONE
1 100 1 2 1 2 1 0 0 0
1 1 1
0 },{r={code=s:bad_numbers,message=s:angle counts,ok=false},text=s:TILT=NONE
1 100 1 0 1 1 1 0 0 0
1 1 1
0 },{r={code=s:bad_numbers,message=s:angle counts,ok=false},text=s:TILT=NONE
1 100 1 2.5 1 1 1 0 0 0
1 1 1
},{r={code=s:bad_numbers,message=s:the file ends early,ok=false},text=s:TILT=NONE
1 100 1 2 1 1 1 0 0 0
1 1 1
0 },{r={code=s:bad_numbers,message=s:not a number: x,ok=false},text=s:TILT=NONE
1 100 1 2 1 1 1 0 0 0
1 1 1
0 },{r={code=s:bad_numbers,message=s:vertical angles not increasing,ok=false},text=s:TILT=NONE
1 100 1 3 1 1 1 0 0 0
1 1 1
0 },{r={code=s:bad_numbers,message=s:horizontal angles not increasing,ok=false},text=s:TILT=NONE
1 100 1 2 2 1 1 0 0 0
1 1 1
0 },{r={code=s:bad_numbers,message=s:angles out of range,ok=false},text=s:TILT=NONE
1 100 1 2 1 1 1 0 0 0
1 1 1
-5},{r={code=s:bad_numbers,message=s:angles out of range,ok=false},text=s:TILT=NONE
1 100 1 2 2 1 1 0 0 0
1 1 1
0 },{r={code=s:bad_numbers,message=s:no light in the file,ok=false},text=s:TILT=NONE
1 100 1 2 1 1 1 0 0 0
1 1 1
0 },{r={code=s:bad_numbers,message=s:no light in the file,ok=false},text=s:TILT=NONE
1 100 1 2 1 1 1 0 0 0
1 1 1
0 }],files={ies1={ies={candela=[n:1.00000000000000000e2,n:8.00000000000000000e1,n:4.00000000000000000e1,n:3.00000000000000000e1,n:2.00000000000000000e1,n:1.00000000000000000e1],flux=n:2.64977338505221667e2,format=s:LM-63-2002,horizontal=[n:0.00000000000000000e0,n:9.00000000000000000e1],keywords={LUMCAT=s:L1,MANUFAC=s:ACME,TEST=s:42},lamps=n:1.00000000000000000e0,lumens=n:1.00000000000000000e3,multiplier=n:1.00000000000000000e0,size=[n:5.99999999999999978e-1,n:1.19999999999999996e0,n:1.00000000000000006e-1],type=n:1.00000000000000000e0,units=n:2.00000000000000000e0,vertical=[n:0.00000000000000000e0,n:4.50000000000000000e1,n:9.00000000000000000e1]},ok=true},ies2={ies={candela=[n:5.00000000000000000e0,n:1.00000000000000000e1,n:1.50000000000000000e1,n:0.00000000000000000e0],flux=n:8.33773855688930468e1,format=s:LM-63-1986,horizontal=[n:9.00000000000000000e1],keywords={},lamps=n:2.00000000000000000e0,lumens=n:-1.00000000000000000e0,multiplier=n:5.00000000000000000e-1,size=[n:5.00000000000000000e-1,n:5.00000000000000000e-1,n:5.00000000000000000e-1],type=n:1.00000000000000000e0,units=n:1.00000000000000000e0,vertical=[n:0.00000000000000000e0,n:3.00000000000000000e1,n:6.00000000000000000e1,n:1.20000000000000000e2]},ok=true},ies3={ies={candela=[n:2.00000000000000000e0,n:4.00000000000000000e0,n:6.00000000000000000e0,n:8.00000000000000000e0,n:1.00000000000000000e1,n:1.20000000000000000e1,n:1.40000000000000000e1,n:1.60000000000000000e1,n:1.80000000000000000e1],flux=n:3.33509542275557251e1,format=s:LM-63-1991,horizontal=[n:0.00000000000000000e0,n:9.00000000000000000e1,n:1.80000000000000000e2],keywords={KEY=s:a b,LONG=s:xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx},lamps=n:1.00000000000000000e0,lumens=n:5.00000000000000000e2,multiplier=n:2.00000000000000000e0,size=[n:1.00000000000000006e-1,n:1.00000000000000006e-1,n:1.00000000000000006e-1],type=n:1.00000000000000000e0,units=n:1.00000000000000000e0,vertical=[n:0.00000000000000000e0,n:3.00000000000000000e1,n:6.00000000000000000e1]},ok=true},ies4={ies={candela=[n:1.00000000000000000e1,n:2.00000000000000000e1,n:3.00000000000000000e1,n:4.00000000000000000e1,n:5.00000000000000000e1,n:6.00000000000000000e1],flux=n:1.14793411790826994e2,format=s:LM-63-1995,horizontal=[n:0.00000000000000000e0,n:1.20000000000000000e2,n:2.40000000000000000e2],keywords={},lamps=n:1.00000000000000000e0,lumens=n:5.00000000000000000e2,multiplier=n:1.00000000000000000e0,size=[n:1.00000000000000006e-1,n:1.00000000000000006e-1,n:1.00000000000000006e-1],type=n:1.00000000000000000e0,units=n:1.00000000000000000e0,vertical=[n:0.00000000000000000e0,n:6.00000000000000000e1]},ok=true},ies5={ies={candela=[n:5.00000000000000000e0,n:7.00000000000000000e0],flux=n:3.94160008369814889e1,format=s:LM-63-2002,horizontal=[n:0.00000000000000000e0],keywords={},lamps=n:1.00000000000000000e0,lumens=n:1.00000000000000000e2,multiplier=n:1.00000000000000000e0,size=[n:1.00000000000000006e-1,n:1.00000000000000006e-1,n:1.00000000000000006e-1],type=n:1.00000000000000000e0,units=n:1.00000000000000000e0,vertical=[n:0.00000000000000000e0,n:9.00000000000000000e1]},ok=true}},lookup=[[[n:1.00000000000000000e0,n:0.00000000000000000e0,n:4.50623703002929688e0],[n:7.07099999999999951e-1,n:1.00000000000000000e0,n:1.97707476997829157e0],[n:-1.00000000000000000e0,n:0.00000000000000000e0,n:0.00000000000000000e0],[n:2.00000000000000011e-1,n:3.50000000000000000e0,n:1.97546390523415272e0],[n:9.00000000000000022e-1,n:-5.00000000000000000e-1,n:3.22774436702592782e0],[n:5.00000000000000000e-1,n:6.28318530717958623e0,n:3.01342038313547755e0],[n:5.00000000000000000e-1,n:7.00000000000000000e0,n:2.07954448308631745e0],[n:1.00000000000000000e0,n:0.00000000000000000e0,n:4.50623703002929688e0],[n:0.00000000000000000e0,n:1.50000000000000000e0,n:2.90381342172622681e-1],[n:-2.99999999999999989e-1,n:4.20000000000000018e0,n:0.00000000000000000e0],[n:9.89999999999999991e-1,n:1.00000000000000002e-2,n:4.36936235245468829e0],[n:5.00000000000000000e-1,n:1.00000000000000000e2,n:2.36009640834371792e0]],[[n:1.00000000000000000e0,n:0.00000000000000000e0,n:8.94880831241607666e-1],[n:7.07099999999999951e-1,n:1.00000000000000000e0,n:1.88397345329773724e0],[n:-1.00000000000000000e0,n:0.00000000000000000e0,n:0.00000000000000000e0],[n:2.00000000000000011e-1,n:3.50000000000000000e0,n:1.56507913628294282e0],[n:9.00000000000000022e-1,n:-5.00000000000000000e-1,n:1.40271930253186028e0],[n:5.00000000000000000e-1,n:6.28318530717958623e0,n:2.16262865066528320e0]]],max={MAX_ANGLES=n:4.09600000000000000e3,MAX_TEXT=n:4.19430400000000000e6,MAX_VALUES=n:1.04857600000000000e6},profile=[{at=[n:4.50623703002929688e0,n:4.09312677383422852e0,n:4.50623703002929688e0,n:4.44880914688110352e0,n:2.72597217559814453e0,n:0.00000000000000000e0,n:0.00000000000000000e0],first=[n:4.50623703002929688e0,n:4.09312677383422852e0,n:3.68001627922058105e0,n:3.26690602302551270e0,n:2.85379552841186523e0,n:2.44068527221679688e0,n:2.02757501602172852e0,n:1.61446475982666016e0,n:1.61446475982666016e0,n:2.02757501602172852e0,n:2.44068527221679688e0,n:2.85379552841186523e0,n:3.26690602302551270e0,n:3.68001627922058105e0,n:4.09312677383422852e0,n:4.50623703002929688e0,n:4.50623703002929688e0,n:4.09312677383422852e0,n:3.68001627922058105e0,n:3.26690602302551270e0,n:2.85379552841186523e0,n:2.44068527221679688e0,n:2.02757501602172852e0,n:1.61446475982666016e0],len=n:2.04800000000000000e3,sum=n:1.01659535068368912e6},{at=[n:8.94880831241607666e-1,n:8.94880831241607666e-1,n:8.94880831241607666e-1,n:1.17747485637664795e0,n:1.17747485637664795e0,n:9.18430328369140625e-1,n:0.00000000000000000e0],first=[n:8.94880831241607666e-1,n:8.94880831241607666e-1,n:8.94880831241607666e-1,n:8.94880831241607666e-1,n:8.94880831241607666e-1,n:8.94880831241607666e-1,n:8.94880831241607666e-1,n:8.94880831241607666e-1,n:1.17747485637664795e0,n:1.17747485637664795e0,n:1.17747485637664795e0,n:1.17747485637664795e0,n:1.17747485637664795e0,n:1.17747485637664795e0,n:1.17747485637664795e0,n:1.17747485637664795e0,n:1.46006870269775391e0,n:1.46006870269775391e0,n:1.46006870269775391e0,n:1.46006870269775391e0,n:1.46006870269775391e0,n:1.46006870269775391e0,n:1.46006870269775391e0,n:1.46006870269775391e0],len=n:1.28000000000000000e2,sum=n:4.40300212681293488e3}]}"#;

fn norm_num(x: f64) -> String {
    let x = if x == 0.0 { 0.0 } else { x };
    let s = format!("{x:.17e}");
    let (m, e) = s.split_once('e').unwrap();
    let n: i32 = e.parse().unwrap();
    format!("{m}e{n}")
}
fn canon(v: &Value) -> String {
    match v {
        Value::Null => "null".to_string(),
        Value::Bool(b) => {
            if *b {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        Value::Number(n) => format!("n:{}", norm_num(n.as_f64().unwrap_or(f64::NAN))),
        Value::String(s) => format!("s:{s}"),
        Value::Array(a) => format!("[{}]", a.iter().map(canon).collect::<Vec<_>>().join(",")),
        Value::Object(o) => {
            let mut keys: Vec<&String> = o.keys().collect();
            keys.sort();
            format!("{{{}}}", keys.iter().map(|k| format!("{k}={}", canon(&o[*k]))).collect::<Vec<_>>().join(","))
        }
    }
}
fn ies_json(r: &Result<I::Ies, I::IesError>) -> Value {
    match r {
        Ok(x) => {
            let mut kw = Map::new();
            for (k, v) in &x.keywords {
                kw.insert(k.clone(), json!(v));
            }
            json!({
                "ok": true, "ies": {
                    "format": x.format, "keywords": Value::Object(kw), "lamps": x.lamps, "lumens": x.lumens, "multiplier": x.multiplier,
                    "type": x.ty, "units": x.units, "size": [x.size[0], x.size[1], x.size[2]], "vertical": x.vertical,
                    "horizontal": x.horizontal, "candela": x.candela, "flux": x.flux
                }
            })
        }
        Err(e) => json!({"ok": false, "code": e.code, "message": e.message}),
    }
}
fn first40(t: &str) -> String {
    t.chars().take(40).collect()
}
fn grid_summary(g: &[f32], picks: &[usize]) -> Value {
    let mut s = 0.0f64;
    for i in 0..g.len() {
        s += ((i + 1) as f64) * (g[i] as f64);
    }
    let first: Vec<Value> = g[..24].iter().map(|x| json!(*x as f64)).collect();
    let at: Vec<Value> = picks.iter().map(|&i| json!(g[i] as f64)).collect();
    json!({"len": g.len(), "sum": s, "first": first, "at": at})
}
fn pts() -> Vec<(f64, f64)> {
    vec![
        (0.0, 0.0),
        (0.0, 45.0),
        (22.5, 30.0),
        (45.0, 0.0),
        (45.0, 90.0),
        (45.0, 135.0),
        (45.0, 180.0),
        (45.0, 270.0),
        (45.0, 315.0),
        (60.0, 45.0),
        (90.0, 0.0),
        (90.0, 90.0),
        (90.0, 300.0),
        (100.0, 0.0),
        (-1.0, 0.0),
        (0.0, -30.0),
        (0.0, 370.0),
        (90.0, 45.0),
    ]
}

fn summary() -> Value {
    let ies1 = "IESNA:LM-63-2002\n[TEST] 42\n[MANUFAC] ACME\n[LUMCAT] L1\nTILT=NONE\n1 1000 1 3 2 1 2 0.6 1.2 0.1\n1 1 12\n0 45 90\n0 90\n100 80 40 30 20 10"
        .to_string();
    let ies2 = "TILT=NONE\n2 -1 0.5 4 1 1 1 0.5 0.5 0.5\n1 1 5\n0 30 60 120\n90\n10 20 30 0".to_string();
    let ies3 = format!(
        "IESNA91\n[KEY] a\n[KEY] b\n[LONG] {}\nTILT=NONE\n1 500 2 3 3 1 1 0.1 0.1 0.1\n1 1 3\n0 30 60\n0 90 180\n1 2 3 4 5 6 7 8 9",
        "x".repeat(600)
    );
    let ies4 = "IESNA:LM-63-1995\nTILT=NONE\n1 500 1 2 3 1 1 0.1 0.1 0.1\n1 1 3\n0 60\n0 120 240\n10 20 30 40 50 60".to_string();
    let ies5 = "IESNA:LM-63-2002\nTILT=INCLUDE\n1\n2\n10 20\n0.5 0.6\n1 100 1 2 1 1 1 0.1 0.1 0.1\n1 1 3\n0 90\n0\n5 7".to_string();
    let mut files = Map::new();
    let texts = [("ies1", ies1.clone()), ("ies2", ies2.clone()), ("ies3", ies3.clone()), ("ies4", ies4.clone()), ("ies5", ies5.clone())];
    let mut parsed: Vec<I::Ies> = Vec::new();
    for (k, t) in &texts {
        let r = I::read_ies(t);
        if let Ok(x) = &r {
            parsed.push(x.clone());
        }
        files.insert(k.to_string(), ies_json(&r));
    }
    let errs_text = [
        "".to_string(),
        "IESNA:LM-63-2002\n[K] v\n1 2 3".to_string(),
        "IESNA:LM-63-2002\nTILT=NONE\nabc".to_string(),
        "IESNA:LM-63-2002\nTILT=LM-63\n1 2 3".to_string(),
        "IESNA:LM-63-2002\nTILT=INCLUDE\n1\n2.5\n1 2 1 1 1 1 1 1 1 1 1 1 1 1".to_string(),
        "TILT=NONE\n1 100 1 2 1 2 1 0 0 0\n1 1 1\n0 90\n0\n1 2".to_string(),
        "TILT=NONE\n1 100 1 0 1 1 1 0 0 0\n1 1 1\n0 90\n0\n1 2".to_string(),
        "TILT=NONE\n1 100 1 2.5 1 1 1 0 0 0\n1 1 1\n0 90\n0\n1 2".to_string(),
        "TILT=NONE\n1 100 1 2 1 1 1 0 0 0\n1 1 1\n0 90\n0\n1".to_string(),
        "TILT=NONE\n1 100 1 2 1 1 1 0 0 0\n1 1 1\n0 90\n0\n1 2\n\nx".to_string(),
        "TILT=NONE\n1 100 1 3 1 1 1 0 0 0\n1 1 1\n0 90 90\n0\n1 2 3".to_string(),
        "TILT=NONE\n1 100 1 2 2 1 1 0 0 0\n1 1 1\n0 90\n0 0\n1 2 3 4".to_string(),
        "TILT=NONE\n1 100 1 2 1 1 1 0 0 0\n1 1 1\n-5 90\n0\n1 2".to_string(),
        "TILT=NONE\n1 100 1 2 2 1 1 0 0 0\n1 1 1\n0 90\n0 365\n1 2 3 4".to_string(),
        "TILT=NONE\n1 100 1 2 1 1 1 0 0 0\n1 1 1\n0 90\n0\n0 0".to_string(),
        "TILT=NONE\n1 100 1 2 1 1 1 0 0 0\n1 1 1\n0 90\n0\n-5 0".to_string(),
    ];
    let errors: Vec<Value> = errs_text.iter().map(|t| json!({"text": first40(t), "r": ies_json(&I::read_ies(t))})).collect();
    let (r1, r2, r3, r4) = (&parsed[0], &parsed[1], &parsed[2], &parsed[3]);
    let p = pts();
    let cand1: Vec<Value> = p.iter().map(|&(t, ph)| json!([t, ph, I::candela_at(r1, t, ph)])).collect();
    let cand2: Vec<Value> = p.iter().map(|&(t, ph)| json!([t, ph, I::candela_at(r2, t, ph)])).collect();
    let cand3: Vec<Value> = p[..10].iter().map(|&(t, ph)| json!([t, ph, I::candela_at(r3, t, ph)])).collect();
    let cand4: Vec<Value> = p.iter().map(|&(t, ph)| json!([t, ph, I::candela_at(r4, t, ph)])).collect();
    let g1 = I::profile_grid(r1, 64, 32);
    let g2 = I::profile_grid(r2, 16, 8);
    let profile = json!([grid_summary(&g1, &[0, 1, 31, 32, 100, 1024, 2047]), grid_summary(&g2, &[0, 1, 7, 8, 15, 64, 127]),]);
    let l1: Vec<Value> = [
        (1.0, 0.0),
        (0.7071, 1.0),
        (-1.0, 0.0),
        (0.2, 3.5),
        (0.9, -0.5),
        (0.5, 6.283185307179586),
        (0.5, 7.0),
        (1.0, 0.0),
        (0.0, 1.5),
        (-0.3, 4.2),
        (0.99, 0.01),
        (0.5, 100.0),
    ]
    .iter()
    .map(|&(c, ph)| json!([c, ph, I::grid_lookup(&g1, 64, 32, c, ph)]))
    .collect();
    let l2: Vec<Value> = [(1.0, 0.0), (0.7071, 1.0), (-1.0, 0.0), (0.2, 3.5), (0.9, -0.5), (0.5, 6.283185307179586)]
        .iter()
        .map(|&(c, ph)| json!([c, ph, I::grid_lookup(&g2, 16, 8, c, ph)]))
        .collect();
    let mut o = Map::new();
    o.insert("files".into(), Value::Object(files));
    o.insert("errors".into(), Value::Array(errors));
    o.insert("candela".into(), json!([Value::Array(cand1), Value::Array(cand2), Value::Array(cand3), Value::Array(cand4)]));
    o.insert("profile".into(), profile);
    o.insert("lookup".into(), json!([Value::Array(l1), Value::Array(l2)]));
    o.insert("max".into(), json!({"MAX_ANGLES": I::MAX_ANGLES, "MAX_VALUES": I::MAX_VALUES, "MAX_TEXT": I::MAX_TEXT}));
    Value::Object(o)
}

#[test]
fn pt_ies_oracle() {
    let got = canon(&summary());
    if got != ORACLE {
        let i = got.bytes().zip(ORACLE.bytes()).position(|(a, b)| a != b).unwrap_or(got.len().min(ORACLE.len()));
        let lo = i.saturating_sub(200);
        panic!(
            "pt-ies oracle mismatch at byte {i}:\n got: {}\nwant: {}",
            &got[lo..(i + 300).min(got.len())],
            &ORACLE[lo..(i + 300).min(ORACLE.len())]
        );
    }
}
