//! `bids-ui.js` (the DOM-free state and actions): sending a bid package to the site and pulling the prices back
//! (TakeoffCraft 0.7 LC.13 B4 + B6). The dialog's form fields with their defaults, its validation, the send flow over a
//! [`BidsTransport`] (create the package, upload the sheets PDF, invite, record the request), the connection state
//! (an explicit transport, the desktop bridge or a tab's token), the error words, the leveling dialog's "Get prices"
//! loop over `merge_review` and the request / review lines.
//!
//! The DOM (the dialog's elements, the window, sessionStorage and the connect tab) stays in the UI crate; the port
//! takes the clock, zone, locale and time zone name as arguments, as the engine's other modules do. The sheets PDF is
//! made by the caller (the UI crate owns the open PDFs) and handed in as [`SheetPdf`].
//!
//! Open: opening the connect page in a browser (there is no shell account in this build), the browser tab's token
//! storage, the DOM widgets.

use std::collections::{BTreeSet, HashMap};

use crate::bidsend::{
    BidsClient, BidsError, BidsTransport, CONNECT_AGAIN, civil_from_days, civil_parts, days_from_civil, iso_ms, locale_datetime,
    package_payload, parse_invitees, request_text,
};
use crate::i18n::{F, t, tf};
use crate::jv;
use crate::level::{add_request, merge_review};
use crate::model::Takeoff;
use cc_clock::Zone;
use serde_json::{Map, Value, json};

/// The page a browser tab opens to connect (`/account/bids-connect?app=takeoffcraft`).
pub const CONNECT_PATH: &str = "/account/bids-connect?app=takeoffcraft";

/// How this window can reach the bid API: an explicit transport (tests, a desktop bridge), the desktop shell's cloud
/// bridge, a tab's token, or nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Connection {
    #[default]
    None,
    Transport,
    Desktop,
    Token,
}

/// The last review's summary for one request (`info` in bids-ui.js): sealed, answered, waiting, the package status.
#[derive(Debug, Clone, PartialEq)]
pub struct ReviewInfo {
    pub sealed: bool,
    /// the site's `sealed_until` (an ISO string, or null).
    pub sealed_until: Value,
    pub waiting: usize,
    pub status: String,
    pub answered: usize,
    pub invited: usize,
}

/// One request row for the leveling dialog (`{ req, text, info }`).
#[derive(Debug, Clone)]
pub struct RequestRow {
    pub req: Value,
    pub text: String,
    pub info: Option<ReviewInfo>,
}

/// `getPrices`'s answer: `{ added, updated, declined, late, sealed, waiting, failed, requests }` plus `needConnect`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GetPricesOutcome {
    pub added: usize,
    pub updated: usize,
    pub declined: usize,
    pub late: usize,
    pub sealed: usize,
    pub waiting: usize,
    pub failed: usize,
    pub requests: usize,
    pub need_connect: bool,
}

/// The sheets PDF the caller made for the package (`packageSheetsPdf`): the bytes and their page count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetPdf {
    pub bytes: Vec<u8>,
    pub pages: usize,
}

/// A send that went through: the invitations accepted, the result lines and the full "Invitations sent…" text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendOutcome {
    pub sent: usize,
    pub notes: Vec<String>,
    pub message: String,
}

/// What the dialog's connection line shows: the note, and the Connect button when there is no connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionView {
    pub connected: bool,
    pub note: String,
    pub button: Option<String>,
    pub path: String,
}

/// `bids-ui.js`'s state: the package context, the send dialog's form, the connection, the requests' last review info.
#[derive(Debug, Clone)]
pub struct BidsUi {
    /// the package the send dialog is for (a `bid_packages` entry).
    pub pkg: Value,
    /// whether the send dialog is open (the UI draws it while true).
    pub open: bool,
    pub title: String,
    pub project: String,
    pub message: String,
    /// the due / opens fields as a datetime-local value in the computer's own zone ("YYYY-MM-DDTHH:MM").
    pub due: String,
    pub seal: bool,
    pub opens: String,
    pub sheets: bool,
    /// the sheets box is enabled only when the package has marks on a sheet.
    pub sheets_enabled: bool,
    /// the invitees typed, one per line ("Name <a@b.c>").
    pub people: String,
    /// the chosen subcontractor contacts, `uuid:email`.
    pub picked: BTreeSet<String>,
    /// the subcontractor list once loaded (None until then).
    pub subs: Option<Vec<Value>>,
    pub connection: Connection,
    pub busy: bool,
    /// the dialog's status message (the message line under the form).
    pub msg: String,
    /// the app's status line the JS sets through `status(text, 9000)`.
    pub status: String,
    /// the created package while the dialog is open (a retry does not create it again).
    pub created: Option<Value>,
    /// the pages uploaded (`created.sheetsDone` in the JS).
    pub sheets_done: usize,
    /// the Send button is hidden once everyone was invited (set on success).
    pub send_hidden: bool,
    /// the last review of each request, by uuid.
    pub info: HashMap<String, ReviewInfo>,
    pub last_send: Option<SendOutcome>,
    pub last_get: Option<GetPricesOutcome>,
    /// the takeoff's name (`state.name || ''`), the account name the shell gives, and the form's time zone name.
    pub takeoff_name: String,
    pub sender_name: String,
    pub timezone: String,
    pub zone: Zone,
    pub locale: String,
    /// the clock the form uses (`now()`).
    pub now_ms: f64,
}

impl Default for BidsUi {
    fn default() -> Self {
        BidsUi::new(Zone::System, "en-US")
    }
}

fn pad2(n: i64) -> String {
    if n < 10 { format!("0{n}") } else { format!("{n}") }
}

/// `toLocalInput(d)`: a Date as a datetime-local value in the computer's own zone.
pub fn to_local_input(ms: f64, zone: Zone) -> String {
    let (y, mo, d, h, mi) = civil_parts(zone.local_ms(ms));
    format!("{y:04}-{}-{}T{}:{}", pad2(mo), pad2(d), pad2(h), pad2(mi))
}

