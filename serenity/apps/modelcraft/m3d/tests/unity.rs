//! Oracle from node with ModelCraft's app/unit-table.js and app/unit-prefs.js at modelcraft-v0.14.0 (the shared table, the
//! same bytes as BimCraft's copy): KINDS/BASE, the 69 UNITS rows, factor/exact/convert/toBase/fromBase, angle↔slope,
//! unitOfMark, readNumber, parse/parseTo (all codes), format, unitName, byInsunits/insunitsOf and the unit prefs
//! (defaults, setOn/setStar/resetUnits, choices, defaultUnit, stored JSON). Canonical JSON dump.
use cc_m3d::unit_prefs::{PREFS_KEY, UnitPrefs};
use cc_m3d::unit_table as T;
use serde_json::{Value, json};

const ORACLE: &str = r#"{angle=[[n:7.85398163397448279e-1,n:9.99999999999999889e-1,n:7.85398163397448279e-1],[n:0.00000000000000000e0,n:0.00000000000000000e0,n:0.00000000000000000e0]],base={angle=s:rad,area=s:m2,length=s:m,mass=s:kg,slope=s:riserun,temperature=s:kelvin,volume=s:m3},byInsunits=[[n:1.00000000000000000e0,s:in],[n:2.00000000000000000e0,s:ft],[n:4.00000000000000000e0,s:mm],[n:6.00000000000000000e0,s:m],[n:2.10000000000000000e1,s:usft],[n:0.00000000000000000e0,null],[n:9.90000000000000000e1,null],[n:4.70000000000000018e0,s:mm]],convert=[[n:1.00000000000000000e0,s:ft,s:m,n:3.04800000000000015e-1],[n:1.00000000000000000e0,s:m,s:ft,n:3.28083989501312345e0],[n:1.00000000000000000e2,s:deg,s:rad,n:1.74532925199432953e0],[n:1.00000000000000000e0,s:acre,s:ft2,n:4.35600000000000000e4],[n:2.00000000000000000e0,s:pct,s:hv,n:5.00000000000000000e1],[n:0.00000000000000000e0,s:degc,s:degf,n:3.20000000000000000e1],[n:3.20000000000000000e1,s:degf,s:degc,n:0.00000000000000000e0],[n:1.00000000000000000e0,s:ft,s:usft,n:9.99998000000000054e-1],[n:1.00000000000000000e0,s:ft,s:kg,null],[n:1.00000000000000000e0,s:m,s:m,n:1.00000000000000000e0],[n:1.00000000000000000e0,s:ft-in,s:in,n:1.20000000000000000e1],[n:1.20000000000000000e1,s:in,s:ft-in,n:1.00000000000000000e0],[n:1.00000000000000000e0,s:l,s:m3,n:1.00000000000000002e-3],[n:1.00000000000000000e0,s:deg,s:gon,n:1.11111111111111116e0]],count=n:6.90000000000000000e1,exact=[[s:m,{d=n:1.00000000000000000e0,n=n:1.00000000000000000e0,pi=false}],[s:ft,{d=n:1.00000000000000000e4,n=n:3.04800000000000000e3,pi=false}],[s:deg,{d=n:1.80000000000000000e2,n=n:1.00000000000000000e0,pi=true}],[s:degc,{d=n:1.00000000000000000e0,n=n:1.00000000000000000e0,pi=false}],[s:hv,{d=n:1.00000000000000000e0,n=n:1.00000000000000000e0,pi=false}],[s:zz,null]],factor=[[s:m,n:1.00000000000000000e0],[s:ft,n:3.04800000000000015e-1],[s:in,n:2.53999999999999990e-2],[s:mm,n:1.00000000000000002e-3],[s:deg,n:1.74532925199432955e-2],[s:gon,n:1.57079632679489670e-2],[s:pct,n:1.00000000000000002e-2],[s:hv,n:1.00000000000000000e0],[s:degc,n:1.00000000000000000e0],[s:degf,n:5.55555555555555580e-1],[s:acre,n:4.04685642240000016e3],[s:ft2,n:9.29030400000000062e-2],[s:m3,n:1.00000000000000000e0],[s:l,n:1.00000000000000002e-3],[s:nmi,n:1.85200000000000000e3],[s:usft,n:3.04800609601219186e-1],[s:zz,null],[s:,null]],format=[[n:3.81000000000000005e0,s:ft-in,{},s:12'-6"],[n:7.85398000000000041e-1,s:dms,{},s:45°00'00"],[n:3.33333333333333315e-1,s:hv,{},s:3:1],[n:2.00000000000000000e0,s:riserun,{},s:2:1],[n:0.00000000000000000e0,s:hv,{},s:∞:1],[n:5.00000000000000000e-1,s:riserun,{},s:1:2],[n:1.00000000000000000e0,s:m,{},s:1 m],[n:1.00000000000000000e0,s:m,{mark=false},s:1],[n:5.00000000000000000e-1,s:mm,{},s:500 mm],[n:1.00000000000000000e2,s:deg,{},s:5729.58°],[n:2.73149999999999977e2,s:degc,{},s:0°C],[n:1.00000000000000000e0,s:pct,{},s:100%],[n:1.00000000000000000e0,s:acme,{},s:],[n:1.23456000000000010e0,s:m,{dec=n:2.00000000000000000e0},s:1.23 m],[n:1.50000000000000000e0,s:m,{dec=n:0.00000000000000000e0},s:2 m],[n:2.00000000000000000e0,s:m,{dec=n:2.00000000000000000e0,trim=false},s:2.00 m],[n:3.81000000000000005e0,s:ft-in,{den=n:8.00000000000000000e0},s:12'-6"],[n:-3.81000000000000005e0,s:ft-in,{},s:-12'-6"],[n:5.00000000000000000e-1,s:ft-in,{},s:1'-7 11/16"],[n:1.50000000000000000e0,s:dms,{dec=n:1.00000000000000000e0},s:85°56'37.2"],[n:-5.00000000000000000e-1,s:dms,{},s:-28°38'52"],[n:3.33332999999999990e-1,s:hv,{dec=n:0.00000000000000000e0},s:3:1],[n:1.00000000000000000e0,s:km,{},s:0.001 km],[n:2.73149999999999977e2,s:degf,{},s:32°F],[n:1.00000000000000000e0,s:deg,{},s:57.3°],[n:1.00000000000000000e0,s:°,{},s:],[n:0.00000000000000000e0,s:m,{},s:0 m]],fromBase=[[n:1.00000000000000000e0,s:ft,n:3.28083989501312345e0],[n:1.00000000000000000e0,s:in,n:3.93700787401574814e1],[n:1.00000000000000000e0,s:deg,n:5.72957795130823229e1],[n:2.73149999999999977e2,s:degc,n:0.00000000000000000e0],[n:2.73149999999999977e2,s:degf,n:3.19999999999999432e1],[n:2.00000000000000004e-2,s:pct,n:2.00000000000000000e0],[n:3.33333333333333315e-1,s:hv,n:3.00000000000000000e0],[n:4.04685642240000016e3,s:acre,n:1.00000000000000000e0],[n:3.04800000000000015e-1,s:ft-in,n:1.00000000000000000e0]],insunitsOf=[[s:in,n:1.00000000000000000e0],[s:ft,n:2.00000000000000000e0],[s:mm,n:4.00000000000000000e0],[s:m,n:6.00000000000000000e0],[s:usft,n:2.10000000000000000e1],[s:acre,n:0.00000000000000000e0],[s:kg,n:0.00000000000000000e0],[s:zz,n:0.00000000000000000e0]],kinds=[s:length,s:area,s:volume,s:mass,s:temperature,s:angle,s:slope],marks=[[s:nm,s:length,s:nm],[s:NM,s:length,s:nmi],[s:Nm,s:length,null],[s:m,s:length,s:m],[s:M,s:length,s:m],[s:ft,s:length,s:ft],[s:in,s:length,s:in],[s:',s:length,s:ft],[s:",s:length,s:in],[s:µm,s:length,s:um],[s:um,s:length,s:um],[s:micron,s:length,s:um],[s:sq ft,s:area,s:ft2],[s:ft2,s:area,s:ft2],[s:ft^2,s:area,s:ft2],[s:square ft,s:area,s:ft2],[s:cu m,s:volume,s:m3],[s:m3,s:volume,s:m3],[s:l,s:volume,s:l],[s:deg,s:angle,s:deg],[s:°,s:angle,s:deg],[s:gon,s:angle,s:gon],[s:g,s:angle,s:gon],[s:rad,s:angle,s:rad],[s:C,s:temperature,s:degc],[s:c,s:temperature,s:degc],[s:K,s:temperature,s:kelvin],[s:k,s:temperature,null],[s:°C,s:temperature,s:degc],[s:%,s:slope,s:pct],[s:H:V,s:slope,s:hv],[s:h:v,s:slope,s:hv],[s:pct,s:slope,null],[s:x,s:length,null],[s:  ft  ,s:length,s:ft],[s:US ft,s:length,s:usft],[s:sft,s:length,s:usft]],parse=[[s:5,s:length,{unit=s:m},{amount=n:5.00000000000000000e0,ok=true,per=s:m,unit=s:m,value=n:5.00000000000000000e0}],[s:5,s:length,{},{code=s:bare,ok=false}],[s:5 ft,s:length,{},{amount=n:5.00000000000000000e0,ok=true,per=s:ft,unit=s:ft,value=n:1.52400000000000002e0}],[s:12'-6 1/2",s:length,{},{amount=n:1.50500000000000000e2,ok=true,per=s:in,unit=s:ft-in,value=n:3.82270000000000021e0}],[s:3 yd 2 ft,s:length,{},{code=s:unit,ok=false}],[s:6 ft 3 in,s:length,{},{amount=n:7.50000000000000000e1,ok=true,per=s:in,unit=s:ft-in,value=n:1.90500000000000003e0}],[s:1/2,s:length,{unit=s:in},{code=s:unit,ok=false}],[s:2 1/2 m,s:length,{},{amount=n:2.50000000000000000e0,ok=true,per=s:m,unit=s:m,value=n:2.50000000000000000e0}],[s:-3.5 m,s:length,{},{amount=n:-3.50000000000000000e0,ok=true,per=s:m,unit=s:m,value=n:-3.50000000000000000e0}],[s:100°F,s:temperature,{},{amount=n:1.00000000000000000e2,ok=true,per=s:degf,unit=s:degf,value=n:3.10927777777777806e2}],[s:0 C,s:temperature,{},{amount=n:0.00000000000000000e0,ok=true,per=s:degc,unit=s:degc,value=n:2.73149999999999977e2}],[s:-10 degC,s:temperature,{},{amount=n:-1.00000000000000000e1,ok=true,per=s:degc,unit=s:degc,value=n:2.63149999999999977e2}],[s:32 F,s:temperature,{},{amount=n:3.20000000000000000e1,ok=true,per=s:degf,unit=s:degf,value=n:2.73149999999999977e2}],[s:45°30'15",s:angle,{},{amount=n:4.55041666666666700e1,ok=true,per=s:deg,unit=s:dms,value=n:7.94197531709586402e-1}],[s:45 deg,s:angle,{},{amount=n:4.50000000000000000e1,ok=true,per=s:deg,unit=s:deg,value=n:7.85398163397448279e-1}],[s:1.5 rad,s:angle,{},{amount=n:1.50000000000000000e0,ok=true,per=s:rad,unit=s:rad,value=n:1.50000000000000000e0}],[s:200 gon,s:angle,{},{amount=n:2.00000000000000000e2,ok=true,per=s:gon,unit=s:gon,value=n:3.14159265358979312e0}],[s:2:1,s:slope,{},{amount=n:2.00000000000000000e0,ok=true,per=s:riserun,unit=s:riserun,value=n:2.00000000000000000e0}],[s:25%,s:slope,{},{amount=n:2.50000000000000000e1,ok=true,per=s:pct,unit=s:pct,value=n:2.50000000000000000e-1}],[s:1:3,s:slope,{},{amount=n:3.33333333333333315e-1,ok=true,per=s:riserun,unit=s:riserun,value=n:3.33333333333333315e-1}],[s:3 H:1 V,s:slope,{},{amount=n:3.00000000000000000e0,ok=true,per=s:hv,unit=s:hv,value=n:3.33333333333333315e-1}],[s:1 V:3 H,s:slope,{},{amount=n:3.33333333333333315e-1,ok=true,per=s:riserun,unit=s:riserun,value=n:3.33333333333333315e-1}],[s:1 in 3,s:slope,{},{amount=n:3.33333333333333315e-1,ok=true,per=s:riserun,unit=s:riserun,value=n:3.33333333333333315e-1}],[s:5,s:slope,{unit=s:pct},{amount=n:5.00000000000000000e0,ok=true,per=s:pct,unit=s:pct,value=n:5.00000000000000028e-2}],[s:,s:length,{},{code=s:empty,ok=false}],[s:abc,s:length,{},{code=s:number,ok=false}],[s:5 zz,s:length,{},{code=s:unit,ok=false}],[s:5 m,s:mass,{},{code=s:unit,ok=false}],[s:-,s:length,{},{code=s:number,ok=false}],[s:+5 m,s:length,{},{amount=n:5.00000000000000000e0,ok=true,per=s:m,unit=s:m,value=n:5.00000000000000000e0}],[s:5.5',s:length,{},{amount=n:6.60000000000000000e1,ok=true,per=s:in,unit=s:ft-in,value=n:1.67639999999999989e0}],[s:6",s:length,{},{amount=n:6.00000000000000000e0,ok=true,per=s:in,unit=s:ft-in,value=n:1.52400000000000008e-1}],[s:12-1/2",s:length,{},{amount=n:1.25000000000000000e1,ok=true,per=s:in,unit=s:ft-in,value=n:3.17500000000000004e-1}],[s:3/4 in,s:length,{},{code=s:unit,ok=false}],[s:5 m,s:mass,{unit=s:kg},{code=s:unit,ok=false}],[s:1e2 mm,s:length,{},{amount=n:1.00000000000000000e2,ok=true,per=s:mm,unit=s:mm,value=n:1.00000000000000006e-1}],[s:1/0 m,s:length,{},{code=s:unit,ok=false}],[s:3 in 1,s:slope,{},{amount=n:3.00000000000000000e0,ok=true,per=s:riserun,unit=s:riserun,value=n:3.00000000000000000e0}],[s:66.7%,s:slope,{},{amount=n:6.67000000000000028e1,ok=true,per=s:pct,unit=s:pct,value=n:6.67000000000000037e-1}],[s:1:0,s:slope,{},{code=s:number,ok=false}],[s:45°,s:angle,{},{amount=n:4.50000000000000000e1,ok=true,per=s:deg,unit=s:deg,value=n:7.85398163397448279e-1}],[s:12',s:length,{},{amount=n:1.44000000000000000e2,ok=true,per=s:in,unit=s:ft-in,value=n:3.65759999999999996e0}]],parseTo=[[s:3 yd,s:length,s:ft,{},{amount=n:3.00000000000000000e0,ok=true,per=s:yd,unit=s:yd,value=n:9.00000000000000000e0}],[s:1 m,s:length,s:cm,{},{amount=n:1.00000000000000000e0,ok=true,per=s:m,unit=s:m,value=n:1.00000000000000000e2}],[s:100°F,s:temperature,s:degc,{},{amount=n:1.00000000000000000e2,ok=true,per=s:degf,unit=s:degf,value=n:3.77777777777777786e1}],[s:2:1,s:slope,s:pct,{},{amount=n:2.00000000000000000e0,ok=true,per=s:riserun,unit=s:riserun,value=n:2.00000000000000000e2}],[s:25%,s:slope,s:hv,{},{amount=n:2.50000000000000000e1,ok=true,per=s:pct,unit=s:pct,value=n:4.00000000000000000e0}],[s:5,s:length,s:mm,{unit=s:m},{amount=n:5.00000000000000000e0,ok=true,per=s:m,unit=s:m,value=n:5.00000000000000000e3}],[s:x,s:length,s:m,{},{code=s:number,ok=false}],[s:12'-6 1/2",s:length,s:m,{},{amount=n:1.50500000000000000e2,ok=true,per=s:in,unit=s:ft-in,value=n:3.82270000000000021e0}]],prefs={init={choicesAngle=[s:deg,s:dms,s:gon,s:rad],choicesLen=[s:mm,s:ft,s:usft],choicesLenNoOffer=[s:um,s:mm,s:cm,s:m,s:km,s:mil,s:in,s:ft,s:ft-in,s:usft,s:yd,s:mi],choicesOfferOnly=[s:nope],defaultAngle=s:deg,defaultLen=s:mm,isOnMm=true,starLen=null,stored=null,unitsOnAngle=[s:deg,s:dms,s:rad],unitsOnLen=[s:um,s:mm,s:cm,s:m,s:km,s:mil,s:in,s:ft,s:ft-in,s:usft,s:yd,s:mi]},steps=[{isOn=false,label=s:off-mm,stored={on={length=[s:um,s:cm,s:m,s:km,s:mil,s:in,s:ft,s:ft-in,s:usft,s:yd,s:mi]},star={},v=n:1.00000000000000000e0},unitsOn=[s:um,s:cm,s:m,s:km,s:mil,s:in,s:ft,s:ft-in,s:usft,s:yd,s:mi]},{label=s:on-mm,stored={on={length=[s:um,s:mm,s:cm,s:m,s:km,s:mil,s:in,s:ft,s:ft-in,s:usft,s:yd,s:mi]},star={},v=n:1.00000000000000000e0},unitsOn=[s:um,s:mm,s:cm,s:m,s:km,s:mil,s:in,s:ft,s:ft-in,s:usft,s:yd,s:mi]},{defOffer=s:mm,defOwn=s:km,label=s:star-km,star=s:km,stored={on={length=[s:um,s:mm,s:cm,s:m,s:km,s:mil,s:in,s:ft,s:ft-in,s:usft,s:yd,s:mi]},star={length=s:km},v=n:1.00000000000000000e0},unitsOn=[s:um,s:mm,s:cm,s:m,s:km,s:mil,s:in,s:ft,s:ft-in,s:usft,s:yd,s:mi]},{label=s:star-dm,star=s:dm,stored={on={length=[s:um,s:mm,s:cm,s:m,s:km,s:mil,s:in,s:ft,s:ft-in,s:usft,s:yd,s:mi,s:dm]},star={length=s:dm},v=n:1.00000000000000000e0},unitsOn=[s:um,s:mm,s:cm,s:dm,s:m,s:km,s:mil,s:in,s:ft,s:ft-in,s:usft,s:yd,s:mi]},{label=s:off-dm,star=null,stored={on={length=[s:um,s:mm,s:cm,s:m,s:km,s:mil,s:in,s:ft,s:ft-in,s:usft,s:yd,s:mi]},star={},v=n:1.00000000000000000e0},unitsOn=[s:um,s:mm,s:cm,s:m,s:km,s:mil,s:in,s:ft,s:ft-in,s:usft,s:yd,s:mi]},{label=s:star-ft,star=s:ft,stored={on={length=[s:um,s:mm,s:cm,s:m,s:km,s:mil,s:in,s:ft,s:ft-in,s:usft,s:yd,s:mi]},star={length=s:ft},v=n:1.00000000000000000e0},unitsOn=[s:um,s:mm,s:cm,s:m,s:km,s:mil,s:in,s:ft,s:ft-in,s:usft,s:yd,s:mi]},{label=s:reset-len,star=null,stored=null,unitsOn=[s:um,s:mm,s:cm,s:m,s:km,s:mil,s:in,s:ft,s:ft-in,s:usft,s:yd,s:mi]},{choices=[s:deg,s:gon],label=s:angle,star=s:gon,stored={on={angle=[s:deg,s:dms,s:gon]},star={angle=s:gon},v=n:1.00000000000000000e0},unitsOn=[s:deg,s:dms,s:gon]},{label=s:reset-all,starAngle=null,stored=null,unitsOnAngle=[s:deg,s:dms,s:rad],unitsOnLen=[s:um,s:mm,s:cm,s:m,s:km,s:mil,s:in,s:ft,s:ft-in,s:usft,s:yd,s:mi]},{label=s:bad-id,stored=null},{label=s:bad-star,star=null,stored=null},{label=s:clear-star,stored=null},{choicesNoOffer=[s:um,s:mm,s:cm,s:km,s:mil,s:in,s:ft-in,s:usft,s:yd,s:mi],choicesOffer=[s:mm,s:km],label=s:two-off,stored={on={length=[s:um,s:mm,s:cm,s:km,s:mil,s:in,s:ft-in,s:usft,s:yd,s:mi]},star={},v=n:1.00000000000000000e0},unitsOn=[s:um,s:mm,s:cm,s:km,s:mil,s:in,s:ft-in,s:usft,s:yd,s:mi]}]},readNumber=[[s:6,n:6.00000000000000000e0],[s:6.5,n:6.50000000000000000e0],[s:6 1/2,n:6.50000000000000000e0],[s:6-1/2,n:6.50000000000000000e0],[s:1/2,n:5.00000000000000000e-1],[s: 12 ,n:1.20000000000000000e1],[s:1e2,n:1.00000000000000000e2],[s:1/0,null],[s:6 1/0,null],[s:abc,null],[s:,null],[s:.5,n:5.00000000000000000e-1],[s:12ft,null],[s:3 3/4,n:3.75000000000000000e0],[s:3- 1/2,n:3.50000000000000000e0],[s:0.5 1/2,null],[s:6. 1/2,null],[s:1e-3,n:1.00000000000000002e-3],[s:  2.5  ,n:2.50000000000000000e0]],toBase=[[n:1.00000000000000000e0,s:ft,n:3.04800000000000015e-1],[n:1.00000000000000000e0,s:in,n:2.53999999999999990e-2],[n:1.00000000000000000e2,s:deg,n:1.74532925199432953e0],[n:0.00000000000000000e0,s:degc,n:2.73149999999999977e2],[n:3.20000000000000000e1,s:degf,n:2.73149999999999977e2],[n:2.00000000000000000e0,s:pct,n:2.00000000000000004e-2],[n:3.00000000000000000e0,s:hv,n:3.33333333333333315e-1],[n:1.00000000000000000e0,s:acre,n:4.04685642240000016e3],[n:1.00000000000000000e0,s:ft-in,n:3.04800000000000015e-1],[n:1.00000000000000000e0,s:zz,null]],unitName=[[s:m,s:m],[s:m,s:meter],[s:zz,s:zz],[s:ft-in,s:ft-in],[s:degc,s:X]],units=[{bare=null,cs=false,d=n:1.00000000000000000e9,dec=n:0.00000000000000000e0,factor=n:1.00000000000000006e-9,id=s:nm,ins=n:1.20000000000000000e1,kind=s:length,mark=s:nm,marks=[s:nm,s:nanometre,s:nanometres,s:nanometer,s:nanometers],n=n:1.00000000000000000e0,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:SI prefix nano 10^-9 (SI Brochure, 9th ed.),sys=s:metric},{bare=null,cs=false,d=n:1.00000000000000000e6,dec=n:1.00000000000000000e0,factor=n:9.99999999999999955e-7,id=s:um,ins=n:1.30000000000000000e1,kind=s:length,mark=s:µm,marks=[s:µm,s:μm,s:um,s:micron,s:microns,s:micrometre,s:micrometres,s:micrometer,s:micrometers],n=n:1.00000000000000000e0,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:SI prefix micro 10^-6,sys=s:metric},{bare=null,cs=false,d=n:1.00000000000000000e3,dec=n:1.00000000000000000e0,factor=n:1.00000000000000002e-3,id=s:mm,ins=n:4.00000000000000000e0,kind=s:length,mark=s:mm,marks=[s:mm,s:millimetre,s:millimetres,s:millimeter,s:millimeters],n=n:1.00000000000000000e0,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:SI prefix milli 10^-3,sys=s:metric},{bare=null,cs=false,d=n:1.00000000000000000e2,dec=n:2.00000000000000000e0,factor=n:1.00000000000000002e-2,id=s:cm,ins=n:5.00000000000000000e0,kind=s:length,mark=s:cm,marks=[s:cm,s:centimetre,s:centimetres,s:centimeter,s:centimeters],n=n:1.00000000000000000e0,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:SI prefix centi 10^-2,sys=s:metric},{bare=null,cs=false,d=n:1.00000000000000000e1,dec=n:2.00000000000000000e0,factor=n:1.00000000000000006e-1,id=s:dm,ins=n:1.40000000000000000e1,kind=s:length,mark=s:dm,marks=[s:dm,s:decimetre,s:decimetres,s:decimeter,s:decimeters],n=n:1.00000000000000000e0,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:SI prefix deci 10^-1,sys=s:metric},{bare=null,cs=false,d=n:1.00000000000000000e0,dec=n:3.00000000000000000e0,factor=n:1.00000000000000000e0,id=s:m,ins=n:6.00000000000000000e0,kind=s:length,mark=s:m,marks=[s:m,s:metre,s:metres,s:meter,s:meters],n=n:1.00000000000000000e0,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:SI base unit,sys=s:metric},{bare=null,cs=false,d=n:1.00000000000000000e0,dec=n:3.00000000000000000e0,factor=n:1.00000000000000000e1,id=s:dam,ins=n:1.50000000000000000e1,kind=s:length,mark=s:dam,marks=[s:dam,s:decametre,s:decametres,s:decameter,s:decameters],n=n:1.00000000000000000e1,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:SI prefix deca 10^1,sys=s:metric},{bare=null,cs=false,d=n:1.00000000000000000e0,dec=n:3.00000000000000000e0,factor=n:1.00000000000000000e2,id=s:hm,ins=n:1.60000000000000000e1,kind=s:length,mark=s:hm,marks=[s:hm,s:hectometre,s:hectometres,s:hectometer,s:hectometers],n=n:1.00000000000000000e2,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:SI prefix hecto 10^2,sys=s:metric},{bare=null,cs=false,d=n:1.00000000000000000e0,dec=n:3.00000000000000000e0,factor=n:1.00000000000000000e3,id=s:km,ins=n:7.00000000000000000e0,kind=s:length,mark=s:km,marks=[s:km,s:kilometre,s:kilometres,s:kilometer,s:kilometers],n=n:1.00000000000000000e3,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:SI prefix kilo 10^3,sys=s:metric},{bare=null,cs=false,d=n:1.00000000000000000e7,dec=n:1.00000000000000000e0,factor=n:2.54000000000000008e-5,id=s:mil,ins=n:9.00000000000000000e0,kind=s:length,mark=s:mil,marks=[s:mil,s:mils,s:thou],n=n:2.54000000000000000e2,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:1/1000 in,sys=s:imperial},{bare=null,cs=false,d=n:1.00000000000000000e4,dec=n:3.00000000000000000e0,factor=n:2.53999999999999990e-2,id=s:in,ins=n:1.00000000000000000e0,kind=s:length,mark=s:in,marks=[s:in,s:",s:inch,s:inches],n=n:2.54000000000000000e2,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:25.4 mm exactly (International Yard and Pound Agreement, 1959),sys=s:imperial},{bare=null,cs=false,d=n:1.00000000000000000e4,dec=n:2.00000000000000000e0,factor=n:3.04800000000000015e-1,id=s:ft,ins=n:2.00000000000000000e0,kind=s:length,mark=s:ft,marks=[s:ft,s:',s:foot,s:feet],n=n:3.04800000000000000e3,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:12 in = 0.3048 m (1959),sys=s:imperial},{bare=s:in,cs=false,d=n:1.00000000000000000e4,dec=n:0.00000000000000000e0,factor=n:3.04800000000000015e-1,id=s:ft-in,ins=null,kind=s:length,mark=s:ft-in,marks=[s:ft-in],n=n:3.04800000000000000e3,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:feet and inches (the international foot): 12'-6 1/2",sys=s:imperial},{bare=null,cs=false,d=n:3.93700000000000000e3,dec=n:2.00000000000000000e0,factor=n:3.04800609601219186e-1,id=s:usft,ins=n:2.10000000000000000e1,kind=s:length,mark=s:US ft,marks=[s:US ft,s:usft,s:ftUS,s:ft US,s:sft,s:US survey ft,s:US survey foot,s:US survey feet,s:survey ft,s:survey foot,s:survey feet],n=n:1.20000000000000000e3,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:1200/3937 m (Mendenhall Order, 1893; kept for surveys, Federal Register 85 FR 62698),sys=s:us},{bare=null,cs=false,d=n:1.00000000000000000e4,dec=n:2.00000000000000000e0,factor=n:9.14399999999999991e-1,id=s:yd,ins=n:1.00000000000000000e1,kind=s:length,mark=s:yd,marks=[s:yd,s:yard,s:yards],n=n:9.14400000000000000e3,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:0.9144 m exactly (1959) = 3 ft,sys=s:imperial},{bare=null,cs=false,d=n:1.00000000000000000e4,dec=n:2.00000000000000000e0,factor=n:5.02920000000000034e0,id=s:rod,ins=null,kind=s:length,mark=s:rd,marks=[s:rd,s:rod,s:rods,s:pole,s:perch],n=n:5.02920000000000000e4,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:16.5 ft (NIST Handbook 44, 2023, App. C),sys=s:imperial},{bare=null,cs=false,d=n:1.00000000000000000e6,dec=n:2.00000000000000000e0,factor=n:2.01168000000000013e-1,id=s:link,ins=null,kind=s:length,mark=s:li,marks=[s:li,s:lk,s:link,s:links],n=n:2.01168000000000000e5,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:0.66 ft = 1/100 chain (NIST HB 44 App. C),sys=s:imperial},{bare=null,cs=false,d=n:1.00000000000000000e4,dec=n:2.00000000000000000e0,factor=n:2.01168000000000013e1,id=s:chain,ins=null,kind=s:length,mark=s:ch,marks=[s:ch,s:chain,s:chains],n=n:2.01168000000000000e5,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:66 ft = 4 rods (NIST HB 44 App. C),sys=s:imperial},{bare=null,cs=false,d=n:1.00000000000000000e3,dec=n:3.00000000000000000e0,factor=n:2.01168000000000006e2,id=s:fur,ins=null,kind=s:length,mark=s:fur,marks=[s:fur,s:furlong,s:furlongs],n=n:2.01168000000000000e5,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:660 ft = 10 chains (NIST HB 44 App. C),sys=s:imperial},{bare=null,cs=false,d=n:1.00000000000000000e3,dec=n:3.00000000000000000e0,factor=n:1.60934400000000005e3,id=s:mi,ins=n:3.00000000000000000e0,kind=s:length,mark=s:mi,marks=[s:mi,s:mile,s:miles],n=n:1.60934400000000000e6,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:5280 ft = 1609.344 m,sys=s:imperial},{bare=null,cs=false,d=n:3.93700000000000000e3,dec=n:3.00000000000000000e0,factor=n:1.60934721869443729e3,id=s:usmi,ins=n:2.40000000000000000e1,kind=s:length,mark=s:US mi,marks=[s:US mi,s:usmi,s:mi US,s:US survey mi,s:US survey mile,s:US survey miles,s:survey mi,s:survey mile,s:survey miles],n=n:6.33600000000000000e6,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:5280 US survey ft,sys=s:us},{bare=null,cs=true,d=n:1.00000000000000000e0,dec=n:3.00000000000000000e0,factor=n:1.85200000000000000e3,id=s:nmi,ins=null,kind=s:length,mark=s:nmi,marks=[s:nmi,s:NM,s:n mile,s:nautical mile,s:nautical miles],n=n:1.85200000000000000e3,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:1852 m exactly (International Hydrographic Conference, 1929; NIST SP 811),sys=s:nautical},{bare=null,cs=false,d=n:1.00000000000000000e4,dec=n:2.00000000000000000e0,factor=n:1.82879999999999998e0,id=s:fathom,ins=null,kind=s:length,mark=s:ftm,marks=[s:ftm,s:fathom,s:fathoms],n=n:1.82880000000000000e4,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:6 ft = 2 yd (NIST HB 44 App. C),sys=s:imperial},{bare=null,cs=false,d=n:7.20000000000000000e5,dec=n:1.00000000000000000e0,factor=n:3.52777777777777757e-4,id=s:pt,ins=null,kind=s:length,mark=s:pt,marks=[s:pt,s:point,s:points],n=n:2.54000000000000000e2,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:1/72 in (the desktop / PDF point),sys=s:any},{bare=null,cs=false,d=n:6.00000000000000000e4,dec=n:2.00000000000000000e0,factor=n:4.23333333333333374e-3,id=s:pc,ins=null,kind=s:length,mark=s:pc,marks=[s:pc,s:pica,s:picas],n=n:2.54000000000000000e2,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:12 points = 1/6 in,sys=s:any},{bare=null,cs=false,d=n:1.00000000000000000e6,dec=n:0.00000000000000000e0,factor=n:9.99999999999999955e-7,id=s:mm2,ins=null,kind=s:area,mark=s:mm²,marks=[s:mm²,s:mm2,s:mm^2,s:sq mm,s:sq. mm,s:square mm],n=n:1.00000000000000000e0,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:(10^-3 m)^2,sys=s:metric},{bare=null,cs=false,d=n:1.00000000000000000e4,dec=n:1.00000000000000000e0,factor=n:1.00000000000000005e-4,id=s:cm2,ins=null,kind=s:area,mark=s:cm²,marks=[s:cm²,s:cm2,s:cm^2,s:sq cm,s:sq. cm,s:square cm],n=n:1.00000000000000000e0,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:(10^-2 m)^2,sys=s:metric},{bare=null,cs=false,d=n:1.00000000000000000e0,dec=n:2.00000000000000000e0,factor=n:1.00000000000000000e0,id=s:m2,ins=null,kind=s:area,mark=s:m²,marks=[s:m²,s:sqm,s:m2,s:m^2,s:sq m,s:sq. m,s:square m],n=n:1.00000000000000000e0,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:SI derived unit,sys=s:metric},{bare=null,cs=false,d=n:1.00000000000000000e0,dec=n:2.00000000000000000e0,factor=n:1.00000000000000000e2,id=s:are,ins=null,kind=s:area,mark=s:a,marks=[s:a,s:are,s:ares],n=n:1.00000000000000000e2,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:100 m² (SI Brochure, Table 8),sys=s:metric},{bare=null,cs=false,d=n:1.00000000000000000e0,dec=n:3.00000000000000000e0,factor=n:1.00000000000000000e4,id=s:ha,ins=null,kind=s:area,mark=s:ha,marks=[s:ha,s:hectare,s:hectares],n=n:1.00000000000000000e4,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:100 a = 10^4 m² (SI Brochure, Table 8),sys=s:metric},{bare=null,cs=false,d=n:1.00000000000000000e0,dec=n:4.00000000000000000e0,factor=n:1.00000000000000000e6,id=s:km2,ins=null,kind=s:area,mark=s:km²,marks=[s:km²,s:km2,s:km^2,s:sq km,s:sq. km,s:square km],n=n:1.00000000000000000e6,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:(10^3 m)^2,sys=s:metric},{bare=null,cs=false,d=n:2.50000000000000000e7,dec=n:1.00000000000000000e0,factor=n:6.45159999999999983e-4,id=s:in2,ins=null,kind=s:area,mark=s:in²,marks=[s:in²,s:sqin,s:in2,s:in^2,s:sq in,s:sq. in,s:square in],n=n:1.61290000000000000e4,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:(0.0254 m)^2 = 0.00064516 m²,sys=s:imperial},{bare=null,cs=false,d=n:1.00000000000000000e8,dec=n:1.00000000000000000e0,factor=n:9.29030400000000062e-2,id=s:ft2,ins=null,kind=s:area,mark=s:ft²,marks=[s:ft²,s:sqft,s:SF,s:sf,s:ft2,s:ft^2,s:sq ft,s:sq. ft,s:square ft],n=n:9.29030400000000000e6,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:(0.3048 m)^2 = 0.09290304 m²,sys=s:imperial},{bare=null,cs=false,d=n:6.25000000000000000e7,dec=n:2.00000000000000000e0,factor=n:8.36127359999999986e-1,id=s:yd2,ins=null,kind=s:area,mark=s:yd²,marks=[s:yd²,s:sqyd,s:SY,s:sy,s:yd2,s:yd^2,s:sq yd,s:sq. yd,s:square yd],n=n:5.22579600000000000e7,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:9 ft² = 0.83612736 m²,sys=s:imperial},{bare=null,cs=false,d=n:1.00000000000000000e6,dec=n:2.00000000000000000e0,factor=n:9.29030400000000078e0,id=s:square,ins=null,kind=s:area,mark=s:sq,marks=[s:sq,s:SQ,s:square,s:squares],n=n:9.29030400000000000e6,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:100 ft² (roofing),sys=s:imperial},{bare=null,cs=false,d=n:1.00000000000000000e7,dec=n:3.00000000000000000e0,factor=n:1.01171410560000004e3,id=s:rood,ins=null,kind=s:area,mark=s:ro,marks=[s:ro,s:rood,s:roods],n=n:1.01171410560000000e10,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:1/4 acre = 1210 yd²,sys=s:imperial},{bare=null,cs=false,d=n:1.00000000000000000e7,dec=n:3.00000000000000000e0,factor=n:4.04685642240000016e3,id=s:acre,ins=null,kind=s:area,mark=s:ac,marks=[s:ac,s:acre,s:acres],n=n:4.04685642240000000e10,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:43 560 ft² = 10 square chains (international foot),sys=s:imperial},{bare=null,cs=false,d=n:1.00000000000000000e6,dec=n:4.00000000000000000e0,factor=n:2.58998811033600010e6,id=s:mi2,ins=null,kind=s:area,mark=s:mi²,marks=[s:mi²,s:sqmi,s:mi2,s:mi^2,s:sq mi,s:sq. mi,s:square mi],n=n:2.58998811033600000e12,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:640 acres = (1609.344 m)^2,sys=s:imperial},{bare=null,cs=false,d=n:1.00000000000000000e9,dec=n:0.00000000000000000e0,factor=n:1.00000000000000006e-9,id=s:mm3,ins=null,kind=s:volume,mark=s:mm³,marks=[s:mm³,s:mm3,s:mm^3,s:cu mm,s:cu. mm,s:cubic mm],n=n:1.00000000000000000e0,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:(10^-3 m)^3,sys=s:metric},{bare=null,cs=false,d=n:1.00000000000000000e6,dec=n:1.00000000000000000e0,factor=n:9.99999999999999955e-7,id=s:cm3,ins=null,kind=s:volume,mark=s:cm³,marks=[s:cm³,s:cc,s:ccm,s:cm3,s:cm^3,s:cu cm,s:cu. cm,s:cubic cm],n=n:1.00000000000000000e0,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:(10^-2 m)^3,sys=s:metric},{bare=null,cs=false,d=n:1.00000000000000000e6,dec=n:0.00000000000000000e0,factor=n:9.99999999999999955e-7,id=s:ml,ins=null,kind=s:volume,mark=s:mL,marks=[s:mL,s:ml,s:millilitre,s:millilitres,s:milliliter,s:milliliters],n=n:1.00000000000000000e0,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:1 cm³ (CGPM 1964),sys=s:metric},{bare=null,cs=false,d=n:1.00000000000000000e3,dec=n:2.00000000000000000e0,factor=n:1.00000000000000002e-3,id=s:l,ins=null,kind=s:volume,mark=s:L,marks=[s:L,s:l,s:litre,s:litres,s:liter,s:liters],n=n:1.00000000000000000e0,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:1 dm³ (CGPM 1964),sys=s:metric},{bare=null,cs=false,d=n:1.00000000000000000e0,dec=n:3.00000000000000000e0,factor=n:1.00000000000000000e0,id=s:m3,ins=null,kind=s:volume,mark=s:m³,marks=[s:m³,s:m3,s:m^3,s:cu m,s:cu. m,s:cubic m],n=n:1.00000000000000000e0,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:SI derived unit,sys=s:metric},{bare=null,cs=false,d=n:1.25000000000000000e11,dec=n:1.00000000000000000e0,factor=n:1.63870639999999992e-5,id=s:in3,ins=null,kind=s:volume,mark=s:in³,marks=[s:in³,s:in3,s:in^3,s:cu in,s:cu. in,s:cubic in],n=n:2.04838300000000000e6,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:(0.0254 m)^3 = 16.387064 cm³,sys=s:imperial},{bare=null,cs=false,d=n:1.25000000000000000e11,dec=n:2.00000000000000000e0,factor=n:2.83168465920000008e-2,id=s:ft3,ins=null,kind=s:volume,mark=s:ft³,marks=[s:ft³,s:CF,s:cf,s:ft3,s:ft^3,s:cu ft,s:cu. ft,s:cubic ft],n=n:3.53960582400000000e9,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:(0.3048 m)^3 = 0.028316846592 m³,sys=s:imperial},{bare=null,cs=false,d=n:1.25000000000000000e11,dec=n:2.00000000000000000e0,factor=n:7.64554857984000025e-1,id=s:yd3,ins=null,kind=s:volume,mark=s:yd³,marks=[s:yd³,s:CY,s:cy,s:cubic yards,s:yd3,s:yd^3,s:cu yd,s:cu. yd,s:cubic yd],n=n:9.55693572480000000e10,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:27 ft³ = 0.764554857984 m³,sys=s:imperial},{bare=null,cs=false,d=n:1.25000000000000000e11,dec=n:2.00000000000000000e0,factor=n:3.78541178400000015e-3,id=s:gal,ins=null,kind=s:volume,mark=s:US gal,marks=[s:US gal,s:gal,s:USgal,s:gallon,s:gallons,s:US gallon,s:US gallons],n=n:4.73176473000000000e8,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:231 in³ (US liquid gallon) = 3.785411784 L,sys=s:us},{bare=null,cs=false,d=n:1.00000000000000000e8,dec=n:2.00000000000000000e0,factor=n:4.54609000000000003e-3,id=s:impgal,ins=null,kind=s:volume,mark=s:imp gal,marks=[s:imp gal,s:impgal,s:UK gal,s:imperial gallon,s:imperial gallons],n=n:4.54609000000000000e5,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:4.54609 L exactly (UK Weights and Measures Act 1985),sys=s:imperial},{bare=null,cs=false,d=n:1.25000000000000000e11,dec=n:1.00000000000000000e0,factor=n:2.35973721600000021e-3,id=s:bf,ins=null,kind=s:volume,mark=s:FBM,marks=[s:FBM,s:fbm,s:BF,s:bf,s:bd ft,s:bdft,s:board foot,s:board feet],n=n:2.94967152000000000e8,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:144 in³ (1 ft × 1 ft × 1 in),sys=s:us},{bare=null,cs=false,d=n:1.25000000000000000e10,dec=n:3.00000000000000000e0,factor=n:1.23348183754751994e3,id=s:acft,ins=null,kind=s:volume,mark=s:ac-ft,marks=[s:ac-ft,s:ac ft,s:acre-ft,s:acre-foot,s:acre-feet,s:AF,s:af],n=n:1.54185229693440000e13,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:43 560 ft³ (an acre one foot deep),sys=s:us},{bare=null,cs=false,d=n:1.00000000000000000e6,dec=n:1.00000000000000000e0,factor=n:9.99999999999999955e-7,id=s:mg,ins=null,kind=s:mass,mark=s:mg,marks=[s:mg,s:milligram,s:milligrams],n=n:1.00000000000000000e0,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:SI prefix milli of the gram, 10^-6 kg,sys=s:metric},{bare=null,cs=false,d=n:1.00000000000000000e3,dec=n:1.00000000000000000e0,factor=n:1.00000000000000002e-3,id=s:g,ins=null,kind=s:mass,mark=s:g,marks=[s:g,s:gram,s:grams,s:gm],n=n:1.00000000000000000e0,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:1/1000 kg (SI),sys=s:metric},{bare=null,cs=false,d=n:1.00000000000000000e0,dec=n:2.00000000000000000e0,factor=n:1.00000000000000000e0,id=s:kg,ins=null,kind=s:mass,mark=s:kg,marks=[s:kg,s:kilogram,s:kilograms,s:kilo,s:kilos,s:kgs],n=n:1.00000000000000000e0,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:SI base unit,sys=s:metric},{bare=null,cs=false,d=n:1.00000000000000000e0,dec=n:3.00000000000000000e0,factor=n:1.00000000000000000e3,id=s:tonne,ins=null,kind=s:mass,mark=s:t,marks=[s:t,s:tonne,s:tonnes,s:metric ton,s:metric tons,s:mt],n=n:1.00000000000000000e3,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:1000 kg (SI Brochure, Table 8),sys=s:metric},{bare=null,cs=false,d=n:1.00000000000000000e12,dec=n:2.00000000000000000e0,factor=n:2.83495231250000014e-2,id=s:oz,ins=null,kind=s:mass,mark=s:oz,marks=[s:oz,s:ounce,s:ounces],n=n:2.83495231250000000e10,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:1/16 lb (avoirdupois),sys=s:imperial},{bare=null,cs=false,d=n:1.00000000000000000e8,dec=n:2.00000000000000000e0,factor=n:4.53592370000000022e-1,id=s:lb,ins=null,kind=s:mass,mark=s:lb,marks=[s:lb,s:lbs,s:pound,s:pounds,s:#],n=n:4.53592370000000000e7,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:0.45359237 kg exactly (International Yard and Pound Agreement, 1959),sys=s:imperial},{bare=null,cs=false,d=n:1.00000000000000000e5,dec=n:3.00000000000000000e0,factor=n:9.07184740000000033e2,id=s:ton,ins=null,kind=s:mass,mark=s:ton,marks=[s:ton,s:tons,s:short ton,s:short tons,s:US ton,s:US tons,s:tn],n=n:9.07184740000000000e7,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:2000 lb (US short ton, NIST Handbook 44 App. C),sys=s:us},{bare=null,cs=false,d=n:1.00000000000000000e7,dec=n:3.00000000000000000e0,factor=n:1.01604690879999998e3,id=s:lton,ins=null,kind=s:mass,mark=s:long ton,marks=[s:long ton,s:long ton,s:long tons,s:UK ton,s:UK tons,s:imperial ton,s:imperial tons],n=n:1.01604690880000000e10,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:2240 lb (UK long ton, NIST Handbook 44 App. C),sys=s:imperial},{bare=null,cs=true,d=n:1.00000000000000000e0,dec=n:2.00000000000000000e0,factor=n:1.00000000000000000e0,id=s:kelvin,ins=null,kind=s:temperature,mark=s:K,marks=[s:K,s:kelvin,s:kelvins],n=n:1.00000000000000000e0,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:SI base unit,sys=s:metric},{bare=null,cs=false,d=n:1.00000000000000000e0,dec=n:1.00000000000000000e0,factor=n:1.00000000000000000e0,id=s:degc,ins=null,kind=s:temperature,mark=s:°C,marks=[s:°C,s:C,s:degC,s:deg C,s:℃,s:celsius,s:centigrade,s:degrees C,s:degrees celsius],n=n:1.00000000000000000e0,on=true,pi=false,pre=n:2.73149999999999977e2,src=s:K − 273.15 (SI Brochure, 9th ed.),sys=s:metric},{bare=null,cs=false,d=n:9.00000000000000000e0,dec=n:1.00000000000000000e0,factor=n:5.55555555555555580e-1,id=s:degf,ins=null,kind=s:temperature,mark=s:°F,marks=[s:°F,s:F,s:degF,s:deg F,s:℉,s:fahrenheit,s:degrees F,s:degrees fahrenheit],n=n:5.00000000000000000e0,on=true,pi=false,pre=n:4.59670000000000016e2,src=s:(°F + 459.67) × 5/9 K,sys=s:us},{bare=null,cs=false,d=n:9.00000000000000000e0,dec=n:1.00000000000000000e0,factor=n:5.55555555555555580e-1,id=s:degr,ins=null,kind=s:temperature,mark=s:°R,marks=[s:°R,s:R,s:degR,s:deg R,s:rankine],n=n:5.00000000000000000e0,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:5/9 K, zero at absolute zero,sys=s:us},{bare=null,cs=false,d=n:1.80000000000000000e2,dec=n:2.00000000000000000e0,factor=n:1.74532925199432955e-2,id=s:deg,ins=null,kind=s:angle,mark=s:°,marks=[s:°,s:deg,s:degree,s:degrees],n=n:1.00000000000000000e0,on=true,pi=true,pre=n:0.00000000000000000e0,src=s:π/180 rad,sys=s:any},{bare=s:deg,cs=false,d=n:1.80000000000000000e2,dec=n:0.00000000000000000e0,factor=n:1.74532925199432955e-2,id=s:dms,ins=null,kind=s:angle,mark=s:°'",marks=[s:°'"],n=n:1.00000000000000000e0,on=true,pi=true,pre=n:0.00000000000000000e0,src=s:degrees, minutes (1/60°) and seconds (1/3600°),sys=s:any},{bare=null,cs=false,d=n:2.00000000000000000e2,dec=n:3.00000000000000000e0,factor=n:1.57079632679489670e-2,id=s:gon,ins=null,kind=s:angle,mark=s:gon,marks=[s:gon,s:gons,s:grad,s:grads,s:g,s:ᵍ],n=n:1.00000000000000000e0,on=false,pi=true,pre=n:0.00000000000000000e0,src=s:π/200 rad (ISO 80000-3),sys=s:any},{bare=null,cs=false,d=n:1.00000000000000000e0,dec=n:4.00000000000000000e0,factor=n:1.00000000000000000e0,id=s:rad,ins=null,kind=s:angle,mark=s:rad,marks=[s:rad,s:radian,s:radians],n=n:1.00000000000000000e0,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:SI derived unit,sys=s:any},{bare=null,cs=false,d=n:1.00000000000000000e2,dec=n:2.00000000000000000e0,factor=n:1.00000000000000002e-2,id=s:pct,ins=null,kind=s:slope,mark=s:%,marks=[s:%],n=n:1.00000000000000000e0,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:rise / run × 100,sys=s:any},{bare=null,cs=false,d=n:1.00000000000000000e0,dec=n:2.00000000000000000e0,factor=n:1.00000000000000000e0,id=s:hv,ins=null,kind=s:slope,mark=s:H:V,marks=[s:H:V],n=n:1.00000000000000000e0,on=true,pi=false,pre=n:0.00000000000000000e0,src=s:run : rise (3:1 = 3 across for 1 up),sys=s:any},{bare=null,cs=false,d=n:1.00000000000000000e0,dec=n:2.00000000000000000e0,factor=n:1.00000000000000000e0,id=s:riserun,ins=null,kind=s:slope,mark=s:rise:run,marks=[s:rise:run],n=n:1.00000000000000000e0,on=false,pi=false,pre=n:0.00000000000000000e0,src=s:rise : run (1:3, 2:1, a roof pitch 6:12),sys=s:any}]}"#;

