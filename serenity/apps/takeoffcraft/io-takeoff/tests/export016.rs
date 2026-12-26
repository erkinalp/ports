//! TakeoffCraft export 0.16.0 (TAK-003): `app/export.js` at tag `takeoffcraft-v0.16.0` run under Node 26.
//! Every expected value below (the CSV text, the Estimate worksheet rows, the Bid leveling worksheet, the sign-off
//! lines) is the JS module's own output for the same state and estimate; the states are the JS test states verbatim.

mod common;
use common::*;

use cc_io_takeoff::export as e;
use cc_io_takeoff::xlsx::Stamp;
use cc_takeoff::jv;
use cc_takeoff::model::{self, Estimate};
use serde_json::{Value, json};

fn parse(s: &str) -> Value {
    serde_json::from_str(s).unwrap()
}

fn est_from(v: &Value) -> Estimate {
    Estimate {
        rows: v["rows"].as_array().cloned().unwrap_or_default(),
        mat_total: v["matTotal"].as_f64().unwrap_or(0.0),
        lab_total: v["labTotal"].as_f64().unwrap_or(0.0),
        total: v["total"].as_f64().unwrap_or(0.0),
        errors: v["errors"].as_f64().unwrap_or(0.0),
        unscaled: v["unscaled"].as_f64().unwrap_or(0.0),
        incomplete: v["incomplete"].as_bool().unwrap_or(false),
        hours: v["hours"].as_f64().unwrap_or(0.0),
        worker_hours: v["workerHours"].as_f64().unwrap_or(0.0),
        days: v["days"].as_f64().unwrap_or(0.0),
        no_rate: v["noRate"].as_f64().unwrap_or(0.0) as usize,
    }
}

