//! Oracle from node with app/render/engines.js at modelcraft-v0.14.0: cleanEngineOpts, validateEngine,
//! createRegistry (register/unregister/get/ids/resolve/describe), defaultEngine and saveDefaultEngine.
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use cc_m3d::engines::{
    Availability, BUILTIN, ENGINE_KEY, ENGINE_KINDS, EngineFns, EngineStorage, FIELD_TYPES, GPL_PROGRAMS, Registry, WHERES,
    clean_engine_opts, create_registry, default_engine, save_default_engine, validate_engine,
};
use cc_m3d::js::num_str;
use serde_json::{Map, Value, json};

const ORACLE: &str = r####"{"dims":[0,["fast","pt"],["internal","render","link","open"],["web","studio"],["select","number","check","text"],"cc-render:engine",["blender"]],"cleanOpts":[{"sel":"a","num":5,"free":2,"lo":0,"hi":9,"chk":true,"chk0":false,"chkNo":false,"txt":"hi","txtNo":"","odd":"d"},{"sel":"a","num":7,"free":2.5,"lo":-9,"hi":3,"chk":false,"chk0":true,"chkNo":false,"txt":"ok","txtNo":"","odd":"d"},{"sel":1,"num":7,"free":1,"lo":0,"hi":0,"chk":true,"chk0":false,"chkNo":false,"txt":"hi","txtNo":"","odd":"d"},{"sel":null,"num":5,"free":5,"lo":3,"hi":9,"chk":true,"chk0":false,"chkNo":false,"txt":"abc","txtNo":"","odd":"d"},{"sel":"a","num":5,"free":2,"lo":0,"hi":-4,"chk":true,"chk0":false,"chkNo":false,"txt":"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx","txtNo":"","odd":"d"},{"sel":"1","num":0,"free":0,"lo":0,"hi":9,"chk":true,"chk0":false,"chkNo":false,"txt":"hi","txtNo":"","odd":"d"},{"sel":"a","num":5,"free":2,"lo":0,"hi":9,"chk":true,"chk0":false,"chkNo":false,"txt":"hi","txtNo":"","odd":"d"},{"sel":"a","num":5,"free":2,"lo":0,"hi":9,"chk":true,"chk0":false,"chkNo":false,"txt":"hi","txtNo":"","odd":"d"},{"sel":"a","num":5,"free":2,"lo":0,"hi":9,"chk":true,"chk0":false,"chkNo":false,"txt":"hi","txtNo":"","odd":"d"},{"sel":"a","num":5,"free":2,"lo":0,"hi":9,"chk":true,"chk0":false,"chkNo":false,"txt":"hi","txtNo":"","odd":"d"},{"sel":"a","num":5,"free":2,"lo":0,"hi":9,"chk":true,"chk0":false,"chkNo":false,"txt":"hi","txtNo":"","odd":"d"},{},{},{"c":"","d":"z","e":8,"f":5,"g":100,"h":7,"j":true},{"undefined":3}],"cleanCases":[{"v":{},"fields":[{"key":"sel","type":"select","options":[{"value":"a"},{"value":1},{"value":null}],"default":"a"},{"key":"num","type":"number","min":0,"max":10,"default":5},{"key":"free","type":"number","default":2},{"key":"lo","type":"number","min":-5,"default":0},{"key":"hi","type":"number","max":3,"default":9},{"key":"chk","type":"check","default":true},{"key":"chk0","type":"check","default":0},{"key":"chkNo","type":"check"},{"key":"txt","type":"text","default":"hi"},{"key":"txtNo","type":"text"},{"key":"odd","type":"weird","default":"d"}],"out":{"sel":"a","num":5,"free":2,"lo":0,"hi":9,"chk":true,"chk0":false,"chkNo":false,"txt":"hi","txtNo":"","odd":"d"}},{"v":{"sel":"a","num":7,"free":2.5,"lo":-9,"hi":99,"chk":false,"chk0":true,"txt":"ok"},"fields":[{"key":"sel","type":"select","options":[{"value":"a"},{"value":1},{"value":null}],"default":"a"},{"key":"num","type":"number","min":0,"max":10,"default":5},{"key":"free","type":"number","default":2},{"key":"lo","type":"number","min":-5,"default":0},{"key":"hi","type":"number","max":3,"default":9},{"key":"chk","type":"check","default":true},{"key":"chk0","type":"check","default":0},{"key":"chkNo","type":"check"},{"key":"txt","type":"text","default":"hi"},{"key":"txtNo","type":"text"},{"key":"odd","type":"weird","default":"d"}],"out":{"sel":"a","num":7,"free":2.5,"lo":-9,"hi":3,"chk":false,"chk0":true,"chkNo":false,"txt":"ok","txtNo":"","odd":"d"}},{"v":{"sel":1,"num":"7","free":true,"lo":null,"hi":"","chk":"yes","chk0":1,"txt":42},"fields":[{"key":"sel","type":"select","options":[{"value":"a"},{"value":1},{"value":null}],"default":"a"},{"key":"num","type":"number","min":0,"max":10,"default":5},{"key":"free","type":"number","default":2},{"key":"lo","type":"number","min":-5,"default":0},{"key":"hi","type":"number","max":3,"default":9},{"key":"chk","type":"check","default":true},{"key":"chk0","type":"check","default":0},{"key":"chkNo","type":"check"},{"key":"txt","type":"text","default":"hi"},{"key":"txtNo","type":"text"},{"key":"odd","type":"weird","default":"d"}],"out":{"sel":1,"num":7,"free":1,"lo":0,"hi":0,"chk":true,"chk0":false,"chkNo":false,"txt":"hi","txtNo":"","odd":"d"}},{"v":{"sel":null,"num":"abc","free":[5],"lo":" 3 ","hi":[1,2],"chk":null,"txt":"a\u0001b\u001fc"},"fields":[{"key":"sel","type":"select","options":[{"value":"a"},{"value":1},{"value":null}],"default":"a"},{"key":"num","type":"number","min":0,"max":10,"default":5},{"key":"free","type":"number","default":2},{"key":"lo","type":"number","min":-5,"default":0},{"key":"hi","type":"number","max":3,"default":9},{"key":"chk","type":"check","default":true},{"key":"chk0","type":"check","default":0},{"key":"chkNo","type":"check"},{"key":"txt","type":"text","default":"hi"},{"key":"txtNo","type":"text"},{"key":"odd","type":"weird","default":"d"}],"out":{"sel":null,"num":5,"free":5,"lo":3,"hi":9,"chk":true,"chk0":false,"chkNo":false,"txt":"abc","txtNo":"","odd":"d"}},{"v":{"sel":"z","num":"NaN","free":{},"lo":false,"hi":"-4","txt":"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"},"fields":[{"key":"sel","type":"select","options":[{"value":"a"},{"value":1},{"value":null}],"default":"a"},{"key":"num","type":"number","min":0,"max":10,"default":5},{"key":"free","type":"number","default":2},{"key":"lo","type":"number","min":-5,"default":0},{"key":"hi","type":"number","max":3,"default":9},{"key":"chk","type":"check","default":true},{"key":"chk0","type":"check","default":0},{"key":"chkNo","type":"check"},{"key":"txt","type":"text","default":"hi"},{"key":"txtNo","type":"text"},{"key":"odd","type":"weird","default":"d"}],"out":{"sel":"a","num":5,"free":2,"lo":0,"hi":-4,"chk":true,"chk0":false,"chkNo":false,"txt":"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx","txtNo":"","odd":"d"}},{"v":{"sel":"1","num":null,"free":"","lo":"Infinity","hi":"x","txt":null},"fields":[{"key":"sel","type":"select","options":[{"value":"a"},{"value":1},{"value":null}],"default":"a"},{"key":"num","type":"number","min":0,"max":10,"default":5},{"key":"free","type":"number","default":2},{"key":"lo","type":"number","min":-5,"default":0},{"key":"hi","type":"number","max":3,"default":9},{"key":"chk","type":"check","default":true},{"key":"chk0","type":"check","default":0},{"key":"chkNo","type":"check"},{"key":"txt","type":"text","default":"hi"},{"key":"txtNo","type":"text"},{"key":"odd","type":"weird","default":"d"}],"out":{"sel":"1","num":0,"free":0,"lo":0,"hi":9,"chk":true,"chk0":false,"chkNo":false,"txt":"hi","txtNo":"","odd":"d"}},{"v":null,"fields":[{"key":"sel","type":"select","options":[{"value":"a"},{"value":1},{"value":null}],"default":"a"},{"key":"num","type":"number","min":0,"max":10,"default":5},{"key":"free","type":"number","default":2},{"key":"lo","type":"number","min":-5,"default":0},{"key":"hi","type":"number","max":3,"default":9},{"key":"chk","type":"check","default":true},{"key":"chk0","type":"check","default":0},{"key":"chkNo","type":"check"},{"key":"txt","type":"text","default":"hi"},{"key":"txtNo","type":"text"},{"key":"odd","type":"weird","default":"d"}],"out":{"sel":"a","num":5,"free":2,"lo":0,"hi":9,"chk":true,"chk0":false,"chkNo":false,"txt":"hi","txtNo":"","odd":"d"}},{"fields":[{"key":"sel","type":"select","options":[{"value":"a"},{"value":1},{"value":null}],"default":"a"},{"key":"num","type":"number","min":0,"max":10,"default":5},{"key":"free","type":"number","default":2},{"key":"lo","type":"number","min":-5,"default":0},{"key":"hi","type":"number","max":3,"default":9},{"key":"chk","type":"check","default":true},{"key":"chk0","type":"check","default":0},{"key":"chkNo","type":"check"},{"key":"txt","type":"text","default":"hi"},{"key":"txtNo","type":"text"},{"key":"odd","type":"weird","default":"d"}],"out":{"sel":"a","num":5,"free":2,"lo":0,"hi":9,"chk":true,"chk0":false,"chkNo":false,"txt":"hi","txtNo":"","odd":"d"}},{"v":[1],"fields":[{"key":"sel","type":"select","options":[{"value":"a"},{"value":1},{"value":null}],"default":"a"},{"key":"num","type":"number","min":0,"max":10,"default":5},{"key":"free","type":"number","default":2},{"key":"lo","type":"number","min":-5,"default":0},{"key":"hi","type":"number","max":3,"default":9},{"key":"chk","type":"check","default":true},{"key":"chk0","type":"check","default":0},{"key":"chkNo","type":"check"},{"key":"txt","type":"text","default":"hi"},{"key":"txtNo","type":"text"},{"key":"odd","type":"weird","default":"d"}],"out":{"sel":"a","num":5,"free":2,"lo":0,"hi":9,"chk":true,"chk0":false,"chkNo":false,"txt":"hi","txtNo":"","odd":"d"}},{"v":"str","fields":[{"key":"sel","type":"select","options":[{"value":"a"},{"value":1},{"value":null}],"default":"a"},{"key":"num","type":"number","min":0,"max":10,"default":5},{"key":"free","type":"number","default":2},{"key":"lo","type":"number","min":-5,"default":0},{"key":"hi","type":"number","max":3,"default":9},{"key":"chk","type":"check","default":true},{"key":"chk0","type":"check","default":0},{"key":"chkNo","type":"check"},{"key":"txt","type":"text","default":"hi"},{"key":"txtNo","type":"text"},{"key":"odd","type":"weird","default":"d"}],"out":{"sel":"a","num":5,"free":2,"lo":0,"hi":9,"chk":true,"chk0":false,"chkNo":false,"txt":"hi","txtNo":"","odd":"d"}},{"v":42,"fields":[{"key":"sel","type":"select","options":[{"value":"a"},{"value":1},{"value":null}],"default":"a"},{"key":"num","type":"number","min":0,"max":10,"default":5},{"key":"free","type":"number","default":2},{"key":"lo","type":"number","min":-5,"default":0},{"key":"hi","type":"number","max":3,"default":9},{"key":"chk","type":"check","default":true},{"key":"chk0","type":"check","default":0},{"key":"chkNo","type":"check"},{"key":"txt","type":"text","default":"hi"},{"key":"txtNo","type":"text"},{"key":"odd","type":"weird","default":"d"}],"out":{"sel":"a","num":5,"free":2,"lo":0,"hi":9,"chk":true,"chk0":false,"chkNo":false,"txt":"hi","txtNo":"","odd":"d"}},{"v":{"sel":"a"},"fields":"nope","out":{}},{"v":{"sel":"a"},"fields":null,"out":{}},{"v":{"e":99,"f":7,"g":100},"fields":[{"key":"a","type":"select","options":[{"value":"x"}]},{"key":"b","type":"number"},{"key":"c","type":"text","default":null},{"key":"d","type":"select","options":[],"default":"z"},{"key":"e","type":"number","min":"2","max":"8","default":4},{"key":"f","type":"number","min":10,"max":5,"default":4},{"key":"g","type":"number","min":null,"max":null,"default":4},{"key":"h","type":"text","default":7},{"key":"i","type":"select","options":[{"value":"undefined"}],"default":"y"},{"key":"j","type":"check","default":[]},{"key":"k","type":"select","options":[{"value":"a"},{"nope":1}],"default":"a"}],"out":{"c":"","d":"z","e":8,"f":5,"g":100,"h":7,"j":true}},{"v":{"b":1},"fields":[{"type":"number","default":3}],"out":{"undefined":3}}],"cleanFields":[{"key":"sel","type":"select","options":[{"value":"a"},{"value":1},{"value":null}],"default":"a"},{"key":"num","type":"number","min":0,"max":10,"default":5},{"key":"free","type":"number","default":2},{"key":"lo","type":"number","min":-5,"default":0},{"key":"hi","type":"number","max":3,"default":9},{"key":"chk","type":"check","default":true},{"key":"chk0","type":"check","default":0},{"key":"chkNo","type":"check"},{"key":"txt","type":"text","default":"hi"},{"key":"txtNo","type":"text"},{"key":"odd","type":"weird","default":"d"}],"cleanFields2":[{"key":"a","type":"select","options":[{"value":"x"}]},{"key":"b","type":"number"},{"key":"c","type":"text","default":null},{"key":"d","type":"select","options":[],"default":"z"},{"key":"e","type":"number","min":"2","max":"8","default":4},{"key":"f","type":"number","min":10,"max":5,"default":4},{"key":"g","type":"number","min":null,"max":null,"default":4},{"key":"h","type":"text","default":7},{"key":"i","type":"select","options":[{"value":"undefined"}],"default":"y"},{"key":"j","type":"check","default":[]},{"key":"k","type":"select","options":[{"value":"a"},{"nope":1}],"default":"a"}],"validate":[{"name":"null","def":null,"fns":{"available":false,"render":false,"send":false},"res":{"ok":false,"problems":["not_object"]}},{"name":"num","def":42,"fns":{"available":false,"render":false,"send":false},"res":{"ok":false,"problems":["not_object"]}},{"name":"str","def":"x","fns":{"available":false,"render":false,"send":false},"res":{"ok":false,"problems":["not_object"]}},{"name":"arr","def":[],"fns":{"available":false,"render":false,"send":false},"res":{"ok":false,"problems":["bad_id","no_name","bad_kind","bad_where","no_available"]}},{"name":"empty","def":{},"fns":{"available":false,"render":false,"send":false},"res":{"ok":false,"problems":["bad_id","no_name","bad_kind","bad_where","no_available"]}},{"name":"okRender","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","studio"]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":true,"problems":[]}},{"name":"okInternal","def":{"id":"fast","name":"Fast","kind":"internal","where":["web"],"settings":[]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":true,"problems":[]}},{"name":"okLink","def":{"id":"ue","nameKey":"render.engine.ue","kind":"link","where":["studio"]},"fns":{"available":true,"render":false,"send":true},"res":{"ok":true,"problems":[]}},{"name":"okOpen","def":{"id":"prog","name":"Prog","kind":"open","where":["studio"]},"fns":{"available":true,"render":false,"send":true},"res":{"ok":true,"problems":[]}},{"name":"noFns","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","studio"]},"fns":{"available":false,"render":false,"send":false},"res":{"ok":false,"problems":["no_available","no_render"]}},{"name":"noRender","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","studio"]},"fns":{"available":true,"render":false,"send":false},"res":{"ok":false,"problems":["no_render"]}},{"name":"noAvailable","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","studio"]},"fns":{"available":false,"render":true,"send":false},"res":{"ok":false,"problems":["no_available"]}},{"name":"badId","def":{"id":"Bad Id","name":"Mine","kind":"render","where":["web","studio"]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["bad_id"]}},{"name":"emptyId","def":{"id":"","name":"Mine","kind":"render","where":["web","studio"]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["bad_id"]}},{"name":"numId","def":{"id":42,"name":"Mine","kind":"render","where":["web","studio"]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["bad_id"]}},{"name":"gplId","def":{"id":"blender","name":"Mine","kind":"render","where":["web","studio"]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["gpl_program"]}},{"name":"gplOpen","def":{"id":"open.Blender","name":"Mine","kind":"render","where":["web","studio"]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["bad_id"]}},{"name":"gplProgram","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","studio"],"programId":"x.blender"},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["gpl_program"]}},{"name":"progNum","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","studio"],"programId":42},"fns":{"available":true,"render":true,"send":false},"res":{"ok":true,"problems":[]}},{"name":"nameNum","def":{"id":"my.engine","name":42,"kind":"render","where":["web","studio"],"nameKey":"k"},"fns":{"available":true,"render":true,"send":false},"res":{"ok":true,"problems":[]}},{"name":"nameKeyOnly","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","studio"],"nameKey":"k"},"fns":{"available":true,"render":true,"send":false},"res":{"ok":true,"problems":[]}},{"name":"noName","def":{"id":"my.engine","name":42,"kind":"render","where":["web","studio"]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["no_name"]}},{"name":"badKind","def":{"id":"my.engine","name":"Mine","kind":"x","where":["web","studio"]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["bad_kind"]}},{"name":"noKind","def":{"id":"my.engine","name":"Mine","where":["web","studio"]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["bad_kind"]}},{"name":"badWhere","def":{"id":"my.engine","name":"Mine","kind":"render","where":[]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["bad_where"]}},{"name":"strWhere","def":{"id":"my.engine","name":"Mine","kind":"render","where":"web"},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["bad_where"]}},{"name":"macWhere","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","mac"]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["bad_where"]}},{"name":"noWhere","def":{"id":"my.engine","name":"Mine","kind":"render"},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["bad_where"]}},{"name":"linkNoSend","def":{"id":"my.engine","name":"Mine","kind":"link","where":["web","studio"]},"fns":{"available":true,"render":false,"send":false},"res":{"ok":false,"problems":["no_send"]}},{"name":"openNoSend","def":{"id":"my.engine","name":"Mine","kind":"open","where":["web","studio"]},"fns":{"available":true,"render":false,"send":false},"res":{"ok":false,"problems":["no_send"]}},{"name":"setNull","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","studio"],"settings":null},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["bad_field"]}},{"name":"setObj","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","studio"],"settings":{}},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["bad_field"]}},{"name":"setNullItem","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","studio"],"settings":[null]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["bad_field"]}},{"name":"setNumItem","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","studio"],"settings":[42]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["bad_field"]}},{"name":"setBadKey","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","studio"],"settings":[{"key":"1abc","type":"text"}]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["bad_field"]}},{"name":"setBadKey2","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","studio"],"settings":[{"key":"a-b","type":"text"}]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["bad_field"]}},{"name":"setLongKey","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","studio"],"settings":[{"key":"abbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","type":"text"}]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["bad_field"]}},{"name":"setMaxKey","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","studio"],"settings":[{"key":"Ab_9b_9b_9b_9b_9b_9b_9b_9b_9b_9c","type":"text"}]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":true,"problems":[]}},{"name":"setDup","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","studio"],"settings":[{"key":"a","type":"text"},{"key":"a","type":"check"}]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["bad_field"]}},{"name":"setBadType","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","studio"],"settings":[{"key":"a","type":"color"}]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["bad_field"]}},{"name":"setSelNoOpts","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","studio"],"settings":[{"key":"a","type":"select"}]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["bad_field"]}},{"name":"setSelEmpty","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","studio"],"settings":[{"key":"a","type":"select","options":[]}]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["bad_field"]}},{"name":"setSelObjOpts","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","studio"],"settings":[{"key":"a","type":"select","options":{}}]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["bad_field"]}},{"name":"setSelBadItem","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","studio"],"settings":[{"key":"a","type":"select","options":[{"value":1},{"nope":2}]}]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["bad_field"]}},{"name":"setSelNullItem","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","studio"],"settings":[{"key":"a","type":"select","options":[{"value":1},null]}]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["bad_field"]}},{"name":"setSelNullVal","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","studio"],"settings":[{"key":"a","type":"select","options":[{"value":null}]}]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":true,"problems":[]}},{"name":"setValid","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","studio"],"settings":[{"key":"a","type":"select","options":[{"value":"x"}]},{"key":"b","type":"number"},{"key":"c","type":"check"},{"key":"d","type":"text"}]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":true,"problems":[]}},{"name":"setBadAfter","def":{"id":"my.engine","name":"Mine","kind":"render","where":["web","studio"],"settings":[{"key":"a","type":"text"},{"key":"bad key","type":"text"},{"key":"c","type":"wat"}]},"fns":{"available":true,"render":true,"send":false},"res":{"ok":false,"problems":["bad_field"]}},{"name":"multiProblems","def":{"id":"bad id","kind":"x","where":[],"settings":[{"key":"1","type":"text"}]},"fns":{"available":false,"render":false,"send":false},"res":{"ok":false,"problems":["bad_id","no_name","bad_kind","bad_where","no_available","bad_field"]}}],"regWeb":{"ids0":["fast","pt"],"getFast":{"id":"fast","nameKey":"render.engine.fast","kind":"internal","where":["web","studio"],"settings":[],"queueable":false},"getPt":{"id":"pt","nameKey":"render.engine.pt","kind":"internal","where":["web","studio"],"settings":[],"queueable":true},"hasNope":null,"unregFast":false,"unregNope":false,"regFast":{"ok":false,"id":"fast","problems":["builtin"]},"regPt":{"ok":false,"id":"pt","problems":["builtin"]},"regInvalid":{"ok":false,"id":"bad.one","problems":["no_render"]},"regInvalidNull":{"ok":false,"id":null,"problems":["not_object"]},"regRender":{"ok":true,"id":"my.engine","problems":[]},"regLink":{"ok":true,"id":"ue","problems":[]},"regOpen":{"ok":true,"id":"prog","problems":[]},"regInternalStudio":{"ok":true,"id":"studio.int","problems":[]},"regBroken":{"ok":true,"id":"broken","problems":[]},"regNoAvail":{"ok":false,"id":"noavail","problems":["no_available"]},"regOpenNoNameKey":{"ok":true,"id":"nokey","problems":[]},"regNameNum":{"ok":true,"id":"numname","problems":[]},"regDup":{"ok":true,"id":"my.engine","problems":[]},"regSetEmptyName":{"ok":true,"id":"emptyname","problems":[]},"ids1":["fast","pt","my.engine","ue","prog","studio.int","broken","nokey","numname","emptyname"],"getMy":{"settings":[],"queueable":true,"id":"my.engine","name":"Again","kind":"render","where":["studio"]},"getBroken":{"settings":[],"queueable":true,"id":"broken","name":"Broken","kind":"render","where":["web"]},"describeWeb":[{"id":"fast","kind":"internal","name":"T:render.engine.fast","ok":true,"why":"","version":"","saveOnly":false,"settings":[]},{"id":"pt","kind":"internal","name":"T:render.engine.pt","ok":true,"why":"","version":"","saveOnly":false,"settings":[]},{"id":"my.engine","kind":"render","name":"Again","ok":true,"why":"save_only","version":"","saveOnly":true,"settings":[]},{"id":"ue","kind":"link","name":"UE","ok":true,"why":"save_only","version":"5.4","saveOnly":true,"settings":[]},{"id":"prog","kind":"open","name":"Prog","ok":true,"why":"","version":"","saveOnly":false,"settings":[]},{"id":"studio.int","kind":"internal","name":"SI","ok":false,"why":"studio_only","version":"9","saveOnly":false,"settings":[]},{"id":"broken","kind":"render","name":"Broken","ok":false,"why":"unknown","version":"","saveOnly":false,"settings":[]},{"id":"nokey","kind":"render","name":"","ok":true,"why":"save_only","version":"","saveOnly":true,"settings":[]},{"id":"numname","kind":"render","name":"T:k","ok":true,"why":"","version":"","saveOnly":false,"settings":[]},{"id":"emptyname","kind":"open","ok":true,"why":"save_only","version":"","saveOnly":true,"settings":[]}],"resolve":["fast","fast","fast","my.engine","pt","fast","pt","fast"],"describeNoT":[{"id":"fast","kind":"internal","name":"render.engine.fast","ok":true,"why":"","version":"","saveOnly":false,"settings":[]},{"id":"pt","kind":"internal","name":"render.engine.pt","ok":true,"why":"","version":"","saveOnly":false,"settings":[]},{"id":"my.engine","kind":"render","name":"Again","ok":true,"why":"save_only","version":"","saveOnly":true,"settings":[]},{"id":"ue","kind":"link","name":"UE","ok":true,"why":"save_only","version":"5.4","saveOnly":true,"settings":[]},{"id":"prog","kind":"open","name":"Prog","ok":true,"why":"","version":"","saveOnly":false,"settings":[]},{"id":"studio.int","kind":"internal","name":"SI","ok":false,"why":"studio_only","version":"9","saveOnly":false,"settings":[]},{"id":"broken","kind":"render","name":"Broken","ok":false,"why":"unknown","version":"","saveOnly":false,"settings":[]},{"id":"nokey","kind":"render","name":"","ok":true,"why":"save_only","version":"","saveOnly":true,"settings":[]},{"id":"numname","kind":"render","name":42,"ok":true,"why":"","version":"","saveOnly":false,"settings":[]},{"id":"emptyname","kind":"open","ok":true,"why":"save_only","version":"","saveOnly":true,"settings":[]}],"unregMy":true,"unregMy2":false,"unregBroken":true,"ids2":["fast","pt","ue","prog","studio.int","nokey","numname","emptyname"],"regMyAgain":{"ok":true,"id":"my.engine","problems":[]},"ids3":["fast","pt","ue","prog","studio.int","nokey","numname","emptyname","my.engine"],"changes":12},"regStudio":{"ids0":["fast","pt"],"getFast":{"id":"fast","nameKey":"render.engine.fast","kind":"internal","where":["web","studio"],"settings":[],"queueable":false},"getPt":{"id":"pt","nameKey":"render.engine.pt","kind":"internal","where":["web","studio"],"settings":[],"queueable":true},"hasNope":null,"unregFast":false,"unregNope":false,"regFast":{"ok":false,"id":"fast","problems":["builtin"]},"regPt":{"ok":false,"id":"pt","problems":["builtin"]},"regInvalid":{"ok":false,"id":"bad.one","problems":["no_render"]},"regInvalidNull":{"ok":false,"id":null,"problems":["not_object"]},"regRender":{"ok":true,"id":"my.engine","problems":[]},"regLink":{"ok":true,"id":"ue","problems":[]},"regOpen":{"ok":true,"id":"prog","problems":[]},"regInternalStudio":{"ok":true,"id":"studio.int","problems":[]},"regBroken":{"ok":true,"id":"broken","problems":[]},"regNoAvail":{"ok":false,"id":"noavail","problems":["no_available"]},"regOpenNoNameKey":{"ok":true,"id":"nokey","problems":[]},"regNameNum":{"ok":true,"id":"numname","problems":[]},"regDup":{"ok":true,"id":"my.engine","problems":[]},"regSetEmptyName":{"ok":true,"id":"emptyname","problems":[]},"ids1":["fast","pt","my.engine","ue","prog","studio.int","broken","nokey","numname","emptyname"],"getMy":{"settings":[],"queueable":true,"id":"my.engine","name":"Again","kind":"render","where":["studio"]},"getBroken":{"settings":[],"queueable":true,"id":"broken","name":"Broken","kind":"render","where":["web"]},"describeWeb":[{"id":"fast","kind":"internal","name":"render.engine.fast","ok":true,"why":"","version":"","saveOnly":false,"settings":[]},{"id":"pt","kind":"internal","name":"render.engine.pt","ok":true,"why":"","version":"","saveOnly":false,"settings":[]},{"id":"my.engine","kind":"render","name":"Again","ok":true,"why":"","version":"","saveOnly":false,"settings":[]},{"id":"ue","kind":"link","name":"UE","ok":false,"why":"not_found","version":"5.4","saveOnly":false,"settings":[]},{"id":"prog","kind":"open","name":"Prog","ok":true,"why":"","version":"","saveOnly":false,"settings":[]},{"id":"studio.int","kind":"internal","name":"SI","ok":true,"why":"","version":"9","saveOnly":false,"settings":[]},{"id":"broken","kind":"render","name":"Broken","ok":false,"why":"studio_only","version":"","saveOnly":false,"settings":[]},{"id":"nokey","kind":"render","name":"","ok":true,"why":"","version":"","saveOnly":false,"settings":[]},{"id":"numname","kind":"render","name":42,"ok":false,"why":"studio_only","version":"","saveOnly":false,"settings":[]},{"id":"emptyname","kind":"open","ok":true,"why":"","version":"","saveOnly":false,"settings":[]}],"resolve":["fast","fast","fast","my.engine","pt","fast","pt","fast"],"describeNoT":[{"id":"fast","kind":"internal","name":"render.engine.fast","ok":true,"why":"","version":"","saveOnly":false,"settings":[]},{"id":"pt","kind":"internal","name":"render.engine.pt","ok":true,"why":"","version":"","saveOnly":false,"settings":[]},{"id":"my.engine","kind":"render","name":"Again","ok":true,"why":"","version":"","saveOnly":false,"settings":[]},{"id":"ue","kind":"link","name":"UE","ok":false,"why":"not_found","version":"5.4","saveOnly":false,"settings":[]},{"id":"prog","kind":"open","name":"Prog","ok":true,"why":"","version":"","saveOnly":false,"settings":[]},{"id":"studio.int","kind":"internal","name":"SI","ok":true,"why":"","version":"9","saveOnly":false,"settings":[]},{"id":"broken","kind":"render","name":"Broken","ok":false,"why":"studio_only","version":"","saveOnly":false,"settings":[]},{"id":"nokey","kind":"render","name":"","ok":true,"why":"","version":"","saveOnly":false,"settings":[]},{"id":"numname","kind":"render","name":42,"ok":false,"why":"studio_only","version":"","saveOnly":false,"settings":[]},{"id":"emptyname","kind":"open","ok":true,"why":"","version":"","saveOnly":false,"settings":[]}],"unregMy":true,"unregMy2":false,"unregBroken":true,"ids2":["fast","pt","ue","prog","studio.int","nokey","numname","emptyname"],"regMyAgain":{"ok":true,"id":"my.engine","problems":[]},"ids3":["fast","pt","ue","prog","studio.int","nokey","numname","emptyname","my.engine"],"changes":12},"defaultEngine":["","","","pt","","my.engine","my.engine","my.engine","my.engine","my.engine","my.engine",""],"engineKey":"cc-render:engine"}"####;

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