fn norm_num(x: f64) -> String {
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
fn sv(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}
fn pnorm(r: Result<T::Parsed, T::ParseCode>) -> Value {
    match r {
        Ok(p) => json!({"ok": true, "value": p.value, "unit": p.unit, "amount": p.amount, "per": p.per}),
        Err(c) => json!({"ok": false, "code": c.code()}),
    }
}
fn fmt_opts(o: &Value) -> T::FormatOpts {
    T::FormatOpts {
        dec: o.get("dec").and_then(|v| v.as_u64()).map(|x| x as u8),
        den: o.get("den").and_then(|v| v.as_u64()).unwrap_or(16) as u32,
        mark: o.get("mark") != Some(&json!(false)),
        trim: o.get("trim") != Some(&json!(false)),
    }
}
fn stored(p: &UnitPrefs) -> Value {
    let j = p.to_json();
    let on_empty = j.get("on").and_then(|v| v.as_object()).map(|m| m.is_empty()).unwrap_or(true);
    let star_empty = j.get("star").and_then(|v| v.as_object()).map(|m| m.is_empty()).unwrap_or(true);
    if on_empty && star_empty { Value::Null } else { j }
}
fn refresh(p: &mut UnitPrefs) -> Value {
    let st = stored(p);
    *p = UnitPrefs::from_json(if st.is_null() { None } else { Some(&st) });
    st
}

fn summary() -> Value {
    let units: Vec<Value> = T::UNITS
        .iter()
        .map(|u| {
            json!({
                "id": u.id, "kind": u.kind, "mark": u.mark, "n": u.n, "d": u.d, "pi": u.pi, "factor": u.factor(), "on": u.on,
                "dec": u.dec, "ins": u.ins, "sys": u.sys, "pre": u.pre, "bare": u.bare, "src": u.src, "cs": u.cs, "marks": u.marks
            })
        })
        .collect();
    let factor: Vec<Value> =
        ["m", "ft", "in", "mm", "deg", "gon", "pct", "hv", "degc", "degf", "acre", "ft2", "m3", "l", "nmi", "usft", "zz", ""]
            .iter()
            .map(|id| json!([id, T::factor(id)]))
            .collect();
    let exact: Vec<Value> = ["m", "ft", "deg", "degc", "hv", "zz"]
        .iter()
        .map(|id| {
            let e = match T::exact(id) {
                Some(e) => json!({"n": e.n, "d": e.d, "pi": e.pi}),
                None => Value::Null,
            };
            json!([id, e])
        })
        .collect();
    let convert_cases: [(f64, &str, &str); 14] = [
        (1.0, "ft", "m"),
        (1.0, "m", "ft"),
        (100.0, "deg", "rad"),
        (1.0, "acre", "ft2"),
        (2.0, "pct", "hv"),
        (0.0, "degc", "degf"),
        (32.0, "degf", "degc"),
        (1.0, "ft", "usft"),
        (1.0, "ft", "kg"),
        (1.0, "m", "m"),
        (1.0, "ft-in", "in"),
        (12.0, "in", "ft-in"),
        (1.0, "l", "m3"),
        (1.0, "deg", "gon"),
    ];
    let convert: Vec<Value> = convert_cases.iter().map(|&(v, f, t)| json!([v, f, t, T::convert(v, f, t)])).collect();
    let to_base: Vec<Value> = [
        (1.0, "ft"),
        (1.0, "in"),
        (100.0, "deg"),
        (0.0, "degc"),
        (32.0, "degf"),
        (2.0, "pct"),
        (3.0, "hv"),
        (1.0, "acre"),
        (1.0, "ft-in"),
        (1.0, "zz"),
    ]
    .iter()
    .map(|&(v, id)| json!([v, id, T::to_base(v, id)]))
    .collect();
    let from_base: Vec<Value> = [
        (1.0, "ft"),
        (1.0, "in"),
        (1.0, "deg"),
        (273.15, "degc"),
        (273.15, "degf"),
        (0.02, "pct"),
        (1.0 / 3.0, "hv"),
        (4046.8564224, "acre"),
        (0.3048, "ft-in"),
    ]
    .iter()
    .map(|&(v, id)| json!([v, id, T::from_base(v, id)]))
    .collect();
    let a = 0.7853981633974483_f64;
    let angle = json!([[a, T::angle_to_slope(a), T::slope_to_angle(T::angle_to_slope(a))], [0.0, 0.0, 0.0]]);
    let mark_cases = [
        ("nm", "length"),
        ("NM", "length"),
        ("Nm", "length"),
        ("m", "length"),
        ("M", "length"),
        ("ft", "length"),
        ("in", "length"),
        ("'", "length"),
        ("\"", "length"),
        ("µm", "length"),
        ("um", "length"),
        ("micron", "length"),
        ("sq ft", "area"),
        ("ft2", "area"),
        ("ft^2", "area"),
        ("square ft", "area"),
        ("cu m", "volume"),
        ("m3", "volume"),
        ("l", "volume"),
        ("deg", "angle"),
        ("°", "angle"),
        ("gon", "angle"),
        ("g", "angle"),
        ("rad", "angle"),
        ("C", "temperature"),
        ("c", "temperature"),
        ("K", "temperature"),
        ("k", "temperature"),
        ("°C", "temperature"),
        ("%", "slope"),
        ("H:V", "slope"),
        ("h:v", "slope"),
        ("pct", "slope"),
        ("x", "length"),
        ("  ft  ", "length"),
        ("US ft", "length"),
        ("sft", "length"),
    ];
    let marks: Vec<Value> = mark_cases.iter().map(|&(m, k)| json!([m, k, T::unit_of_mark(m, k)])).collect();
    let read_number: Vec<Value> = [
        "6", "6.5", "6 1/2", "6-1/2", "1/2", " 12 ", "1e2", "1/0", "6 1/0", "abc", "", ".5", "12ft", "3 3/4", "3- 1/2", "0.5 1/2",
        "6. 1/2", "1e-3", "  2.5  ",
    ]
    .iter()
    .map(|s| json!([s, T::read_number(s)]))
    .collect();
    let parse_cases: Vec<(&str, &str, Option<&str>)> = vec![
        ("5", "length", Some("m")),
        ("5", "length", None),
        ("5 ft", "length", None),
        ("12'-6 1/2\"", "length", None),
        ("3 yd 2 ft", "length", None),
        ("6 ft 3 in", "length", None),
        ("1/2", "length", Some("in")),
        ("2 1/2 m", "length", None),
        ("-3.5 m", "length", None),
        ("100°F", "temperature", None),
        ("0 C", "temperature", None),
        ("-10 degC", "temperature", None),
        ("32 F", "temperature", None),
        ("45°30'15\"", "angle", None),
        ("45 deg", "angle", None),
        ("1.5 rad", "angle", None),
        ("200 gon", "angle", None),
        ("2:1", "slope", None),
        ("25%", "slope", None),
        ("1:3", "slope", None),
        ("3 H:1 V", "slope", None),
        ("1 V:3 H", "slope", None),
        ("1 in 3", "slope", None),
        ("5", "slope", Some("pct")),
        ("", "length", None),
        ("abc", "length", None),
        ("5 zz", "length", None),
        ("5 m", "mass", None),
        ("-", "length", None),
        ("+5 m", "length", None),
        ("5.5'", "length", None),
        ("6\"", "length", None),
        ("12-1/2\"", "length", None),
        ("3/4 in", "length", None),
        ("5 m", "mass", Some("kg")),
        ("1e2 mm", "length", None),
        ("1/0 m", "length", None),
        ("3 in 1", "slope", None),
        ("66.7%", "slope", None),
        ("1:0", "slope", None),
        ("45°", "angle", None),
        ("12'", "length", None),
    ];
    let parse: Vec<Value> = parse_cases
        .iter()
        .map(|&(t, k, bu)| json!([t, k, bu.map(|u| json!({"unit": u})).unwrap_or_else(|| json!({})), pnorm(T::parse(t, k, bu))]))
        .collect();
    let parse_to_cases: Vec<(&str, &str, &str, Option<&str>)> = vec![
        ("3 yd", "length", "ft", None),
        ("1 m", "length", "cm", None),
        ("100°F", "temperature", "degc", None),
        ("2:1", "slope", "pct", None),
        ("25%", "slope", "hv", None),
        ("5", "length", "mm", Some("m")),
        ("x", "length", "m", None),
        ("12'-6 1/2\"", "length", "m", None),
    ];
    let parse_to: Vec<Value> = parse_to_cases
        .iter()
        .map(|&(t, k, to, bu)| {
            json!([t, k, to, bu.map(|u| json!({"unit": u})).unwrap_or_else(|| json!({})), pnorm(T::parse_to(t, k, to, bu))])
        })
        .collect();
    let fmt_cases: Vec<(f64, &str, Value)> = vec![
        (3.81, "ft-in", json!({})),
        (0.785398, "dms", json!({})),
        (1.0 / 3.0, "hv", json!({})),
        (2.0, "riserun", json!({})),
        (0.0, "hv", json!({})),
        (0.5, "riserun", json!({})),
        (1.0, "m", json!({})),
        (1.0, "m", json!({"mark": false})),
        (0.5, "mm", json!({})),
        (100.0, "deg", json!({})),
        (273.15, "degc", json!({})),
        (1.0, "pct", json!({})),
        (1.0, "acme", json!({})),
        (1.23456, "m", json!({"dec": 2})),
        (1.5, "m", json!({"dec": 0})),
        (2.0, "m", json!({"trim": false, "dec": 2})),
        (3.81, "ft-in", json!({"den": 8})),
        (-3.81, "ft-in", json!({})),
        (0.5, "ft-in", json!({})),
        (1.5, "dms", json!({"dec": 1})),
        (-0.5, "dms", json!({})),
        (0.333333, "hv", json!({"dec": 0})),
        (1.0, "km", json!({})),
        (273.15, "degf", json!({})),
        (1.0, "deg", json!({})),
        (1.0, "°", json!({})),
        (0.0, "m", json!({})),
    ];
    let format: Vec<Value> = fmt_cases.iter().map(|(v, id, o)| json!([v, id, o, T::format(*v, id, fmt_opts(o))])).collect();
    let tr_meter = |k: &str| if k == "shell.units.m" { "meter".to_string() } else { k.to_string() };
    let tr_x = |_: &str| "X".to_string();
    let unit_name = json!([
        ["m", T::unit_name("m", None)],
        ["m", T::unit_name("m", Some(&tr_meter))],
        ["zz", T::unit_name("zz", None)],
        ["ft-in", T::unit_name("ft-in", None)],
        ["degc", T::unit_name("degc", Some(&tr_x))]
    ]);
    let by_insunits: Vec<Value> =
        [1.0, 2.0, 4.0, 6.0, 21.0, 0.0, 99.0, 4.7].iter().map(|c| json!([c, T::by_insunits(*c as i32)])).collect();
    let insunits_of: Vec<Value> =
        ["in", "ft", "mm", "m", "usft", "acre", "kg", "zz"].iter().map(|id| json!([id, T::insunits_of(id)])).collect();
    // ---- prefs
    let mut p = UnitPrefs::from_json(None);
    let init = json!({
        "unitsOnLen": p.units_on("length"), "unitsOnAngle": p.units_on("angle"), "isOnMm": p.is_on("mm"), "starLen": p.star_of("length"),
        "choicesLen": p.choices("length", Some(&sv(&["mm", "ft"])), &sv(&["usft"])),
        "choicesLenNoOffer": p.choices("length", None, &[]),
        "choicesAngle": p.choices("angle", None, &sv(&["gon"])),
        "choicesOfferOnly": p.choices("length", Some(&sv(&["nope"])), &[]),
        "defaultLen": p.default_unit("length", Some(&sv(&["mm", "ft"])), Some("mm")),
        "defaultAngle": p.default_unit("angle", None, Some("deg")),
        "stored": stored(&p),
    });
    let mut steps: Vec<Value> = Vec::new();
    p.set_on("mm", false);
    let st = refresh(&mut p);
    steps.push(json!({"label": "off-mm", "stored": st, "unitsOn": p.units_on("length"), "isOn": p.is_on("mm")}));
    p.set_on("mm", true);
    let st = refresh(&mut p);
    steps.push(json!({"label": "on-mm", "stored": st, "unitsOn": p.units_on("length")}));
    p.set_star("length", Some("km"));
    let st = refresh(&mut p);
    steps.push(json!({"label": "star-km", "stored": st, "unitsOn": p.units_on("length"), "star": p.star_of("length"), "defOwn": p.default_unit("length", None, Some("mm")), "defOffer": p.default_unit("length", Some(&sv(&["mm", "ft"])), Some("mm"))}));
    p.set_star("length", Some("dm"));
    let st = refresh(&mut p);
    steps.push(json!({"label": "star-dm", "stored": st, "unitsOn": p.units_on("length"), "star": p.star_of("length")}));
    p.set_on("dm", false);
    let st = refresh(&mut p);
    steps.push(json!({"label": "off-dm", "stored": st, "unitsOn": p.units_on("length"), "star": p.star_of("length")}));
    p.set_star("length", Some("ft"));
    let st = refresh(&mut p);
    steps.push(json!({"label": "star-ft", "stored": st, "unitsOn": p.units_on("length"), "star": p.star_of("length")}));
    p.reset_units(Some("length"));
    let st = refresh(&mut p);
    steps.push(json!({"label": "reset-len", "stored": st, "unitsOn": p.units_on("length"), "star": p.star_of("length")}));
    p.set_star("angle", Some("gon"));
    p.set_on("rad", false);
    let st = refresh(&mut p);
    steps.push(json!({"label": "angle", "stored": st, "unitsOn": p.units_on("angle"), "star": p.star_of("angle"), "choices": p.choices("angle", Some(&sv(&["deg", "rad", "gon"])), &[])}));
    p.reset_units(None);
    let st = refresh(&mut p);
    steps.push(json!({"label": "reset-all", "stored": st, "unitsOnLen": p.units_on("length"), "unitsOnAngle": p.units_on("angle"), "starAngle": p.star_of("angle")}));
    p.set_on("zz", true);
    let st = refresh(&mut p);
    steps.push(json!({"label": "bad-id", "stored": st}));
    p.set_star("length", Some("zz"));
    let st = refresh(&mut p);
    steps.push(json!({"label": "bad-star", "stored": st, "star": p.star_of("length")}));
    p.set_star("length", None);
    let st = refresh(&mut p);
    steps.push(json!({"label": "clear-star", "stored": st}));
    p.set_on("m", false);
    p.set_on("ft", false);
    let st = refresh(&mut p);
    steps.push(json!({"label": "two-off", "stored": st, "unitsOn": p.units_on("length"), "choicesNoOffer": p.choices("length", None, &[]), "choicesOffer": p.choices("length", Some(&sv(&["mm", "km"])), &[])}));
    let _ = PREFS_KEY;
    let base: serde_json::Map<String, Value> = T::BASE.iter().map(|(k, v)| (k.to_string(), json!(v))).collect();
    json!({
        "kinds": T::KINDS, "base": Value::Object(base), "units": units, "count": T::UNITS.len(), "factor": factor, "exact": exact,
        "convert": convert, "toBase": to_base, "fromBase": from_base, "angle": angle, "marks": marks, "readNumber": read_number,
        "parse": parse, "parseTo": parse_to, "format": format, "unitName": unit_name, "byInsunits": by_insunits, "insunitsOf": insunits_of,
        "prefs": {"init": init, "steps": steps},
    })
}

#[test]
fn unit_table_prefs_oracle() {
    let got = canon(&summary());
    if got != ORACLE {
        let i = got.bytes().zip(ORACLE.bytes()).position(|(a, b)| a != b).unwrap_or(got.len().min(ORACLE.len()));
        let lo = i.saturating_sub(200);
        panic!(
            "units oracle mismatch at byte {i}:\n got: {}\nwant: {}",
            &got[lo..(i + 300).min(got.len())],
            &ORACLE[lo..(i + 300).min(ORACLE.len())]
        );
    }
}