/// `new Date(ms).toISOString()`.
pub fn to_iso(ms: f64) -> String {
    let t = ms.floor();
    #[allow(clippy::cast_possible_truncation)]
    let t = t as i64;
    let days = t.div_euclid(86_400_000);
    let rem = t.rem_euclid(86_400_000);
    let (y, mo, d) = civil_from_days(days);
    format!(
        "{y:04}-{}-{}T{}:{}:{}.{:03}Z",
        pad2(mo),
        pad2(d),
        pad2(rem / 3_600_000),
        pad2((rem % 3_600_000) / 60_000),
        pad2((rem % 60_000) / 1000),
        rem % 1000
    )
}

/// The send dialog's default due: `now()` plus 7 days, at 17:00 in the computer's own zone
/// (`d0.setDate(d0.getDate() + 7); d0.setHours(17, 0, 0, 0)`).
pub fn default_due(now_ms: f64, zone: Zone) -> String {
    let (y, mo, d, _, _) = civil_parts(zone.local_ms(now_ms));
    let (y, mo, d) = civil_from_days(days_from_civil(y, mo, d).saturating_add(7));
    format!("{y:04}-{}-{}T17:00", pad2(mo), pad2(d))
}

/// Parsing a datetime-local value as a local wall clock: `new Date(value)` when the value is non-empty.
#[derive(Debug, Clone, Copy, PartialEq)]
enum LocalTime {
    Empty,
    Invalid,
    At(f64),
}

fn num_field(c: &[char], a: usize, b: usize) -> Option<i64> {
    let part: String = c.get(a..b)?.iter().collect();
    if part.is_empty() || !part.chars().all(|x| x.is_ascii_digit()) {
        return None;
    }
    part.parse::<i64>().ok()
}

/// `new Date("YYYY-MM-DDTHH:MM[:SS[.fff]]")` in the computer's zone → ms. Spec gap: V8's rules for an out-of-range
/// day (it rolls over) and for a wall clock in a daylight-saving gap differ from this; the datetime-local field never
/// makes those.
fn parse_local_input(v: &str, zone: Zone) -> LocalTime {
    let s = v.trim();
    if s.is_empty() {
        return LocalTime::Empty;
    }
    let c: Vec<char> = s.chars().collect();
    if c.len() < 16 || c.get(4) != Some(&'-') || c.get(7) != Some(&'-') || c.get(13) != Some(&':') {
        return LocalTime::Invalid;
    }
    if !matches!(c.get(10), Some('T') | Some(' ')) {
        return LocalTime::Invalid;
    }
    let (Some(y), Some(mo), Some(d)) = (num_field(&c, 0, 4), num_field(&c, 5, 7), num_field(&c, 8, 10)) else {
        return LocalTime::Invalid;
    };
    let (Some(h), Some(mi)) = (num_field(&c, 11, 13), num_field(&c, 14, 16)) else {
        return LocalTime::Invalid;
    };
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 24 || mi > 59 {
        return LocalTime::Invalid;
    }
    let mut sec = 0i64;
    let mut frac = 0i64;
    let mut i = 16usize;
    if c.get(i) == Some(&':') {
        let Some(x) = num_field(&c, i + 1, i + 3) else { return LocalTime::Invalid };
        if x > 59 {
            return LocalTime::Invalid;
        }
        sec = x;
        i += 3;
    }
    if c.get(i) == Some(&'.') {
        let mut j = i + 1;
        while c.get(j).is_some_and(|x| x.is_ascii_digit()) {
            j += 1;
        }
        if j == i + 1 {
            return LocalTime::Invalid;
        }
        let digits: String = c.get(i + 1..j).unwrap_or(&[]).iter().take(3).collect();
        let mut f = digits;
        while f.len() < 3 {
            f.push('0');
        }
        frac = f.parse::<i64>().unwrap_or(0);
        i = j;
    }
    if i != c.len() {
        return LocalTime::Invalid;
    }
    let wall = days_from_civil(y, mo, d) * 86_400_000 + (h * 3600 + mi * 60 + sec) * 1000 + frac;
    let wall_ms = wall as f64;
    let off1 = f64::from(zone.offset_min(wall_ms));
    let guess = wall_ms - off1 * 60_000.0;
    let off2 = f64::from(zone.offset_min(guess));
    LocalTime::At(wall_ms - off2 * 60_000.0)
}

/// `bids-ui.js` `say(err)` for a coded / transport error: the words, and whether the sign-in is dead (the JS drops the
/// tab's token; the caller sets [`BidsUi::connection`] to None when it was [`Connection::Token`]).
pub fn error_text(err: &BidsError) -> (String, bool) {
    if CONNECT_AGAIN.contains(&err.code.as_str()) {
        return (t("bids.err.connect"), true);
    }
    match err.code.as_str() {
        "offline" => (t("bids.err.offline"), false),
        "not_allowed" => (t("bids.err.studio"), false),
        "bids_closed" => (t("bids.err.closed"), false),
        "throttled" | "busy" => (t("bids.err.slow"), false),
        _ => {
            let first = err.errors.as_ref().and_then(|e| e.as_object()).and_then(|o| o.values().next());
            let text = match first {
                Some(v) if jv::truthy(Some(v)) => jv::to_string(Some(v)),
                _ => {
                    if err.message.is_empty() {
                        err.code.clone()
                    } else {
                        err.message.clone()
                    }
                }
            };
            (text, false)
        }
    }
}

impl BidsUi {
    /// The empty state (no dialog), with the zone and locale the dialog's dates and words use.
    pub fn new(zone: Zone, locale: &str) -> BidsUi {
        BidsUi {
            pkg: Value::Null,
            open: false,
            title: String::new(),
            project: String::new(),
            message: String::new(),
            due: String::new(),
            seal: true,
            opens: String::new(),
            sheets: false,
            sheets_enabled: false,
            people: String::new(),
            picked: BTreeSet::new(),
            subs: None,
            connection: Connection::None,
            busy: false,
            msg: String::new(),
            status: String::new(),
            created: None,
            sheets_done: 0,
            send_hidden: false,
            info: HashMap::new(),
            last_send: None,
            last_get: None,
            takeoff_name: String::new(),
            sender_name: String::new(),
            timezone: String::new(),
            zone,
            locale: locale.to_string(),
            now_ms: 0.0,
        }
    }