const STATE_A: &str = r##"{"name":"Takeoff","files":[],"sheets":{},"marks":[],"areas":[],"groups":[],"notes":[],"bids":[],"awards":[],"items":[{"id":"i1","name":"Wall","type":"linear","unit":"LF","csi":"09 21 16","components":[],"conds":[]},{"id":"i2","name":"Outlets","type":"count","unit":"EA","csi":"26 27 26","components":[],"conds":[]},{"id":"i3","name":"Trim","type":"count","unit":"EA","csi":"","components":[],"conds":[]}],"seq":3}"##;
const EST_A: &str = r##"{"rows":[{"kind":"component","itemId":"i1","compId":"c1","name":"Broken","unit":"EA","error":"The formula divides by zero.","waste":0,"mat":100,"lab":0},{"kind":"item","itemId":"i1","name":"Wall","unit":"LF","type":"linear","qty":10,"waste":500,"qtyW":10.5,"mat":25000,"lab":15000,"matExt":26250,"labExt":15750,"total":42000,"marks":2,"wallArea":{"value":120.5,"unit":"SF","gross":130.25,"deductions":9.75,"junctions":3.2,"head":2.5}},{"kind":"item","itemId":"i1","name":"Plain wall","unit":"LF","type":"linear","qty":10,"waste":500,"qtyW":10.5,"mat":25000,"lab":15000,"matExt":26250,"labExt":15750,"total":42000,"marks":2,"wallArea":{"value":80,"unit":"SF","gross":80,"deductions":0,"junctions":0,"head":0}},{"kind":"item","itemId":"i1","name":"Head only","unit":"LF","type":"linear","qty":10,"waste":500,"qtyW":10.5,"mat":25000,"lab":15000,"matExt":26250,"labExt":15750,"total":42000,"marks":2,"wallArea":{"value":50,"unit":"SF","gross":50,"deductions":0,"junctions":0,"head":1.234}},{"kind":"item","itemId":"i1","name":"Junc only","unit":"LF","type":"linear","qty":10,"waste":500,"qtyW":10.5,"mat":25000,"lab":15000,"matExt":26250,"labExt":15750,"total":42000,"marks":2,"wallArea":{"value":60,"unit":"SF","gross":60,"deductions":0,"junctions":4.567,"head":0}},{"kind":"item","itemId":"i3","name":"Trim","unit":"EA","type":"count","qty":3,"waste":500,"qtyW":3,"mat":0,"lab":0,"matExt":0,"labExt":0,"total":0,"marks":2,"noRate":true},{"kind":"item","itemId":"i2","name":"Outlets","unit":"EA","type":"count","qty":4,"waste":500,"qtyW":4,"mat":25000,"lab":15000,"matExt":26250,"labExt":15750,"total":42000,"marks":2,"given":4,"origin":{"app":"CivilCraft","project":"Flat site","key":"earthwork:cut","at":"2026-10-18T12:00:00Z"},"note":"From the model"},{"kind":"item","itemId":"i2","name":"Outlets","unit":"EA","type":"count","qty":0,"waste":500,"qtyW":0,"mat":25000,"lab":15000,"matExt":26250,"labExt":15750,"total":42000,"marks":2,"given":0},{"kind":"item","itemId":"i1","name":"Typed from model","unit":"SF","type":"fixed","qty":12,"waste":500,"qtyW":12,"mat":25000,"lab":15000,"matExt":26250,"labExt":15750,"total":42000,"marks":2,"origin":{"app":"DetailCraft","key":"slab","at":"2026-11-02T08:00:00Z"}},{"kind":"item","itemId":"i1","name":"Typed","unit":"SF","type":"fixed","qty":7,"waste":500,"qtyW":7,"mat":25000,"lab":15000,"matExt":26250,"labExt":15750,"total":42000,"marks":2},{"kind":"condition","itemId":"i1","name":"Wall","unit":"EA","type":"count","qty":2,"waste":500,"qtyW":2,"mat":25000,"lab":15000,"matExt":26250,"labExt":15750,"total":42000,"marks":2,"cond":"count"},{"kind":"subcontract","itemId":null,"pkg":"09","bidId":"b1","bidder":"Xavier Drywall","name":"Xavier Drywall","unit":"LS","qty":1,"qtyW":1,"waste":0,"mat":0,"lab":0,"matExt":0,"labExt":0,"subExt":420000,"total":420000,"type":"sub","marks":0},{"kind":"subcontract","itemId":null,"pkg":"","bidId":"b2","bidder":"Solo Co","name":"Solo Co","unit":"LS","qty":1,"qtyW":1,"waste":0,"mat":0,"lab":0,"matExt":0,"labExt":0,"subExt":90000,"total":90000,"type":"sub","marks":0},{"kind":"item","itemId":"i1","name":"Awarded wall","unit":"LF","type":"linear","qty":10,"waste":500,"qtyW":10.5,"mat":25000,"lab":15000,"matExt":0,"labExt":0,"total":0,"marks":2,"awarded":"Xavier Drywall","ownTotal":350000},{"kind":"item","itemId":"i1","name":"Crew wall","unit":"LF","type":"linear","qty":10,"waste":500,"qtyW":10.5,"mat":25000,"lab":15000,"matExt":26250,"labExt":15750,"total":42000,"marks":2,"work":{"hours":12.345,"workerHours":24.69,"days":1.5431},"crew":{"size":2,"prod":3.3333,"wage":250000}},{"kind":"item","itemId":"i1","name":"Formula wall","unit":"LF","type":"linear","qty":10,"waste":500,"qtyW":10.5,"mat":25000,"lab":15000,"matExt":26250,"labExt":15750,"total":42000,"marks":2,"formula":"ceil(L / 1.333) + N","unscaled":3,"perimeter":{"value":10.5,"unit":"LF"},"backout":{"value":2.25,"unit":"LF"}},{"kind":"component","itemId":"i1","compId":"c2","name":"Both","unit":"EA","error":"Bad","formula":"L / 0","unscaled":2,"waste":0,"mat":0,"lab":0}],"matTotal":123456,"labTotal":654321,"total":777777,"errors":2,"unscaled":5,"incomplete":true,"hours":12.345,"workerHours":24.69,"days":1.5431,"noRate":1}"##;
const STATE_B: &str = r##"{"name":"Bid job","files":[],"sheets":{},"marks":[],"areas":[],"groups":[],"notes":[],"awards":[],"seq":3,"items":[{"id":"a","name":"Wall board","type":"fixed","unit":"SF","qty":100,"waste":0,"mat":100,"lab":50,"csi":"09 21 16","components":[],"conds":[]},{"id":"b","name":"Paint","type":"fixed","unit":"SF","qty":50,"waste":0,"mat":20,"lab":10,"csi":"09 91 00","components":[],"conds":[]},{"id":"c","name":"Slab","type":"fixed","unit":"CY","qty":10,"waste":0,"mat":3000,"lab":1000,"csi":"03 30 00","components":[],"conds":[]},{"id":"d","name":"No CSI","type":"fixed","unit":"EA","qty":2,"waste":0,"mat":500,"lab":0,"csi":"","components":[],"conds":[]}],"bids":[{"id":"v1","pkg":"09","bidder":"Xavier Drywall","amount":420000,"excl":["a"],"note":"Excludes board","at":"2026-11-01T10:00:00Z"},{"id":"v2","pkg":"09","bidder":"Yates Interiors","amount":360000,"excl":[],"note":"","at":"2026-11-02T10:00:00Z"},{"id":"v3","pkg":"03","bidder":"Concrete Co","amount":500000,"excl":[],"note":"Cash price","at":"2026-11-03T10:00:00Z"},{"id":"v4","pkg":"07","bidder":"Roofers","amount":99999,"excl":[],"note":"","at":"2026-11-04T10:00:00Z"}]}"##;
const STATE_C: &str = r##"{"name":"Signed job","files":[],"sheets":{},"marks":[],"areas":[],"groups":[],"notes":[],"bids":[],"awards":[],"seq":2,"items":[{"id":"a","name":"Wall board","type":"fixed","unit":"SF","qty":100,"waste":0,"mat":100,"lab":50,"csi":"09 21 16","components":[],"conds":[]}],"signoff":{"format":"cc-signoff","version":1,"by":"Dana Lee","role":"Senior estimator","at":"2026-12-01T10:20:30.000Z","total":150,"currency":"$","lines":1,"missing":0,"print":"c94f39835bb91055"}}"##;
const STATE_M: &str = r##"{"name":"Signed job","files":[],"sheets":{},"marks":[],"areas":[],"groups":[],"notes":[],"bids":[],"awards":[],"seq":2,"items":[{"id":"a","name":"Wall board","type":"fixed","unit":"SF","qty":100,"waste":0,"mat":100,"lab":50,"csi":"09 21 16","components":[],"conds":[]},{"id":"b","name":"Unpriced","type":"fixed","unit":"EA","qty":2,"waste":0,"mat":0,"lab":0,"csi":"09 91 00","components":[],"conds":[]}],"signoff":{"format":"cc-signoff","version":1,"by":"Dana Lee","role":"","at":"2026-12-01T10:20:30.000Z","total":150,"currency":"$","lines":2,"missing":1,"print":"44493ef0d50a6a92"}}"##;
const STATE_NR: &str = r##"{"name":"Signed job","files":[],"sheets":{},"marks":[],"areas":[],"groups":[],"notes":[],"bids":[],"awards":[],"seq":2,"items":[{"id":"a","name":"Wall board","type":"fixed","unit":"SF","qty":100,"waste":0,"mat":100,"lab":50,"csi":"09 21 16","components":[],"conds":[]}]}"##;
const EST_NR: &str = r##"{"rows":[{"kind":"item","itemId":"a","name":"X","unit":"EA","type":"fixed","qty":1,"waste":0,"qtyW":1,"mat":0,"lab":0,"matExt":0,"labExt":0,"total":0,"noRate":true},{"kind":"item","itemId":"a","name":"Y","unit":"EA","type":"fixed","qty":1,"waste":0,"qtyW":1,"mat":100,"lab":0,"matExt":100,"labExt":0,"total":100}],"matTotal":100,"labTotal":0,"total":100,"errors":0,"unscaled":0,"incomplete":false,"hours":0,"workerHours":0,"days":0,"noRate":1}"##;

