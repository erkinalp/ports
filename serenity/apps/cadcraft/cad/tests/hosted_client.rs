//! Oracle tests for `hosted_client.rs` (hosted-client.js).
//!
//! `tests/data/hosted_oracle.json` was made by running the 0.16.0 `hosted-client.js` under node (`node gen-hosted.mjs <outdir>`)
//! with stand-in hub, website and socket: the pure helpers on a table of inputs, `handleReq` on scripted frame sequences (the
//! answers, the requests it made to the hub, the questions it asked the person, `status()`), and the socket life (ticket,
//! open, ready, req/res frames, close codes, retry waits) on scripted events. Numbers are compared exactly (they are integers
//! or the 0.7 + 0.6 x 0.5 retry factor).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use cc_cad::hosted_client::*;
use serde_json::{Map, Value, json};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

fn load() -> Value {
    let p = format!("{}/tests/data/hosted_oracle.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}
fn strs(v: &Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect()
}
fn expand(v: &Value) -> Value {
    match v {
        Value::Array(a) => Value::Array(a.iter().map(expand).collect()),
        Value::Object(o) => {
            if let Some(r) = o.get("$rep") {
                return Value::String(r[0].as_str().unwrap().repeat(r[1].as_u64().unwrap() as usize));
            }
            Value::Object(o.iter().map(|(k, x)| (k.clone(), expand(x))).collect())
        }
        o => o.clone(),
    }
}
fn fnv(b: &[u8]) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for &c in b {
        h = (h ^ u32::from(c)).wrapping_mul(0x0100_0193);
    }
    h
}

#[test]
fn levels_groups_and_effective_levels() {
    let o = load();
    for c in o["levels"].as_array().unwrap() {
        let want = strs(&c["out"]);
        let inp = if c["in"].is_null() { None } else { Some(&c["in"]) };
        assert_eq!(expand_levels(inp).iter().map(|s| s.to_string()).collect::<Vec<_>>(), want, "{}", c["in"]);
    }
    for c in o["eff"].as_array().unwrap() {
        let relay = expand_levels(Some(&c["relay"]));
        let yes = strs(&c["yes"]);
        let got = effective_levels(&relay, &c["cap"], &yes);
        assert_eq!(got.iter().map(|s| s.to_string()).collect::<Vec<_>>(), strs(&c["eff"]), "eff {c}");
        let reach = allowed_with_yes(&relay, &c["cap"]);
        assert_eq!(reach.iter().map(|s| s.to_string()).collect::<Vec<_>>(), strs(&c["reach"]), "reach {c}");
    }
    for c in o["groups"].as_array().unwrap() {
        let want = c["group"].as_str();
        assert_eq!(group_of_tool(&c["tool"]), want, "{}", c["tool"]);
    }
}

#[test]
fn scrubber_matches_the_javascript() {
    let o = load();
    let mut n = 0;
    for c in o["scrubCases"].as_array().unwrap() {
        let sc = make_scrubber(&strs(&c["roots"]), c["home"].as_str().unwrap());
        for p in c["strs"].as_array().unwrap() {
            let (i, want) = (p[0].as_str().unwrap(), p[1].as_str().unwrap());
            assert_eq!(sc.str(i), want, "roots {} home {} input {i:?}", c["roots"], c["home"]);
            n += 1;
        }
    }
    assert!(n > 500, "{n}");
    let sc = make_scrubber(&["C:\\Drawings".to_string()], "/home/pat");
    for d in o["deep"].as_array().unwrap() {
        assert_eq!(sc.deep(&d["in"]), d["out"]);
    }
}

// ---- a stand-in host
#[derive(Default)]
struct Shared {
    hub_log: Vec<Value>,
    confirms: Vec<Value>,
    sends: Vec<String>,
    socks: Vec<Rc<RefCell<SockState>>>,
    states: Vec<Value>,
}
struct SockState {
    url: String,
    ready: u8,
    closed: Option<(u16, String)>,
}
struct Sock {
    st: Rc<RefCell<SockState>>,
    sh: Rc<RefCell<Shared>>,
}
impl HostedSocket for Sock {
    fn send(&mut self, text: &str) {
        self.sh.borrow_mut().sends.push(text.to_string());
    }
    fn close(&mut self, code: u16, reason: &str) {
        let mut s = self.st.borrow_mut();
        s.closed = Some((code, reason.to_string()));
        s.ready = 3;
    }
    fn ready_state(&self) -> u8 {
        self.st.borrow().ready
    }
}
struct Host {
    sh: Rc<RefCell<Shared>>,
    now: Rc<Cell<f64>>,
    cap: Value,
    hub: bool,
    roots: Vec<String>,
    home: String,
    confirm: bool,
    reply: Value,
    list_reply: Value,
    tickets: Vec<Value>,
    ticket_i: usize,
}
impl HostedHost for Host {
    fn now(&self) -> f64 {
        self.now.get()
    }
    fn random(&mut self) -> f64 {
        0.5
    }
    fn cap(&self) -> Value {
        self.cap.clone()
    }
    fn hub(&self) -> Option<(String, String)> {
        self.hub.then(|| ("http://127.0.0.1:9/mcp".to_string(), "tok".to_string()))
    }
    fn roots(&self) -> Vec<String> {
        self.roots.clone()
    }
    fn home(&self) -> String {
        self.home.clone()
    }
    fn confirm(&mut self, level: &str, client: &str, tool: &str) -> bool {
        self.sh.borrow_mut().confirms.push(json!([level, client, tool]));
        self.confirm
    }
    fn hub_post(&mut self, req: &HubRequest) -> HubReply {
        let headers: Map<String, Value> = req.headers.iter().map(|(k, v)| (k.clone(), json!(v))).collect();
        self.sh.borrow_mut().hub_log.push(json!({ "url": req.url, "headers": headers, "body": req.body }));
        let body: Value = serde_json::from_str(&req.body).unwrap();
        let rep = if body["method"] == "tools/list" { &self.list_reply } else { &self.reply };
        match rep {
            Value::String(s) if s == "throw" => HubReply::Down,
            Value::String(s) if s == "bad" => HubReply::Bad,
            v => HubReply::Json(expand(v)),
        }
    }
    fn ticket(&mut self) -> TicketReply {
        let tk = self.tickets.get(self.ticket_i.min(self.tickets.len() - 1)).unwrap().clone();
        self.ticket_i += 1;
        if tk == "throw" {
            return TicketReply { ok: false, message: Some("The website could not be reached.".into()), ..Default::default() };
        }
        let body = if tk["body"] == "bad" { Value::Null } else { tk["body"].clone() };
        let ok = tk["ok"] == true;
        if !ok || body.is_null() || body["status"] != "success" {
            return TicketReply {
                ok: false,
                status: tk["status"].as_u64().map(|s| s as u16),
                code: body["code"].as_str().map(str::to_string),
                message: body["error"].as_str().map(str::to_string),
                ..Default::default()
            };
        }
        let d = &body["data"];
        TicketReply {
            ok: true,
            address: d["address"].as_str().map(str::to_string),
            relay_url: d["relay_url"].as_str().unwrap().to_string(),
            ticket: d["ticket"].as_str().unwrap().to_string(),
            ..Default::default()
        }
    }
    fn open_socket(&mut self, url: &str) -> Option<Box<dyn HostedSocket>> {
        let st = Rc::new(RefCell::new(SockState { url: url.to_string(), ready: 0, closed: None }));
        self.sh.borrow_mut().socks.push(Rc::clone(&st));
        Some(Box::new(Sock { st, sh: Rc::clone(&self.sh) }))
    }
    fn relay_url(&self, u: &str) -> String {
        u.replace("wss://", "ws://")
    }
    fn on_state(&mut self, state: &str, address: Option<&str>, error: &str) {
        self.sh.borrow_mut().states.push(json!({ "state": state, "address": address, "error": error }));
    }
}

fn status_json(s: &Status) -> Value {
    json!({
        "state": s.state, "address": s.address, "error": s.error,
        "sessions": s.sessions.iter().map(|(c, n, y)| json!({ "client": c, "calls": n, "allowed": y })).collect::<Vec<_>>(),
        "recent": s.recent.iter().map(|r| json!({ "at": r.at as u64, "tool": r.tool, "group": r.group, "client": r.client })).collect::<Vec<_>>(),
    })
}

fn call(id: &str, name: &str) -> Value {
    json!({ "id": id, "client": { "name": "claude" }, "levels": ["read", "edit", "save", "export"], "msg": { "jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": { "name": name, "arguments": {} } } })
}

#[test]
fn handle_req_matches_the_javascript() {
    let o = load();
    let tools = o["tools"].clone();
    for sc in o["scenarios"].as_array().unwrap() {
        let name = sc["name"].as_str().unwrap();
        let sh = Rc::new(RefCell::new(Shared::default()));
        let now = Rc::new(Cell::new(1_000_000.0));
        let list_reply = if sc.get("listReply").is_some() {
            sc["listReply"].clone()
        } else {
            json!({ "jsonrpc": "2.0", "id": "x", "result": { "tools": tools, "resultType": "complete", "ttlMs": 5, "cacheScope": "x" } })
        };
        let host = Host {
            sh: Rc::clone(&sh),
            now: Rc::clone(&now),
            cap: sc["cap"].clone(),
            hub: sc["hubOff"] != true,
            roots: strs(&sc["roots"]),
            home: sc["home"].as_str().unwrap().to_string(),
            confirm: sc["confirm"] == true,
            reply: sc.get("reply").cloned().unwrap_or(Value::Null),
            list_reply,
            tickets: vec![],
            ticket_i: 0,
        };
        let mut hc = HostedClient::new(host);
        let mut steps: Vec<(Value, f64)> = Vec::new();
        match sc.get("gen").and_then(Value::as_str) {
            Some("pings2003") => {
                for i in 0..2003 {
                    steps.push((json!({ "id": format!("i{i}"), "msg": { "jsonrpc": "2.0", "id": i, "method": "ping" } }), 0.0));
                }
            }
            Some("calls130") => {
                for i in 0..130 {
                    steps.push((call(&format!("k{i}"), if i % 3 != 0 { "read_thing" } else { "nope" }), 1.0));
                }
            }
            _ => {}
        }
        let pre = steps.len();
        for s in sc["steps"].as_array().unwrap() {
            steps.push((s["frame"].clone(), s["advance"].as_f64().unwrap()));
        }
        let mut outs = Vec::new();
        for (frame, adv) in &steps {
            now.set(now.get() + adv);
            outs.push(match hc.handle_req(frame) {
                Ok(Some(v)) => v,
                Ok(None) => Value::Null,
                Err(_) => json!("threw"),
            });
        }
        let outs = outs.split_off(pre);
        let want = sc["outs"].as_array().unwrap();
        assert_eq!(outs.len(), want.len(), "{name}");
        for (i, (g, w)) in outs.iter().zip(want).enumerate() {
            if let Some(d) = w.get("$digest") {
                let s = g.to_string();
                assert_eq!(
                    (s.len() as u64, u64::from(fnv(s.as_bytes()))),
                    (d["len"].as_u64().unwrap(), d["fnv"].as_u64().unwrap()),
                    "{name} out {i}"
                );
            } else {
                assert_eq!(g, w, "{name} out {i}");
            }
        }
        let shd = sh.borrow();
        if sc.get("gen").is_some() {
            assert_eq!(shd.hub_log.len() as u64, sc["hubCount"].as_u64().unwrap(), "{name} hub count");
            let tail = &shd.hub_log[shd.hub_log.len().saturating_sub(2)..];
            assert_eq!(tail, sc["hub"].as_array().unwrap().as_slice(), "{name} hub tail");
        } else {
            assert_eq!(&shd.hub_log, sc["hub"].as_array().unwrap(), "{name} hub requests");
        }
        assert_eq!(&shd.confirms, sc["confirms"].as_array().unwrap(), "{name} confirms");
        assert_eq!(status_json(&hc.status()), sc["status"], "{name} status");
    }
}

#[test]
fn socket_life_matches_the_javascript() {
    let o = load();
    for sc in o["sockets"].as_array().unwrap() {
        let name = sc["name"].as_str().unwrap();
        let sh = Rc::new(RefCell::new(Shared::default()));
        let now = Rc::new(Cell::new(5_000_000.0));
        let host = Host {
            sh: Rc::clone(&sh),
            now,
            cap: sc["cap"].clone(),
            hub: true,
            roots: vec!["C:\\Drawings".into()],
            home: String::new(),
            confirm: false,
            reply: json!({ "jsonrpc": "2.0", "id": 1, "result": { "content": [{ "type": "text", "text": "ok C:\\Drawings\\a" }] } }),
            list_reply: json!({ "jsonrpc": "2.0", "id": 1, "result": { "tools": [{ "name": "read_thing", "description": "(Permission: read.)" }] } }),
            tickets: sc["tickets"].as_array().unwrap().clone(),
            ticket_i: 0,
        };
        let mut hc = HostedClient::new(host);
        for (k, op) in sc["ops"].as_array().unwrap().iter().enumerate() {
            let last = sh.borrow().socks.last().cloned();
            match op["op"].as_str().unwrap() {
                "start" => hc.start(),
                "stop" => hc.stop(),
                "open" => {
                    last.unwrap().borrow_mut().ready = 1;
                    hc.on_socket_open();
                }
                "message" => {
                    let d = &op["data"];
                    hc.on_socket_message(&d.as_str().map_or_else(|| d.to_string(), str::to_string));
                }
                "close" => {
                    last.unwrap().borrow_mut().ready = 3;
                    hc.on_socket_close(op.get("code").map(|c| c.as_u64().unwrap() as u16));
                }
                "timer" => hc.on_timer(),
                "end" => hc.end_session(op["name"].as_str().unwrap()),
                other => panic!("{other}"),
            }
            let want = &sc["log"][k];
            let tag = format!("{name} op {k} {}", op["op"]);
            assert_eq!(status_json(&hc.status()), want["state"], "{tag} state");
            let s = sh.borrow();
            assert_eq!(json!(s.sends), want["sends"], "{tag} sends");
            assert_eq!(s.socks.len() as u64, want["wsCount"].as_u64().unwrap(), "{tag} sockets");
            let url = s.socks.last().map_or(Value::Null, |x| json!(x.borrow().url));
            assert_eq!(url, want["wsUrl"], "{tag} url");
            let closed: Vec<Value> =
                s.socks.iter().map(|x| x.borrow().closed.as_ref().map_or(Value::Null, |(c, r)| json!([c, r]))).collect();
            assert_eq!(json!(closed), want["closed"], "{tag} closed");
            let tw = hc.pending_timer().map_or(Value::Null, |t| json!(t));
            assert_eq!(tw.as_f64(), want["timerWait"].as_f64(), "{tag} timer");
            assert_eq!(s.states.len() as u64, want["states"].as_u64().unwrap(), "{tag} state calls");
        }
        assert_eq!(json!(sh.borrow().states), sc["stateCalls"], "{name} state calls");
    }
}

#[test]
fn hub_request_headers_and_body() {
    // the header for a name with other characters is wrapped, as the JavaScript's `ascii` does
    let m = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "ünï", "arguments": { "a": 1 } } });
    let r = hub_request(&m, "claude", "http://h/mcp", "tok");
    let name = r.headers.iter().find(|(k, _)| k == "Mcp-Name").unwrap();
    assert_eq!(name.1, "=?base64?w7xuw68=?=");
    let b: Value = serde_json::from_str(&r.body).unwrap();
    assert_eq!(b["params"]["_meta"]["io.modelcontextprotocol/clientInfo"]["name"], "hosted:claude");
    assert_eq!(b["params"]["arguments"]["a"], 1);
    // hostile: a client name over 100 characters is cut in the info
    let r = hub_request(&m, &"n".repeat(300), "http://h/mcp", "tok");
    let b: Value = serde_json::from_str(&r.body).unwrap();
    assert_eq!(b["params"]["_meta"]["io.modelcontextprotocol/clientInfo"]["name"].as_str().unwrap().len(), 100);
    // hostile frames never panic
    let mut hc = HostedClient::new(Host {
        sh: Rc::new(RefCell::new(Shared::default())),
        now: Rc::new(Cell::new(0.0)),
        cap: json!({ "on": true, "levels": ["read"] }),
        hub: false,
        roots: vec![],
        home: String::new(),
        confirm: false,
        reply: Value::Null,
        list_reply: Value::Null,
        tickets: vec![],
        ticket_i: 0,
    });
    for (i, f) in [
        json!(null),
        json!([]),
        json!("x"),
        json!({ "id": "a", "msg": { "method": "tools/call", "params": [] } }),
        json!({ "id": "b", "msg": { "method": "tools/call", "params": { "name": { "a": 1 } } } }),
    ]
    .iter()
    .enumerate()
    {
        let _ = (i, hc.handle_req(f));
    }
    hc.on_socket_message("{\"t\":\"req\"}");
    hc.on_socket_message("[]");
    hc.on_socket_close(None);
}