    /// Open the "Send for bids" dialog for `pkg` (`sendDialog(pkg)`): the defaults of bids-ui.js, the request list
    /// kept, the connection kept.
    ///
    /// `sender_name` is the account name the shell gives (`win.cadcraftAccountName`, empty when there is none);
    /// `timezone` is the IANA zone name the form sends (`Intl.DateTimeFormat().resolvedOptions().timeZone`).
    pub fn open_send(&mut self, state: &Value, pkg: &Value, now_ms: f64, zone: Zone, locale: &str, sender_name: &str, timezone: &str) {
        let name = jv::str(state.get("name")).unwrap_or("");
        let takeoff = if name.is_empty() { "Takeoff" } else { name };
        let key = pkg.get("key").cloned().unwrap_or(Value::Null);
        let key_prefix = if jv::truthy(Some(&key)) { format!("{} ", jv::to_string(Some(&key))) } else { String::new() };
        let title = format!("{takeoff}: {}{}", key_prefix, jv::to_string(pkg.get("title")));
        let bid_project = crate::bid::normal_bid(state.get("bid")).get("project").and_then(Value::as_str).unwrap_or("").to_string();
        let project = if !bid_project.is_empty() {
            bid_project
        } else if !name.is_empty() {
            name.to_string()
        } else {
            String::new()
        };
        let has_marks = state.get("marks").and_then(Value::as_array).is_some_and(|marks| {
            marks.iter().any(|m| {
                pkg.get("items").and_then(Value::as_array).is_some_and(|items| items.iter().any(|x| x.get("itemId") == m.get("item")))
            })
        });
        let due = default_due(now_ms, zone);
        self.pkg = pkg.clone();
        self.open = true;
        self.title = title;
        self.project = project;
        self.message = String::new();
        self.due = due.clone();
        self.seal = true;
        self.opens = due;
        self.sheets = has_marks;
        self.sheets_enabled = has_marks;
        self.people = String::new();
        self.picked.clear();
        self.busy = false;
        self.msg = String::new();
        self.created = None;
        self.sheets_done = 0;
        self.send_hidden = false;
        self.last_send = None;
        self.takeoff_name = name.to_string();
        self.sender_name = sender_name.to_string();
        self.timezone = timezone.to_string();
        self.zone = zone;
        self.locale = locale.to_string();
        self.now_ms = now_ms;
    }

    /// Set one field of the send dialog from the UI ("title", "project", "message", "due", "seal", "opens", "sheets",
    /// "people"). `seal` and `sheets` take on/off text (or the bool); the sheets box cannot be turned on without marks.
    /// Returns false when the field is unknown or the sheets box is disabled.
    pub fn set_field(&mut self, field: &str, value: &str) -> bool {
        let on = match value {
            "on" | "true" | "1" | "yes" => true,
            "off" | "false" | "0" | "no" => false,
            _ => return false,
        };
        match field {
            "title" => self.title = value.to_string(),
            "project" => self.project = value.to_string(),
            "message" => self.message = value.to_string(),
            "due" => self.due = value.to_string(),
            "opens" => self.opens = value.to_string(),
            "people" => self.people = value.to_string(),
            "seal" => {
                self.seal = on;
            }
            "sheets" => {
                if !self.sheets_enabled {
                    return false;
                }
                self.sheets = on;
            }
            _ => return false,
        }
        true
    }

    /// A checkbox of the invitee list (a subcontractor contact `uuid:email`).
    pub fn pick(&mut self, uuid: &str, email: &str, on: bool) {
        let key = format!("{uuid}:{email}");
        if on {
            self.picked.insert(key);
        } else {
            self.picked.remove(&key);
        }
    }

    /// connected(): an explicit transport, the desktop bridge or a tab's token.
    pub fn connected(&self) -> bool {
        self.connection != Connection::None
    }

    /// The connection line (note + Connect button) and, when connected and the list is not loaded yet, the JS loads
    /// the subcontractors (`loadSubs`).
    pub fn connection_view(&self) -> ConnectionView {
        if self.connected() {
            ConnectionView {
                connected: true,
                note: t(if self.connection == Connection::Desktop { "bids.conn.studio" } else { "bids.conn.ok" }),
                button: None,
                path: CONNECT_PATH.to_string(),
            }
        } else {
            ConnectionView { connected: false, note: t("bids.conn.need"), button: Some(t("bids.conn.btn")), path: CONNECT_PATH.to_string() }
        }
    }

    /// The Connect button: the JS opens the connect tab and says so.
    pub fn connect_clicked(&mut self) {
        self.msg = t("bids.conn.opened");
    }

    /// `say(err)`: the words for a BidsError; a dead sign-in drops a tab's token.
    pub fn say(&mut self, err: &BidsError) -> String {
        let (text, drop) = error_text(err);
        if drop && self.connection == Connection::Token {
            self.connection = Connection::None;
        }
        text
    }

    /// `loadSubs()`: the subcontractor list under the form (its failure leaves it empty and says why).
    pub fn load_subcontractors<T: BidsTransport + ?Sized>(&mut self, transport: &T) {
        let c = BidsClient::new(transport);
        match c.subcontractors() {
            Ok(v) => self.subs = Some(jv::arr(Some(&v)).cloned().unwrap_or_default()),
            Err(e) => {
                self.subs = Some(Vec::new());
                self.msg = self.say(&e);
            }
        }
    }