const CSV_A: &str = r##"Item,Type,Unit,Quantity,Waste %,Qty with waste,Material per unit,Labor per unit,Material,Labor,Total,Notes,Code,Empty,Undef,Zero,False,Boom
  Broken,Component,EA,,0,,0.01,0,,,,Formula error: The formula divides by zero.,09 21 16,,,0,false,
Wall,Linear,LF,10,5,10.5,2.5,1.5,262.5,157.5,420,includes 2.5 SF of wall above the opening head; 3.2 SF taken off the wall area where walls meet; Wall area 120.5 SF net (130.25 gross less 9.75 of openings),09 21 16,,,0,false,
Plain wall,Linear,LF,10,5,10.5,2.5,1.5,262.5,157.5,420,Wall area 80 SF,09 21 16,,,0,false,
Head only,Linear,LF,10,5,10.5,2.5,1.5,262.5,157.5,420,includes 1.23 SF of wall above the opening head; Wall area 50 SF,09 21 16,,,0,false,
Junc only,Linear,LF,10,5,10.5,2.5,1.5,262.5,157.5,420,4.57 SF taken off the wall area where walls meet; Wall area 60 SF,09 21 16,,,0,false,
Trim,Count,EA,3,5,3,0,0,0,0,0,No rate,,,,0,false,
Outlets,Count,EA,4,5,4,2.5,1.5,262.5,157.5,420,"Count from a file (4), not from marks. From CivilCraft, Flat site (earthwork:cut), 2026-10-18 From the model",26 27 26,,,0,false,
Outlets,Count,EA,0,5,0,2.5,1.5,262.5,157.5,420,"Count from a file (0), not from marks.",26 27 26,,,0,false,
Typed from model,Typed quantity,SF,12,5,12,2.5,1.5,262.5,157.5,420,"From DetailCraft (slab), 2026-11-02",09 21 16,,,0,false,
Typed,Typed quantity,SF,7,5,7,2.5,1.5,262.5,157.5,420,Typed quantity (not measured),09 21 16,,,0,false,
Wall,Count,EA,2,5,2,2.5,1.5,262.5,157.5,420,"count marks of this item, priced on their own",09 21 16,,,0,false,
Xavier Drywall,Subcontract,LS,1,0,1,0,0,0,0,4200,Chosen bid for 09 Finishes; replaces the package's own pricing,none,,,0,false,
Solo Co,Subcontract,LS,1,0,1,0,0,0,0,900,Chosen bid for No CSI number; replaces the package's own pricing,none,,,0,false,
Awarded wall,Linear,LF,10,5,10.5,2.5,1.5,0,0,0,Priced by Xavier Drywall's bid (our own price 3500 not counted),09 21 16,,,0,false,
Crew wall,Linear,LF,10,5,10.5,2.5,1.5,262.5,157.5,420,"crew 2 × 12.35 h = 24.69 worker-hours, 1.54 crew-days (3.3333 LF/h at $25/h)",09 21 16,,,0,false,
Formula wall,Linear,LF,10,5,10.5,2.5,1.5,262.5,157.5,420,Formula: ceil(L / 1.333) + N; 3 marks on sheets with no scale (not counted); Perimeter 10.5 LF; Back-outs took out 2.25 LF,09 21 16,,,0,false,
  Both,Component,EA,,0,,0,0,,,,Formula error: Bad; 2 marks on sheets with no scale (not counted),09 21 16,,,0,false,