const AV_RENDER: EngineFns = EngineFns { available: true, render: true, send: false };
const AV_SEND: EngineFns = EngineFns { available: true, render: true, send: true };
const AV_NONE: EngineFns = EngineFns { available: false, render: false, send: false };

fn get_json(reg: &Registry, id: &str) -> Value {
    reg.get(id).map(|e| e.def.clone()).unwrap_or(Value::Null)
}
fn resolve_id(reg: &Registry, settings: Option<&Value>) -> Value {
    match reg.resolve(settings) {
        Some(e) => e.def.get("id").cloned().unwrap_or(Value::Null),
        None => Value::Null,
    }
}
fn describe_json(reg: &Registry, t: Option<&dyn Fn(&str) -> String>) -> Value {
    Value::Array(reg.describe(t).iter().map(|r| r.to_json()).collect())
}

fn registry_run(where_: &str, t: Option<&dyn Fn(&str) -> String>) -> Value {
    let changes = Rc::new(Cell::new(0usize));
    let c2 = changes.clone();
    let mut reg = create_registry(where_);
    reg.set_on_change(Some(Box::new(move || c2.set(c2.get() + 1))));
    let mut log = Map::new();
    log.insert("ids0".into(), json!(reg.ids()));
    log.insert("getFast".into(), get_json(&reg, "fast"));
    log.insert("getPt".into(), get_json(&reg, "pt"));
    log.insert("hasNope".into(), get_json(&reg, "nope"));
    log.insert("unregFast".into(), json!(reg.unregister("fast")));
    log.insert("unregNope".into(), json!(reg.unregister("nope")));
    let reg_fast = reg.register(
        &json!({"id": "fast", "name": "Fast", "kind": "internal", "where": ["web", "studio"], "settings": []}),
        AV_RENDER,
        Availability::ok(),
    );
    log.insert("regFast".into(), reg_fast.to_json());
    let reg_pt = reg.register(
        &json!({"id": "pt", "name": "Path", "kind": "internal", "where": ["web", "studio"], "settings": []}),
        AV_RENDER,
        Availability::ok(),
    );
    log.insert("regPt".into(), reg_pt.to_json());
    let reg_invalid = reg.register(
        &json!({"id": "bad.one", "name": "Bad", "kind": "render", "where": ["web"]}),
        EngineFns { available: true, render: false, send: false },
        Availability::ok(),
    );
    log.insert("regInvalid".into(), reg_invalid.to_json());
    let reg_invalid_null = reg.register(&Value::Null, AV_NONE, Availability::default());
    log.insert("regInvalidNull".into(), reg_invalid_null.to_json());
    let reg_render = reg.register(
        &json!({"id": "my.engine", "name": "MyEngine", "nameKey": "render.engine.my", "kind": "render", "where": ["studio"], "settings": [{"key": "samples", "type": "number", "min": 1, "max": 1000, "default": 64}]}),
        AV_RENDER,
        Availability { ok: true, version: "1.2.3".into(), why: String::new() },
    );
    log.insert("regRender".into(), reg_render.to_json());
    let reg_link = reg.register(
        &json!({"id": "ue", "name": "UE", "kind": "link", "where": ["studio"]}),
        AV_SEND,
        Availability { ok: false, version: "5.4".into(), why: "not_found".into() },
    );
    log.insert("regLink".into(), reg_link.to_json());
    let reg_open = reg.register(
        &json!({"id": "prog", "name": "Prog", "kind": "open", "where": ["web", "studio"], "queueable": true}),
        AV_SEND,
        Availability::ok(),
    );
    log.insert("regOpen".into(), reg_open.to_json());
    let reg_internal_studio = reg.register(
        &json!({"id": "studio.int", "name": "SI", "kind": "internal", "where": ["studio"]}),
        AV_RENDER,
        Availability { ok: true, version: "9".into(), why: String::new() },
    );
    log.insert("regInternalStudio".into(), reg_internal_studio.to_json());
    let reg_broken = reg.register(
        &json!({"id": "broken", "name": "Broken", "kind": "render", "where": ["web"]}),
        AV_RENDER,
        Availability { ok: false, version: String::new(), why: "unknown".into() },
    );
    log.insert("regBroken".into(), reg_broken.to_json());
    let reg_no_avail = reg.register(
        &json!({"id": "noavail", "name": "NA", "kind": "render", "where": ["web"]}),
        EngineFns { available: false, render: true, send: false },
        Availability::ok(),
    );
    log.insert("regNoAvail".into(), reg_no_avail.to_json());
    let reg_open_no_name_key = reg.register(
        &json!({"id": "nokey", "name": "", "nameKey": "", "kind": "render", "where": ["studio"]}),
        AV_RENDER,
        Availability::ok(),
    );
    log.insert("regOpenNoNameKey".into(), reg_open_no_name_key.to_json());
    let reg_name_num = reg.register(
        &json!({"id": "numname", "name": 42, "nameKey": "k", "kind": "render", "where": ["web"]}),
        AV_RENDER,
        Availability::ok(),
    );
    log.insert("regNameNum".into(), reg_name_num.to_json());
    let reg_dup =
        reg.register(&json!({"id": "my.engine", "name": "Again", "kind": "render", "where": ["studio"]}), AV_RENDER, Availability::ok());
    log.insert("regDup".into(), reg_dup.to_json());
    let reg_set_empty_name =
        reg.register(&json!({"id": "emptyname", "name": "", "kind": "open", "where": ["studio"]}), AV_SEND, Availability::ok());
    log.insert("regSetEmptyName".into(), reg_set_empty_name.to_json());
    log.insert("ids1".into(), json!(reg.ids()));
    log.insert("getMy".into(), get_json(&reg, "my.engine"));
    log.insert("getBroken".into(), get_json(&reg, "broken"));
    log.insert("describeWeb".into(), describe_json(&reg, t));
    let mode_hq = json!({"engine": "missing", "mode": "hq"});
    let eng = json!({"engine": "my.engine"});
    let mode_only = json!({"mode": "hq"});
    let bad = json!({"engine": "Bad"});
    log.insert(
        "resolve".into(),
        json!([
            resolve_id(&reg, Some(&json!({}))),
            resolve_id(&reg, None),
            resolve_id(&reg, Some(&Value::Null)),
            resolve_id(&reg, Some(&eng)),
            resolve_id(&reg, Some(&mode_hq)),
            resolve_id(&reg, Some(&json!({"engine": "missing"}))),
            resolve_id(&reg, Some(&mode_only)),
            resolve_id(&reg, Some(&bad)),
        ]),
    );
    log.insert("describeNoT".into(), describe_json(&reg, None));
    log.insert("unregMy".into(), json!(reg.unregister("my.engine")));
    log.insert("unregMy2".into(), json!(reg.unregister("my.engine")));
    log.insert("unregBroken".into(), json!(reg.unregister("broken")));
    log.insert("ids2".into(), json!(reg.ids()));
    let reg_my_again =
        reg.register(&json!({"id": "my.engine", "name": "MyEngine", "kind": "render", "where": ["studio"]}), AV_RENDER, Availability::ok());
    log.insert("regMyAgain".into(), reg_my_again.to_json());
    log.insert("ids3".into(), json!(reg.ids()));
    log.insert("changes".into(), json!(changes.get()));
    Value::Object(log)
}