    /// The subcontractors sorted as drawSubs sorts them (this trade's first, then by company, `localeCompare`).
    pub fn subs_sorted(&self) -> Vec<Value> {
        let mut list = self.subs.clone().unwrap_or_default();
        let key = self.pkg.get("key").cloned().unwrap_or(Value::Null);
        let mine = |s: &Value| -> i32 {
            if jv::truthy(Some(&key)) {
                let trades = jv::to_string_or_empty(s.get("trades"));
                if trades.contains(&jv::to_string(Some(&key))) { 0 } else { 1 }
            } else {
                1
            }
        };
        list.sort_by(|a, b| {
            let m = mine(a).cmp(&mine(b));
            if m != std::cmp::Ordering::Equal {
                return m;
            }
            let ca = jv::to_string_or_empty(a.get("company"));
            let cb = jv::to_string_or_empty(b.get("company"));
            if crate::collate::locale_compare(&ca, &cb) < 0.0 {
                std::cmp::Ordering::Less
            } else if crate::collate::locale_compare(&ca, &cb) > 0.0 {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        });
        list
    }

    /// `requests(pkgKey)`: the sent requests (model.state.bidreqs) of one package (or all), each with its line and
    /// its last review summary.
    pub fn requests(&self, state: &Value, pkg_key: Option<&str>) -> Vec<RequestRow> {
        let mut out = Vec::new();
        for r in jv::arr(state.get("bidreqs")).map_or(&[][..], Vec::as_slice) {
            if let Some(k) = pkg_key
                && jv::str(r.get("pkg")) != Some(k)
            {
                continue;
            }
            let uuid = jv::to_string(r.get("uuid"));
            out.push(RequestRow { req: r.clone(), text: request_text(r, &self.locale, self.zone), info: self.info.get(&uuid).cloned() });
        }
        out
    }

    /// `getPrices(pkgKey, { quiet })`: pull the prices of one package's requests (or all) into the bids through
    /// `merge_review`, keeping each request's last summary. The outcome's words are [`get_prices_text`].
    pub fn get_prices<T: BidsTransport + ?Sized>(
        &mut self,
        model: &mut Takeoff,
        transport: &T,
        pkg_key: Option<&str>,
        quiet: bool,
    ) -> GetPricesOutcome {
        let list: Vec<Value> = jv::arr(model.state.get("bidreqs"))
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .filter(|r| pkg_key.is_none_or(|k| jv::str(r.get("pkg")) == Some(k)))
            .cloned()
            .collect();
        let mut out = GetPricesOutcome { requests: list.len(), ..GetPricesOutcome::default() };
        if list.is_empty() {
            return out;
        }
        if !self.connected() {
            if !quiet {
                self.status = t("bids.err.connect");
            }
            out.failed = list.len();
            out.need_connect = true;
            return out;
        }
        let c = BidsClient::new(transport);
        for r in &list {
            let uuid = jv::to_string(r.get("uuid"));
            match c.review(&uuid) {
                Ok(review) => match self.review_into(model, &uuid, &review) {
                    Ok(o) => {
                        out.added = out.added.saturating_add(o.added);
                        out.updated = out.updated.saturating_add(o.updated);
                        out.declined = out.declined.saturating_add(o.declined);
                        out.late = out.late.saturating_add(o.late);
                        out.waiting = out.waiting.saturating_add(o.waiting);
                        out.sealed = out.sealed.saturating_add(o.sealed);
                    }
                    Err(e) => {
                        out.failed = out.failed.saturating_add(1);
                        if !quiet {
                            self.status = e;
                        }
                    }
                },
                Err(e) => {
                    out.failed = out.failed.saturating_add(1);
                    if !quiet {
                        self.status = self.say(&e);
                    }
                    if CONNECT_AGAIN.contains(&e.code.as_str()) {
                        break;
                    }
                }
            }
        }
        self.last_get = Some(out);
        out
    }

    /// One review (`merge_review`) into the takeoff, keeping its request's summary: the body of `getPrices` for a
    /// review the caller already has (a test, a saved response). `requests` is 1; `sealed` is 1 when the package is
    /// still sealed.
    pub fn review_into(&mut self, model: &mut Takeoff, uuid: &str, review: &Value) -> Result<GetPricesOutcome, String> {
        let m = merge_review(model, review)?;
        let n = |k: &str| jv::num(m.get(k)).unwrap_or(0.0).max(0.0) as usize;
        let invitations = jv::arr(review.get("invitations")).map_or(&[][..], Vec::as_slice);
        let answered = invitations.iter().filter(|i| jv::truthy(i.get("answered"))).count();
        let status = review.get("package").and_then(|p| p.get("status")).and_then(Value::as_str).unwrap_or("").to_string();
        let sealed = m.get("sealed").is_some_and(|x| jv::truthy(Some(x)));
        self.info.insert(
            uuid.to_string(),
            ReviewInfo {
                sealed,
                sealed_until: review.get("sealed_until").cloned().unwrap_or(Value::Null),
                waiting: n("waiting"),
                status,
                answered,
                invited: invitations.len(),
            },
        );
        Ok(GetPricesOutcome {
            added: n("added"),
            updated: n("updated"),
            declined: n("declined"),
            late: n("late"),
            sealed: usize::from(sealed),
            waiting: n("waiting"),
            failed: 0,
            requests: 1,
            need_connect: false,
        })
    }

    /// The invitees for the invite call: what was typed, then the picked subcontractor contacts (a contact already
    /// typed is not added again).
    pub fn invitees(&self) -> (Vec<Value>, Vec<Value>) {
        let typed = parse_invitees(&self.people);
        let mut people: Vec<Value> = typed.get("people").and_then(Value::as_array).cloned().unwrap_or_default();
        let bad: Vec<Value> = typed.get("bad").and_then(Value::as_array).cloned().unwrap_or_default();
        for k in &self.picked {
            let chars: Vec<char> = k.chars().collect();
            let uuid: String = chars.iter().take(36).collect();
            let email: String = chars.iter().skip(37).collect();
            let Some(s) = self.subs.as_ref().and_then(|subs| subs.iter().find(|x| jv::str(x.get("uuid")) == Some(uuid.as_str()))) else {
                continue;
            };
            let Some(c) = s
                .get("contacts")
                .and_then(Value::as_array)
                .and_then(|cs| cs.iter().find(|x| jv::str(x.get("email")) == Some(email.as_str())))
            else {
                continue;
            };
            if people.iter().any(|p| jv::str(p.get("email")) == Some(email.as_str())) {
                continue;
            }
            let mut m = Map::new();
            m.insert("email".into(), Value::String(email.clone()));
            if let Some(n) = c.get("name") {
                m.insert("name".into(), n.clone());
            }
            if let Some(n) = s.get("company") {
                m.insert("company".into(), n.clone());
            }
            m.insert("subcontractor".into(), Value::String(uuid));
            people.push(Value::Object(m));
        }
        (people, bad)
    }

    /// `send()`: validate, then create the package (once), upload the sheets PDF, invite (at most 60), record the
    /// request and say what happened. Returns the outcome only when the invitations went out; otherwise the dialog's
    /// `msg` says why (the validation problem or the site's error). `sheet_pdf` makes the package's sheets PDF
    /// (`packageSheetsPdf`) or returns None when the package has no marks on a sheet.
    pub fn send<T: BidsTransport + ?Sized>(
        &mut self,
        model: &mut Takeoff,
        transport: &T,
        sheet_label: Option<&dyn Fn(&str) -> String>,
        sheet_pdf: &mut dyn FnMut(&Value) -> Result<Option<SheetPdf>, String>,
    ) -> Option<SendOutcome> {
        if self.busy {
            return None;
        }
        self.msg.clear();
        let due = parse_local_input(&self.due, self.zone);
        let opens = if self.seal {
            match parse_local_input(&self.opens, self.zone) {
                LocalTime::Empty => due,
                other => other,
            }
        } else {
            LocalTime::Empty
        };
        let (people, bad) = self.invitees();
        let problem = if !self.connected() {
            Some(t("bids.err.connect"))
        } else if self.title.trim().is_empty() {
            Some(t("bids.err.title"))
        } else {
            match due {
                LocalTime::At(d) if d >= self.now_ms => None,
                _ => Some(t("bids.err.due")),
            }
        };
        let problem = problem.or_else(|| match (due, opens) {
            (LocalTime::At(d), LocalTime::At(o)) if o < d => Some(t("bids.err.opens")),
            (_, LocalTime::Invalid) => Some(t("bids.err.opens")),
            _ => None,
        });
        let problem = problem.or_else(|| {
            (!bad.is_empty()).then(|| {
                let list = bad.iter().take(3).map(|x| jv::to_string(Some(x))).collect::<Vec<_>>().join(", ");
                tf("bids.err.bad", &[("list", F::S(list))])
            })
        });
        let problem = problem.or_else(|| people.is_empty().then(|| t("bids.err.nobody")));
        if let Some(p) = problem {
            self.msg = p;
            return None;
        }
        let LocalTime::At(due_ms) = due else {
            self.msg = t("bids.err.due");
            return None;
        };
        let opens_value = match opens {
            LocalTime::At(o) => Value::String(to_iso(o)),
            _ => Value::Null,
        };
        self.busy = true;
        let result = self.send_steps(model, transport, sheet_label, sheet_pdf, people, due_ms, opens_value);
        self.busy = false;
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn send_steps<T: BidsTransport + ?Sized>(
        &mut self,
        model: &mut Takeoff,
        transport: &T,
        sheet_label: Option<&dyn Fn(&str) -> String>,
        sheet_pdf: &mut dyn FnMut(&Value) -> Result<Option<SheetPdf>, String>,
        people: Vec<Value>,
        due_ms: f64,
        opens_value: Value,
    ) -> Option<SendOutcome> {
        let c = BidsClient::new(transport);
        self.msg = t("bids.step.create");
        if self.created.is_none() {
            let trade = self.pkg.get("title").cloned().unwrap_or(Value::Null);
            let form = json!({
                "title": self.title, "project": self.project, "message": self.message,
                "due": to_iso(due_ms), "opens": opens_value,
                "senderName": self.sender_name, "takeoff": self.takeoff_name,
                "trade": trade, "tz": self.timezone,
            });
            let payload = package_payload(&self.pkg, &form, sheet_label);
            match c.create_package(&payload) {
                Ok(p) if p.is_object() => self.created = Some(p),
                Ok(_) => {
                    self.msg = t("bids.err.offline");
                    return None;
                }
                Err(e) => {
                    self.msg = self.say(&e);
                    return None;
                }
            }
        }
        let Some(created) = self.created.clone() else {
            self.msg = t("bids.err.offline");
            return None;
        };
        let uuid = jv::str(created.get("uuid")).unwrap_or("").to_string();
        let done = self.sheets_done;
        if self.sheets && done == 0 {
            self.msg = t("bids.step.sheets");
            let made = match sheet_pdf(&self.pkg) {
                Ok(m) => m,
                Err(e) => {
                    self.msg = e;
                    return None;
                }
            };
            if let Some(m) = made {
                if let Err(e) = c.upload_sheets(&uuid, m.bytes) {
                    self.msg = self.say(&e);
                    return None;
                }
                self.sheets_done = m.pages;
            } else {
                self.sheets_done = 0;
            }
        }
        self.msg = t("bids.step.invite");
        let invitees: Vec<Value> = people.iter().take(60).cloned().collect();
        let results = match c.invite(&uuid, &Value::Array(invitees)) {
            Ok(v) => v,
            Err(e) => {
                self.msg = self.say(&e);
                return None;
            }
        };
        let list = jv::arr(Some(&results)).cloned().unwrap_or_default();
        let count = |st: &str| list.iter().filter(|r| jv::str(r.get("state")) == Some(st)).count();
        let ok = count("invited");
        let req = json!({
            "uuid": uuid,
            "pkg": self.pkg.get("key").cloned().unwrap_or(Value::Null),
            "title": created.get("title").cloned().unwrap_or(Value::Null),
            "at": to_iso(self.now_ms),
            "due": created.get("due").cloned().unwrap_or(Value::Null),
            "opens": created.get("opens").filter(|v| jv::truthy(Some(v))).cloned().unwrap_or(Value::String(String::new())),
            "n": ok,
        });
        if let Err(e) = add_request(model, &req) {
            self.msg = e;
            return None;
        }
        let mut notes = Vec::new();
        for (st, key) in [
            ("already", "bids.res.already"),
            ("optout", "bids.res.optout"),
            ("invalid", "bids.res.invalid"),
            ("limit", "bids.res.limit"),
            ("busy", "bids.res.busy"),
            ("failed", "bids.res.failed"),
        ] {
            let n = count(st);
            if n > 0 {
                notes.push(tf(key, &[("n", F::N(n as f64))]));
            }
        }
        let sent = tf("bids.sent", &[("n", F::N(ok as f64))]);
        let message = if notes.is_empty() { sent.clone() } else { format!("{sent} {}", notes.join(" ")) };
        self.msg = message.clone();
        self.status = sent;
        self.people.clear();
        self.picked.clear();
        if ok == people.len() {
            self.send_hidden = true;
        }
        let out = SendOutcome { sent: ok, notes, message };
        self.last_send = Some(out.clone());
        Some(out)
    }
}

/// The leveling dialog's words for a `getPrices` answer (dialogs-ui.js's `say` after Get prices).
pub fn get_prices_text(o: &GetPricesOutcome) -> String {
    if o.need_connect {
        t("bids.err.connect")
    } else if o.failed > 0 {
        t("lvl.get.failed")
    } else if o.added.saturating_add(o.updated) > 0 {
        let done = tf("lvl.get.done", &[("added", F::N(o.added as f64)), ("updated", F::N(o.updated as f64))]);
        if o.late > 0 { format!("{done} {}", tf("lvl.get.late", &[("n", F::N(o.late as f64))])) } else { done }
    } else if o.sealed > 0 {
        t("lvl.get.sealed")
    } else {
        tf("lvl.get.none", &[("n", F::N(o.waiting as f64))])
    }
}

/// The words under a request row for its last review (dialogs-ui.js): sealed until …, answered of invited, and the
/// package's status when it is not open.
pub fn review_info_text(info: &ReviewInfo, locale: &str, zone: Zone) -> String {
    let mut text = if info.sealed {
        let until = match info.sealed_until.as_str() {
            Some(x) if !x.is_empty() => iso_ms(x).map_or(String::new(), |ms| locale_datetime(ms, locale, zone)),
            _ => String::new(),
        };
        tf("lvl.req.sealed", &[("until", F::S(until)), ("answered", F::N(info.answered as f64)), ("invited", F::N(info.invited as f64))])
    } else {
        tf("lvl.req.opened", &[("answered", F::N(info.answered as f64)), ("invited", F::N(info.invited as f64))])
    };
    if info.status != "open" {
        text.push(' ');
        text.push_str(&t(&format!("lvl.req.{}", info.status)));
    }
    text
}

/// `requestText` through the module's zone and locale.
pub fn request_line(req: &Value, locale: &str, zone: Zone) -> String {
    request_text(req, locale, zone)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bidsend::{BidRequest, BidResponse, TransportError};
    use std::cell::RefCell;
    use std::collections::{HashMap, VecDeque};
    use std::rc::Rc;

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
                Some(crate::bidsend::CallBody::Text(s)) => Value::from(s.clone()),
                Some(crate::bidsend::CallBody::Bytes(b)) => Value::from(format!("bytes:{}", b.len())),
            };
            let mut st = self.0.borrow_mut();
            st.calls.push(json!({ "method": req.method, "path": req.path, "contentType": req.content_type, "body": body }));
            st.responses.pop_front().unwrap_or_else(|| Ok(BidResponse::default()))
        }
    }

    fn ok(json: Value) -> Result<BidResponse, TransportError> {
        Ok(BidResponse { status: 200, json: Some(json), headers: HashMap::new() })
    }
    fn pkg() -> Value {
        json!({
            "key": "09", "title": "Division 09", "cost": 1500, "sheets": ["h:1"],
            "items": [
                { "itemId": "i1", "name": "Base", "csi": "09 65 13", "qty": 4, "unit": "LF", "cost": 1000, "sheets": ["h:1"] },
                { "itemId": "i2", "name": "Board", "csi": "09 65 13", "qty": 2, "unit": "LF", "cost": 500, "sheets": [] }
            ]
        })
    }
    fn state() -> Value {
        json!({
            "name": "Library", "bid": { "project": "Main Library" },
            "items": [ { "id": "i1", "name": "Base", "csi": "09 65 13" }, { "id": "i2", "name": "Board", "csi": "09 65 13" } ],
            "marks": [ { "item": "i1", "sheet": "h:1", "pts": [{ "x": 1, "y": 2 }] } ]
        })
    }
    fn ui(zone: Zone) -> BidsUi {
        let mut b = BidsUi::new(zone, "en-US");
        b.connection = Connection::Transport;
        b.open_send(&state(), &pkg(), 1_792_756_800_000.0, zone, "en-US", "", "UTC");
        b
    }

    #[test]
    fn the_send_dialog_defaults() {
        let mut b = ui(Zone::Utc);
        assert_eq!(b.title, "Library: 09 Division 09");
        assert_eq!(b.project, "Main Library");
        assert_eq!(b.due, "2026-10-30T17:00");
        assert_eq!(b.opens, b.due);
        assert!(b.seal);
        assert!(b.sheets && b.sheets_enabled);
        // a package without marks on a sheet: sheets off and disabled
        let st = json!({ "name": "", "items": [], "marks": [] });
        let mut b2 = BidsUi::new(Zone::Utc, "en-US");
        b2.open_send(&st, &pkg(), 1_792_756_800_000.0, Zone::Utc, "en-US", "", "UTC");
        assert_eq!(b2.title, "Takeoff: 09 Division 09");
        assert_eq!(b2.project, "");
        assert!(!b2.sheets && !b2.sheets_enabled);
        assert!(!b2.set_field("sheets", "on"));
        assert!(b.set_field("sheets", "off") && !b.sheets);
        // a fixed zone far east: the local date of the same instant, +7 days at 17:00
        let b3 = ui(Zone::Fixed(180));
        assert_eq!(b3.due, "2026-10-30T17:00");
        // the form defaults of the JS around midnight UTC in UTC+3
        let mut b4 = BidsUi::new(Zone::Fixed(180), "en-US");
        b4.open_send(&state(), &pkg(), 1_792_794_600_000.0, Zone::Fixed(180), "en-US", "", "Europe/Istanbul");
        assert_eq!(b4.due, "2026-10-31T17:00");
    }

    #[test]
    fn the_validation_problems() {
        let mut b = ui(Zone::Utc);
        let mut m = Takeoff::default();
        let stub = Stub::default();
        let mut no_sheets = |_p: &Value| Ok(None);
        // no people
        assert!(b.send(&mut m, &stub, None, &mut no_sheets).is_none());
        assert_eq!(b.msg, t("bids.err.nobody"));
        // no title
        b.people = "sam@sub.example".into();
        b.title = "  ".into();
        assert!(b.send(&mut m, &stub, None, &mut no_sheets).is_none());
        assert_eq!(b.msg, t("bids.err.title"));
        b.title = "Library: 09 Division 09".into();
        // past due
        b.due = "2026-01-01T10:00".into();
        assert!(b.send(&mut m, &stub, None, &mut no_sheets).is_none());
        assert_eq!(b.msg, t("bids.err.due"));
        // opens before due
        b.due = "2026-12-24T17:00".into();
        b.opens = "2026-12-24T16:00".into();
        assert!(b.send(&mut m, &stub, None, &mut no_sheets).is_none());
        assert_eq!(b.msg, t("bids.err.opens"));
        b.opens = b.due.clone();
        // bad addresses
        b.people = "not an address, a@b.example".into();
        assert!(b.send(&mut m, &stub, None, &mut no_sheets).is_none());
        assert_eq!(b.msg, tf("bids.err.bad", &[("list", F::S("not an address".into()))]));
        // not connected
        b.people = "a@b.example".into();
        b.connection = Connection::None;
        assert!(b.send(&mut m, &stub, None, &mut no_sheets).is_none());
        assert_eq!(b.msg, t("bids.err.connect"));
    }

    #[test]
    fn a_send_creates_invites_and_records_the_request() {
        let mut b = ui(Zone::Utc);
        let mut m = Takeoff::default();
        b.people = "Sam Sub <sam@sub.example>, bob@bob.example\nnot an address".into();
        b.people = "Sam Sub <sam@sub.example>, bob@bob.example".into();
        let stub = Stub::default();
        stub.0.borrow_mut().responses = VecDeque::from(vec![
            ok(
                json!({ "status": "success", "data": { "package": { "uuid": "11111111-1111-1111-1111-111111111111", "title": "Library: 09", "due": "2026-10-30T17:00:00.000Z", "opens": null } } }),
            ),
            ok(json!({ "status": "success", "data": { "results": [
                { "state": "invited" }, { "state": "already" }, { "state": "optout" }, { "state": "invited" }
            ] } })),
        ]);
        let mut no_sheets = |_p: &Value| Ok(None);
        let out = b.send(&mut m, &stub, None, &mut no_sheets).unwrap();
        assert_eq!(out.sent, 2);
        assert_eq!(out.notes, vec![tf("bids.res.already", &[("n", F::N(1.0))]), tf("bids.res.optout", &[("n", F::N(1.0))])]);
        assert_eq!(out.message, format!("{} {}", tf("bids.sent", &[("n", F::N(2.0))]), out.notes.join(" ")));
        assert!(b.send_hidden);
        assert_eq!(b.people, "");
        // the two calls: POST packages then invite with the two invitees
        let calls = stub.0.borrow().calls.clone();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0]["method"], "POST");
        assert_eq!(calls[0]["path"], "/api/v1/bids/packages");
        assert_eq!(calls[1]["path"], "/api/v1/bids/packages/11111111-1111-1111-1111-111111111111/invite");
        let body: Value = serde_json::from_str(calls[1]["body"].as_str().unwrap_or("")).unwrap_or(Value::Null);
        assert_eq!(body["invitees"].as_array().map(Vec::len), Some(2));
        // the request recorded in the takeoff
        let reqs = m.state["bidreqs"].as_array().cloned().unwrap_or_default();
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0]["pkg"], "09");
        assert_eq!(reqs[0]["n"].as_f64(), Some(2.0));
        assert_eq!(reqs[0]["title"], "Library: 09");
        assert_eq!(reqs[0]["at"], "2026-10-23T12:00:00.000Z");
        // a second send reuses the package (no new create)
        b.people = "a@b.example".into();
        let calls0 = stub.0.borrow().calls.len();
        let _ = b.send(&mut m, &stub, None, &mut no_sheets);
        assert_eq!(stub.0.borrow().calls.len(), calls0 + 1);
        assert_eq!(stub.0.borrow().calls[calls0]["path"], "/api/v1/bids/packages/11111111-1111-1111-1111-111111111111/invite");
    }

    #[test]
    fn the_error_words_and_the_connection() {
        let offline =
            BidsError { code: "offline".into(), status: 0, message: "offline".into(), errors: None, retry_after: None, extras: false };
        assert_eq!(error_text(&offline), (t("bids.err.offline"), false));
        let expired = BidsError { code: "token_expired".into(), ..offline.clone() };
        let mut b = ui(Zone::Utc);
        b.connection = Connection::Token;
        assert_eq!(b.say(&expired), t("bids.err.connect"));
        assert_eq!(b.connection, Connection::None);
        let field = BidsError {
            code: "invalid".into(),
            status: 422,
            message: "bad".into(),
            errors: Some(json!({ "title": "too long" })),
            retry_after: None,
            extras: true,
        };
        assert_eq!(error_text(&field), ("too long".into(), false));
        let closed = BidsError { code: "bids_closed".into(), ..offline.clone() };
        assert_eq!(error_text(&closed).0, t("bids.err.closed"));
        let slow = BidsError { code: "throttled".into(), ..offline.clone() };
        assert_eq!(error_text(&slow).0, t("bids.err.slow"));
        let not_allowed = BidsError { code: "not_allowed".into(), ..offline.clone() };
        assert_eq!(error_text(&not_allowed).0, t("bids.err.studio"));
        // the connection line
        let mut b2 = BidsUi::new(Zone::Utc, "en-US");
        let view = b2.connection_view();
        assert!(!view.connected);
        assert_eq!(view.note, t("bids.conn.need"));
        assert_eq!(view.button.as_deref(), Some(t("bids.conn.btn").as_str()));
        b2.connect_clicked();
        assert_eq!(b2.msg, t("bids.conn.opened"));
        b2.connection = Connection::Desktop;
        assert_eq!(b2.connection_view().note, t("bids.conn.studio"));
        b2.connection = Connection::Token;
        assert_eq!(b2.connection_view().note, t("bids.conn.ok"));
    }

    fn review_payload() -> Value {
        json!({
            "package": { "uuid": "11111111-1111-1111-1111-111111111111", "pkg": "09", "status": "open" },
            "sealed": false,
            "sealed_until": null,
            "invitations": [ { "answered": true }, { "answered": false }, { "answered": false } ],
            "bids": [
                { "response": "22222222-2222-2222-2222-222222222222", "bidder": "Sub A", "amount_cents": 120000, "revision": 1, "excl": [], "note": "" }
            ]
        })
    }

    #[test]
    fn get_prices_merges_and_keeps_the_info() {
        let mut b = ui(Zone::Utc);
        let mut m = Takeoff::default();
        m.state = json!({
            "items": [ { "id": "i1", "name": "Base", "csi": "09 65 13" }, { "id": "i2", "name": "Board", "csi": "09 65 13" } ],
            "bidreqs": [
                { "uuid": "11111111-1111-1111-1111-111111111111", "pkg": "09", "title": "Library: 09", "at": "2026-10-30T00:00:00Z", "due": "2026-10-30T17:00:00Z", "opens": "", "n": 2 }
            ]
        });
        let stub = Stub::default();
        stub.0.borrow_mut().responses = VecDeque::from(vec![ok(json!({ "status": "success", "data": review_payload() }))]);
        let out = b.get_prices(&mut m, &stub, Some("09"), false);
        assert_eq!(out.added, 1);
        assert_eq!(out.waiting, 2);
        assert_eq!(out.requests, 1);
        assert_eq!(out.failed, 0);
        assert_eq!(get_prices_text(&out), tf("lvl.get.done", &[("added", F::N(1.0)), ("updated", F::N(0.0))]));
        let bids = m.state["bids"].as_array().cloned().unwrap_or_default();
        assert_eq!(bids.len(), 1);
        assert_eq!(bids[0]["bidder"], "Sub A");
        assert_eq!(bids[0]["amount"].as_f64(), Some(120000.0));
        let info = b.info.get("11111111-1111-1111-1111-111111111111").cloned().unwrap();
        assert_eq!(info.answered, 1);
        assert_eq!(info.invited, 3);
        assert_eq!(info.waiting, 2);
        assert!(!info.sealed);
        assert_eq!(review_info_text(&info, "en-US", Zone::Utc), "Opened. 1 of 3 have answered.");
        // the request row line and info
        let rows = b.requests(&m.state, Some("09"));
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].text, "Sent to 2 people. Due Oct 30, 2026, 5:00 PM; prices show as they arrive.");
        assert!(rows[0].info.is_some());
        // not connected: failed with needConnect, no call
        b.connection = Connection::None;
        let mut m2 = Takeoff::default();
        m2.state = m.state.clone();
        m2.state["bids"] = Value::Null;
        let out2 = b.get_prices(&mut m2, &stub, None, false);
        assert!(out2.need_connect && out2.failed == 1);
        assert_eq!(get_prices_text(&out2), t("bids.err.connect"));
    }

    #[test]
    fn subcontractors_are_picked_into_the_invitees() {
        let mut b = ui(Zone::Utc);
        b.subs = Some(vec![
            json!({ "uuid": "33333333-3333-3333-3333-333333333333", "company": "Zeta", "trades": "09 01", "contacts": [ { "email": "z@z.example", "name": "Zed" } ] }),
            json!({ "uuid": "44444444-4444-4444-4444-444444444444", "company": "Alpha", "trades": "03 01", "contacts": [ { "email": "a@a.example", "name": "Ann" } ] }),
        ]);
        let order: Vec<String> = b.subs_sorted().iter().map(|s| jv::to_string(s.get("company"))).collect();
        assert_eq!(order, vec!["Zeta".to_string(), "Alpha".to_string()]);
        b.people = "Ann <A@A.example>".into();
        b.pick("44444444-4444-4444-4444-444444444444", "a@a.example", true);
        b.pick("33333333-3333-3333-3333-333333333333", "z@z.example", true);
        let (people, bad) = b.invitees();
        assert!(bad.is_empty());
        assert_eq!(people.len(), 2);
        // the typed Ann (email lowercased) keeps out the picked contact of the same address
        assert_eq!(people[0]["email"], "a@a.example");
        assert_eq!(people[0]["name"], "Ann");
        assert!(people[0].get("company").is_none());
        assert_eq!(people[1]["email"], "z@z.example");
        assert_eq!(people[1]["name"], "Zed");
        assert_eq!(people[1]["company"], "Zeta");
        assert_eq!(people[1]["subcontractor"], "33333333-3333-3333-3333-333333333333");
    }
}