Job total,,,,,,,,1234.56,6543.21,7777.77,Incomplete: see the notes above

Lines with a quantity and no rate: 1
Not signed off by a person.
"##;
const SHEETS_A_EST: &str = r##"[[{"v":"Item","s":"head"},{"v":"Type","s":"head"},{"v":"Unit","s":"head"},{"v":"Quantity","s":"head"},{"v":"Waste %","s":"head"},{"v":"Qty with waste","s":"head"},{"v":"Material per unit","s":"head"},{"v":"Labor per unit","s":"head"},{"v":"Material","s":"head"},{"v":"Labor","s":"head"},{"v":"Total","s":"head"},{"v":"Notes","s":"head"},{"v":"Code","s":"head"},{"v":"Empty","s":"head"},{"v":"Undef","s":"head"},{"v":"Zero","s":"head"},{"v":"False","s":"head"},{"v":"Boom","s":"head"}],[{"v":"    Broken"},"Component","EA",null,{"v":0,"s":"pct"},null,{"v":0.01,"s":"rate"},{"v":0,"s":"rate"},null,null,null,"Formula error: The formula divides by zero.","09 21 16",null,null,0,"false",null],[{"v":"Wall","s":"bold"},"Linear","LF",{"v":10,"s":"qty"},{"v":0.05,"s":"pct"},{"v":10.5,"f":"D3*(1+E3)","s":"qty"},{"v":2.5,"s":"rate"},{"v":1.5,"s":"rate"},{"v":262.5,"f":"ROUND(F3*G3,2)","s":"money"},{"v":157.5,"f":"ROUND(F3*H3,2)","s":"money"},{"v":420,"f":"I3+J3","s":"money"},"includes 2.5 SF of wall above the opening head; 3.2 SF taken off the wall area where walls meet; Wall area 120.5 SF net (130.25 gross less 9.75 of openings)","09 21 16",null,null,0,"false",null],[{"v":"Plain wall","s":"bold"},"Linear","LF",{"v":10,"s":"qty"},{"v":0.05,"s":"pct"},{"v":10.5,"f":"D4*(1+E4)","s":"qty"},{"v":2.5,"s":"rate"},{"v":1.5,"s":"rate"},{"v":262.5,"f":"ROUND(F4*G4,2)","s":"money"},{"v":157.5,"f":"ROUND(F4*H4,2)","s":"money"},{"v":420,"f":"I4+J4","s":"money"},"Wall area 80 SF","09 21 16",null,null,0,"false",null],[{"v":"Head only","s":"bold"},"Linear","LF",{"v":10,"s":"qty"},{"v":0.05,"s":"pct"},{"v":10.5,"f":"D5*(1+E5)","s":"qty"},{"v":2.5,"s":"rate"},{"v":1.5,"s":"rate"},{"v":262.5,"f":"ROUND(F5*G5,2)","s":"money"},{"v":157.5,"f":"ROUND(F5*H5,2)","s":"money"},{"v":420,"f":"I5+J5","s":"money"},"includes 1.23 SF of wall above the opening head; Wall area 50 SF","09 21 16",null,null,0,"false",null],[{"v":"Junc only","s":"bold"},"Linear","LF",{"v":10,"s":"qty"},{"v":0.05,"s":"pct"},{"v":10.5,"f":"D6*(1+E6)","s":"qty"},{"v":2.5,"s":"rate"},{"v":1.5,"s":"rate"},{"v":262.5,"f":"ROUND(F6*G6,2)","s":"money"},{"v":157.5,"f":"ROUND(F6*H6,2)","s":"money"},{"v":420,"f":"I6+J6","s":"money"},"4.57 SF taken off the wall area where walls meet; Wall area 60 SF","09 21 16",null,null,0,"false",null],[{"v":"Trim","s":"bold"},"Count","EA",{"v":3,"s":"qty"},{"v":0.05,"s":"pct"},{"v":3,"f":"D7*(1+E7)","s":"qty"},{"v":0,"s":"rate"},{"v":0,"s":"rate"},{"v":0,"f":"ROUND(F7*G7,2)","s":"money"},{"v":0,"f":"ROUND(F7*H7,2)","s":"money"},{"v":0,"f":"I7+J7","s":"money"},"No rate",null,null,null,0,"false",null],[{"v":"Outlets","s":"bold"},"Count","EA",{"v":4,"s":"qty"},{"v":0.05,"s":"pct"},{"v":4,"f":"D8*(1+E8)","s":"qty"},{"v":2.5,"s":"rate"},{"v":1.5,"s":"rate"},{"v":262.5,"f":"ROUND(F8*G8,2)","s":"money"},{"v":157.5,"f":"ROUND(F8*H8,2)","s":"money"},{"v":420,"f":"I8+J8","s":"money"},"Count from a file (4), not from marks. From CivilCraft, Flat site (earthwork:cut), 2026-10-18 From the model","26 27 26",null,null,0,"false",null],[{"v":"Outlets","s":"bold"},"Count","EA",{"v":0,"s":"qty"},{"v":0.05,"s":"pct"},{"v":0,"f":"D9*(1+E9)","s":"qty"},{"v":2.5,"s":"rate"},{"v":1.5,"s":"rate"},{"v":262.5,"f":"ROUND(F9*G9,2)","s":"money"},{"v":157.5,"f":"ROUND(F9*H9,2)","s":"money"},{"v":420,"f":"I9+J9","s":"money"},"Count from a file (0), not from marks.","26 27 26",null,null,0,"false",null],[{"v":"Typed from model","s":"bold"},"Typed quantity","SF",{"v":12,"s":"qty"},{"v":0.05,"s":"pct"},{"v":12,"f":"D10*(1+E10)","s":"qty"},{"v":2.5,"s":"rate"},{"v":1.5,"s":"rate"},{"v":262.5,"f":"ROUND(F10*G10,2)","s":"money"},{"v":157.5,"f":"ROUND(F10*H10,2)","s":"money"},{"v":420,"f":"I10+J10","s":"money"},"From DetailCraft (slab), 2026-11-02","09 21 16",null,null,0,"false",null],[{"v":"Typed","s":"bold"},"Typed quantity","SF",{"v":7,"s":"qty"},{"v":0.05,"s":"pct"},{"v":7,"f":"D11*(1+E11)","s":"qty"},{"v":2.5,"s":"rate"},{"v":1.5,"s":"rate"},{"v":262.5,"f":"ROUND(F11*G11,2)","s":"money"},{"v":157.5,"f":"ROUND(F11*H11,2)","s":"money"},{"v":420,"f":"I11+J11","s":"money"},"Typed quantity (not measured)","09 21 16",null,null,0,"false",null],[{"v":"Wall","s":"bold"},"Count","EA",{"v":2,"s":"qty"},{"v":0.05,"s":"pct"},{"v":2,"f":"D12*(1+E12)","s":"qty"},{"v":2.5,"s":"rate"},{"v":1.5,"s":"rate"},{"v":262.5,"f":"ROUND(F12*G12,2)","s":"money"},{"v":157.5,"f":"ROUND(F12*H12,2)","s":"money"},{"v":420,"f":"I12+J12","s":"money"},"count marks of this item, priced on their own","09 21 16",null,null,0,"false",null],[{"v":"Xavier Drywall","s":"bold"},"Subcontract","LS",{"v":1,"s":"qty"},null,null,null,null,null,null,{"v":4200,"s":"money"},"Chosen bid for 09 Finishes; replaces the package's own pricing","none",null,null,0,"false",null],[{"v":"Solo Co","s":"bold"},"Subcontract","LS",{"v":1,"s":"qty"},null,null,null,null,null,null,{"v":900,"s":"money"},"Chosen bid for No CSI number; replaces the package's own pricing","none",null,null,0,"false",null],[{"v":"Awarded wall","s":"bold"},"Linear","LF",{"v":10,"s":"qty"},{"v":0.05,"s":"pct"},{"v":10.5,"s":"qty"},{"v":2.5,"s":"rate"},{"v":1.5,"s":"rate"},{"v":0,"s":"money"},{"v":0,"s":"money"},{"v":0,"s":"money"},"Priced by Xavier Drywall's bid (our own price 3500 not counted)","09 21 16",null,null,0,"false",null],[{"v":"Crew wall","s":"bold"},"Linear","LF",{"v":10,"s":"qty"},{"v":0.05,"s":"pct"},{"v":10.5,"f":"D16*(1+E16)","s":"qty"},{"v":2.5,"s":"rate"},{"v":1.5,"s":"rate"},{"v":262.5,"f":"ROUND(F16*G16,2)","s":"money"},{"v":157.5,"f":"ROUND(F16/3.3333*2*25,2)","s":"money"},{"v":420,"f":"I16+J16","s":"money"},"crew 2 \u00d7 12.35 h = 24.69 worker-hours, 1.54 crew-days (3.3333 LF/h at $25/h)","09 21 16",null,null,0,"false",null],[{"v":"Formula wall","s":"bold"},"Linear","LF",{"v":10,"s":"qty"},{"v":0.05,"s":"pct"},{"v":10.5,"f":"D17*(1+E17)","s":"qty"},{"v":2.5,"s":"rate"},{"v":1.5,"s":"rate"},{"v":262.5,"f":"ROUND(F17*G17,2)","s":"money"},{"v":157.5,"f":"ROUND(F17*H17,2)","s":"money"},{"v":420,"f":"I17+J17","s":"money"},"Formula: ceil(L / 1.333) + N; 3 marks on sheets with no scale (not counted); Perimeter 10.5 LF; Back-outs took out 2.25 LF","09 21 16",null,null,0,"false",null],[{"v":"    Both"},"Component","EA",null,{"v":0,"s":"pct"},null,{"v":0,"s":"rate"},{"v":0,"s":"rate"},null,null,null,"Formula error: Bad; 2 marks on sheets with no scale (not counted)","09 21 16",null,null,0,"false",null],[],[{"v":"Job total","s":"bold"},null,null,null,null,null,null,null,{"v":1234.56,"f":"SUM(I2:I18)","s":"boldMoney"},{"v":6543.21,"f":"SUM(J2:J18)","s":"boldMoney"},{"v":7777.77,"f":"SUM(K2:K18)","s":"boldMoney"},"Incomplete: see the notes above"],[],["Lines with a quantity and no rate: 1"],["Not signed off by a person."]]"##;
const LVL_B_ROWS: &str = r##"[[{"v":"03 Concrete","s":"bold"}],[{"v":"Bidder","s":"head"},{"v":"Bid","s":"head"},{"v":"Plugs (our cost)","s":"head"},{"v":"Leveled","s":"head"},{"v":"Against our cost","s":"head"},{"v":"Low","s":"head"},{"v":"Left out","s":"head"}],[{"v":"Our estimate","s":"bold"},{"v":4,"s":"money"},{"v":0,"s":"money"},{"v":4,"f":"B3+C3","s":"money"},null,null,null],["Concrete Co",{"v":5000,"s":"money"},{"v":0,"s":"money"},{"v":5000,"f":"B4+C4","s":"boldMoney"},{"v":4996,"f":"D4-D3","s":"money"},"Low","Cash price"],[],[{"v":"09 Finishes","s":"bold"}],[{"v":"Bidder","s":"head"},{"v":"Bid","s":"head"},{"v":"Plugs (our cost)","s":"head"},{"v":"Leveled","s":"head"},{"v":"Against our cost","s":"head"},{"v":"Low","s":"head"},{"v":"Left out","s":"head"}],[{"v":"Our estimate","s":"bold"},{"v":1.65,"s":"money"},{"v":0,"s":"money"},{"v":1.65,"f":"B8+C8","s":"money"},null,null,null],["Xavier Drywall",{"v":4200,"s":"money"},{"v":1.5,"s":"money"},{"v":4201.5,"f":"B9+C9","s":"boldMoney"},{"v":4199.85,"f":"D9-D8","s":"money"},null,"Wall board \u2014 Excludes board"],["Yates Interiors",{"v":3600,"s":"money"},{"v":0,"s":"money"},{"v":3600,"f":"B10+C10","s":"boldMoney"},{"v":3598.35,"f":"D10-D8","s":"money"},"Low",null]]"##;

