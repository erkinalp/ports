//! `BidsClient` (`bidsend.js`) against the JS module run under node driving the same scripted transport: the request
//! each method sends, the returned data, and the BidsError each failure makes (code, status, message, errors, retryAfter).

use cc_takeoff::bidsend::*;
use cc_takeoff::jv::stringify;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[derive(Default)]
struct StubState {
    calls: Vec<Value>,
    responses: VecDeque<Result<BidResponse, TransportError>>,
}
#[derive(Clone, Default)]
struct Stub(Rc<RefCell<StubState>>);
impl BidsTransport for Stub {
    fn call(&self, req: &BidRequest) -> Result<BidResponse, TransportError> {
        let body = match &req.body {
            None => Value::Null,
            Some(CallBody::Text(s)) => Value::from(s.clone()),
            Some(CallBody::Bytes(b)) => Value::from(format!("bytes:{}", b.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","))),
        };
        let mut st = self.0.borrow_mut();
        st.calls.push(json!({ "method": req.method, "path": req.path, "contentType": req.content_type, "body": body }));
        st.responses.pop_front().unwrap_or_else(|| Ok(BidResponse::default()))
    }
}

fn ok_resp(status: u16, json: Value) -> Result<BidResponse, TransportError> {
    Ok(BidResponse { status, json: Some(json), headers: HashMap::new() })
}
fn err_resp(status: u16, json: Option<Value>, hdr: &[(&str, &str)]) -> Result<BidResponse, TransportError> {
    let mut headers = HashMap::new();
    for (k, v) in hdr {
        headers.insert(k.to_string(), v.to_string());
    }
    Ok(BidResponse { status, json, headers })
}