struct MemStorage {
    m: HashMap<String, String>,
}
impl MemStorage {
    fn new() -> MemStorage {
        MemStorage { m: HashMap::new() }
    }
}
impl EngineStorage for MemStorage {
    fn get_item(&self, key: &str) -> Option<String> {
        self.m.get(key).cloned()
    }
    fn set_item(&mut self, key: &str, value: &str) {
        self.m.insert(key.to_string(), value.to_string());
    }
}

#[test]
fn engines_registry_oracle() {
    let all: Value = serde_json::from_str(ORACLE).unwrap();
    eq("dims", json!([0, BUILTIN, ENGINE_KINDS, WHERES, FIELD_TYPES, ENGINE_KEY, GPL_PROGRAMS]), &all["dims"]);
    // cleanEngineOpts: every case replayed from the input and fields it was given
    let mut clean_out = Vec::new();
    for c in all["cleanCases"].as_array().unwrap() {
        clean_out.push(clean_engine_opts(c.get("v"), c.get("fields")));
    }
    eq("cleanOpts", Value::Array(clean_out), &all["cleanOpts"]);
    // validateEngine: function presence comes from the fns flags beside each definition
    for c in all["validate"].as_array().unwrap() {
        let f = &c["fns"];
        let fns = EngineFns {
            available: f["available"].as_bool().unwrap(),
            render: f["render"].as_bool().unwrap(),
            send: f["send"].as_bool().unwrap(),
        };
        let def = c.get("def").unwrap();
        let r = validate_engine(def, fns);
        eq(&format!("validate.{}", c["name"].as_str().unwrap()), json!({"ok": r.ok, "problems": r.problems}), &c["res"]);
    }
    // the registry at web and studio; built-ins first, saveOnly/availability rules, name resolution
    let t = |k: &str| format!("T:{k}");
    eq("regWeb", registry_run("web", Some(&t)), &all["regWeb"]);
    eq("regStudio", registry_run("studio", None), &all["regStudio"]);
    // defaultEngine / saveDefaultEngine against a stand-in storage
    let mut s = MemStorage::new();
    let mut de: Vec<Value> = Vec::new();
    de.push(json!(default_engine(None)));
    de.push(json!(default_engine(None)));
    de.push(json!(default_engine(Some(&MemStorage::new()))));
    s.set_item(ENGINE_KEY, "pt");
    de.push(json!(default_engine(Some(&s))));
    s.set_item(ENGINE_KEY, "Bad");
    de.push(json!(default_engine(Some(&s))));
    save_default_engine(Some(&mut s), "my.engine");
    de.push(json!(s.m.get(ENGINE_KEY).cloned()));
    de.push(json!(default_engine(Some(&s))));
    save_default_engine(Some(&mut s), "BAD");
    de.push(json!(s.m.get(ENGINE_KEY).cloned()));
    de.push(json!(default_engine(Some(&s))));
    save_default_engine(Some(&mut s), "");
    de.push(json!(s.m.get(ENGINE_KEY).cloned()));
    de.push(json!(default_engine(Some(&s))));
    save_default_engine(None, "pt");
    de.push(json!(default_engine(Some(&MemStorage::new()))));
    eq("defaultEngine", json!(de), &all["defaultEngine"]);
    assert_eq!(ENGINE_KEY, all["engineKey"]);
}