#[test]
fn row_note_variants_and_columns_match_016() {
    let state = parse(STATE_A);
    let est = est_from(&parse(EST_A));
    let code =
        |_: &Value, it: Option<&Value>| Some(it.map_or_else(|| Value::from("none"), |i| i.get("csi").cloned().unwrap_or(Value::Null)));
    let empty = |_: &Value, _: Option<&Value>| Some(Value::from(""));
    let undef = |_: &Value, _: Option<&Value>| -> Option<Value> { None };
    let zero = |_: &Value, _: Option<&Value>| Some(json!(0));
    let fals = |_: &Value, _: Option<&Value>| Some(json!(false));
    let boom = |_: &Value, _: Option<&Value>| -> Option<Value> { None };
    let columns = vec![
        e::ExportColumn { name: "Code".into(), value: &code },
        e::ExportColumn { name: "Empty".into(), value: &empty },
        e::ExportColumn { name: "Undef".into(), value: &undef },
        e::ExportColumn { name: "Zero".into(), value: &zero },
        e::ExportColumn { name: "False".into(), value: &fals },
        e::ExportColumn { name: "Boom".into(), value: &boom },
    ];
    let csv = e::estimate_csv_with_columns(&state, &est, &columns);
    assert!(csv.ends_with("\r\n"));
    assert_eq!(csv.replace("\r\n", "\n"), CSV_A);
    // no columns: the same CSV without the add-on columns
    let csv0 = e::estimate_csv(&state, &est);
    assert_eq!(csv0.lines().next().unwrap(), e::estimate_head().join(","));
    assert!(!csv0.contains("Boom"));

    let sheets = e::estimate_sheets_with_columns(&state, &|k: &str| k.to_string(), &est, &columns);
    let names: Vec<&str> = sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, vec!["Estimate", "By sheet", "Marks", "Scales", "Takeoff summary", "Material list", "Quote request", "By division"]);
    let rows = e::sheets_json(&sheets)[0]["rows"].clone();
    assert_eq!(jv::stringify(&rows), jv::stringify(&parse(SHEETS_A_EST)));
    assert_eq!(sheets[0].cols, vec![34.0, 10.0, 7.0, 12.0, 9.0, 14.0, 16.0, 14.0, 14.0, 14.0, 14.0, 48.0]);
    // without columns the Estimate header has its 12 cells
    let plain = e::estimate_sheets(&state, &|k: &str| k.to_string(), &est);
    assert_eq!(plain[0].rows[0].len(), 12);
}