#[test]
fn the_bid_client() {
    let stub = Stub::default();
    let c = BidsClient::new(stub.clone());
    let run = |resps: Vec<Result<BidResponse, TransportError>>, f: &dyn Fn(&BidsClient<Stub>) -> Result<Value, BidsError>| -> Value {
        stub.0.borrow_mut().responses = resps.into();
        match f(&c) {
            Ok(v) => v,
            Err(e) => e.to_value(),
        }
    };
    let succ = |d: Value| ok_resp(200, json!({ "status": "success", "data": d }));
    let mut got: Vec<(&str, Value)> = Vec::new();
    got.push(("status", run(vec![succ(json!({ "plan": "crew" }))], &|c| c.status())));
    got.push(("subs", run(vec![succ(json!({ "subcontractors": [{ "name": "A" }] }))], &|c| c.subcontractors())));
    got.push(("subsEmpty", run(vec![succ(json!({}))], &|c| c.subcontractors())));
    got.push((
        "create",
        run(vec![ok_resp(201, json!({ "status": "success", "data": { "package": { "uuid": "u1" } } }))], &|c| {
            c.create_package(&json!({ "title": "T" }))
        }),
    ));
    got.push((
        "invite",
        run(vec![succ(json!({ "results": [{ "ok": true }] }))], &|c| c.invite("u1", &json!([{ "name": "A", "email": "a@b.c" }]))),
    ));
    got.push(("upload", run(vec![succ(json!({ "n": 1 }))], &|c| c.upload_sheets("u1", vec![37, 80, 68, 70]))));
    got.push(("review", run(vec![succ(json!({ "bids": [] }))], &|c| c.review("u1"))));
    got.push(("setStatus", run(vec![succ(json!({}))], &|c| c.set_status("u1", "closed"))));
    got.push(("remind", run(vec![succ(json!({ "sent": true }))], &|c| c.remind("u1", "inv-1"))));
    got.push((
        "tokenExpired",
        run(
            vec![err_resp(
                401,
                Some(json!({ "status": "error", "code": "token_expired", "error": "Token expired", "errors": { "x": ["bad"] } })),
                &[("retry-after", "30")],
            )],
            &|c| c.status(),
        ),
    ));
    got.push(("throttled", run(vec![err_resp(429, None, &[])], &|c| c.status())));
    got.push(("server", run(vec![err_resp(500, Some(json!({})), &[])], &|c| c.status())));
    got.push(("badreq", run(vec![err_resp(400, Some(json!({ "error": "bad_request" })), &[])], &|c| c.status())));
    got.push(("notAllowed", run(vec![Err(TransportError::NotAllowed)], &|c| c.status())));
    got.push(("offline", run(vec![Err(TransportError::Failed("net down".into()))], &|c| c.status())));
    got.push(("badStatus", run(vec![ok_resp(200, json!({ "status": "fail" }))], &|c| c.status())));
    for (label, v) in &got {
        let o = want(
            r##"{"status":{"plan":"crew"},"subs":[{"name":"A"}],"subsEmpty":[],"create":{"uuid":"u1"},"invite":[{"ok":true}],"upload":{"n":1},"review":{"bids":[]},"setStatus":{},"remind":{"sent":true}}"##,
        );
        if let Some(w) = o.get(*label) {
            assert_eq!(stringify(v), stringify(w), "ok {label}");
        } else {
            let w = want(r##"{"tokenExpired":{"code":"token_expired","status":401,"message":"Token expired","errors":{"x":["bad"]},"retryAfter":30},"throttled":{"code":"throttled","status":429,"message":"throttled","errors":{},"retryAfter":null},"server":{"code":"server","status":500,"message":"server","errors":{},"retryAfter":null},"badreq":{"code":"bad_request","status":400,"message":"bad_request","errors":{},"retryAfter":null},"notAllowed":{"code":"not_allowed","status":0,"message":"not_allowed"},"offline":{"code":"offline","status":0,"message":"offline"},"badStatus":{"code":"error","status":200,"message":"error","errors":{},"retryAfter":null}}"##).get(*label).cloned().unwrap_or(Value::Null);
            assert_eq!(stringify(v), stringify(&w), "err {label}");
        }
    }
    let calls = Value::Array(stub.0.borrow().calls.clone());
    assert_eq!(
        stringify(&calls),
        stringify(&want(
            r##"[{"method":"GET","path":"/api/v1/bids/status","contentType":"application/json","body":null},{"method":"GET","path":"/api/v1/bids/subcontractors","contentType":"application/json","body":null},{"method":"GET","path":"/api/v1/bids/subcontractors","contentType":"application/json","body":null},{"method":"POST","path":"/api/v1/bids/packages","contentType":"application/json","body":"{\"title\":\"T\"}"},{"method":"POST","path":"/api/v1/bids/packages/u1/invite","contentType":"application/json","body":"{\"invitees\":[{\"name\":\"A\",\"email\":\"a@b.c\"}]}"},{"method":"POST","path":"/api/v1/bids/packages/u1/sheets","contentType":"application/pdf","body":"bytes:37,80,68,70"},{"method":"GET","path":"/api/v1/bids/packages/u1","contentType":"application/json","body":null},{"method":"POST","path":"/api/v1/bids/packages/u1/status","contentType":"application/json","body":"{\"status\":\"closed\"}"},{"method":"POST","path":"/api/v1/bids/packages/u1/remind","contentType":"application/json","body":"{\"invitation\":\"inv-1\"}"},{"method":"GET","path":"/api/v1/bids/status","contentType":"application/json","body":null},{"method":"GET","path":"/api/v1/bids/status","contentType":"application/json","body":null},{"method":"GET","path":"/api/v1/bids/status","contentType":"application/json","body":null},{"method":"GET","path":"/api/v1/bids/status","contentType":"application/json","body":null},{"method":"GET","path":"/api/v1/bids/status","contentType":"application/json","body":null},{"method":"GET","path":"/api/v1/bids/status","contentType":"application/json","body":null},{"method":"GET","path":"/api/v1/bids/status","contentType":"application/json","body":null}]"##
        ))
    );
    assert_eq!(CONNECT_AGAIN, ["invalid_token", "token_revoked", "token_expired", "account_inactive"]);
}