#[test]
fn leveling_sheet_matches_016() {
    let state = parse(STATE_B);
    let est = model::base_estimate(&state);
    assert_eq!(est.total, 575.0);
    let sheets = e::estimate_sheets(&state, &|k: &str| k.to_string(), &est);
    let names: Vec<&str> = sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["Estimate", "By sheet", "Marks", "Scales", "Takeoff summary", "Material list", "Quote request", "By division", "Bid leveling"]
    );
    let lvl = sheets.last().unwrap();
    assert_eq!(lvl.name, "Bid leveling");
    assert_eq!(lvl.cols, vec![36.0, 14.0, 14.0, 14.0, 14.0, 8.0, 50.0]);
    assert_eq!(lvl.freeze, 0);
    let rows = e::sheets_json(std::slice::from_ref(lvl))[0]["rows"].clone();
    assert_eq!(jv::stringify(&rows), jv::stringify(&parse(LVL_B_ROWS)));
}

#[test]
fn signoff_note_and_lines_match_016() {
    let state_c = parse(STATE_C);
    let est_c = model::base_estimate(&state_c);
    assert_eq!(est_c.total, 150.0);
    assert_eq!(e::signoff_note(&state_c), "Signed off by Dana Lee, Senior estimator on 2026-12-01: $1.50");
    assert_eq!(e::signoff_lines(&state_c, &est_c), vec!["Signed off by Dana Lee, Senior estimator on 2026-12-01: $1.50"]);
    let csv = e::estimate_csv(&state_c, &est_c);
    let lines: Vec<&str> = csv.split("\r\n").collect();
    assert_eq!(
        &lines[lines.len() - 4..],
        &["Job total,,,,,,,,1,0.5,1.5,", "", "\"Signed off by Dana Lee, Senior estimator on 2026-12-01: $1.50\"", ""]
    );

    let state_m = parse(STATE_M);
    let est_m = model::base_estimate(&state_m);
    assert_eq!(e::signoff_note(&state_m), "Signed off by Dana Lee on 2026-12-01: $1.50 (1 line had no rate when it was signed)");
    assert_eq!(
        e::signoff_lines(&state_m, &est_m),
        vec!["Lines with a quantity and no rate: 1", "Signed off by Dana Lee on 2026-12-01: $1.50 (1 line had no rate when it was signed)"]
    );

    // a later change to the figures clears the sign-off the export reports
    let mut stale = parse(STATE_C);
    stale["items"][0]["qty"] = json!(101);
    assert_eq!(e::signoff_note(&stale), "Not signed off by a person.");
    let est_stale = model::base_estimate(&stale);
    assert_eq!(e::signoff_lines(&stale, &est_stale), vec!["Not signed off by a person."]);

    // an unsigned estimate says so, with the count of lines that have no rate
    let nr_state = parse(STATE_NR);
    let est_nr = est_from(&parse(EST_NR));
    assert_eq!(e::signoff_lines(&nr_state, &est_nr), vec!["Lines with a quantity and no rate: 1", "Not signed off by a person."]);
    let mut est_nr2 = est_nr.clone();
    est_nr2.rows = vec![est_nr.rows[0].clone(), est_nr.rows[0].clone()];
    assert_eq!(e::signoff_lines(&nr_state, &est_nr2), vec!["Lines with a quantity and no rate: 2", "Not signed off by a person."]);
}

#[test]
fn xlsx_with_columns_writes_headers_and_cells() {
    let state = parse(STATE_C);
    let code = |_: &Value, it: Option<&Value>| Some(it.map_or(Value::Null, |i| i.get("csi").cloned().unwrap_or(Value::Null)));
    let styled = |_: &Value, _: Option<&Value>| Some(json!({ "v": 2.5, "f": "1+1.5", "s": "money" }));
    let columns = vec![e::ExportColumn { name: "Code".into(), value: &code }, e::ExportColumn { name: "Styled".into(), value: &styled }];
    let st = Stamp::from_ms(1_791_892_800_000.0);
    let bytes = e::estimate_xlsx_with_columns(&state, &|k: &str| k.to_string(), false, &st, &st, &columns);
    let entries = unzip(&bytes);
    let xml = std::str::from_utf8(&entries.iter().find(|(n, _)| n == "xl/worksheets/sheet1.xml").unwrap().1).unwrap();
    assert!(xml.contains(">Code</t>") && xml.contains(">Styled</t>"), "{xml}");
    assert!(xml.contains("09 21 16"), "the column reads the row's item");
    assert!(xml.contains("<f>1+1.5</f><v>2.5</v>"), "a column cell object carries its formula and value");
}
