//! `requestText` (`bidsend.js`) against the JS module run under node (TZ=UTC, the English catalog): the request line
//! with the due/opens dates in the locale's medium date and short time, for en-US and es-MX, singular/plural, with
//! no dates, and on a non-UTC zone.

use cc_clock::Zone;
use cc_takeoff::bidsend::request_text;
use serde_json::json;

#[test]
fn the_request_text() {
    let utc = Zone::Fixed(0);
    let reqs = [
        (
            json!({ "n": 3, "due": "2026-10-30T14:15:00Z", "opens": "2026-11-05T09:00:00Z" }),
            "Sent to 3 people. Due Oct 30, 2026, 2:15 PM, sealed until Nov 5, 2026, 9:00 AM.",
        ),
        (
            json!({ "n": 1, "due": "2026-10-30T14:15:00Z", "opens": null }),
            "Sent to 1 person. Due Oct 30, 2026, 2:15 PM; prices show as they arrive.",
        ),
        (json!({ "n": 2, "due": null, "opens": null }), "Sent to 2 people. Due ; prices show as they arrive."),
        (
            json!({ "n": 1, "due": "2026-01-05T00:00:00Z", "opens": null }),
            "Sent to 1 person. Due Jan 5, 2026, 12:00 AM; prices show as they arrive.",
        ),
        (
            json!({ "n": 0, "due": "2026-10-30T09:05:00Z", "opens": null }),
            "Sent to 0 people. Due Oct 30, 2026, 9:05 AM; prices show as they arrive.",
        ),
    ];
    for (req, want) in reqs {
        assert_eq!(request_text(&req, "en-US", utc), want);
    }
    let three = json!({ "n": 3, "due": "2026-10-30T14:15:00Z", "opens": "2026-11-05T09:00:00Z" });
    assert_eq!(request_text(&three, "es-MX", utc), "Sent to 3 people. Due 30 oct 2026, 2:15 p.m., sealed until 5 nov 2026, 9:00 a.m..");
    let one = json!({ "n": 1, "due": "2026-10-30T14:15:00Z", "opens": null });
    assert_eq!(request_text(&one, "es-MX", utc), "Sent to 1 person. Due 30 oct 2026, 2:15 p.m.; prices show as they arrive.");
    // the app's zone (UTC+3): the same instant reads 5:15 PM
    assert_eq!(request_text(&one, "en-US", Zone::Fixed(180)), "Sent to 1 person. Due Oct 30, 2026, 5:15 PM; prices show as they arrive.");
    // an offset in the input moves the instant
    let plus = json!({ "n": 1, "due": "2026-10-30T17:15:00+03:00", "opens": null });
    assert_eq!(request_text(&plus, "en-US", utc), "Sent to 1 person. Due Oct 30, 2026, 2:15 PM; prices show as they arrive.");
    // an unreadable date is no date
    let bad = json!({ "n": 1, "due": "garbage", "opens": null });
    assert_eq!(request_text(&bad, "en-US", utc), "Sent to 1 person. Due ; prices show as they arrive.");
    // the dates themselves: en-US and es-MX
    assert_eq!(cc_takeoff::bidsend::locale_datetime(1793369700000.0, "en-US", utc), "Oct 30, 2026, 2:15 PM");
    assert_eq!(cc_takeoff::bidsend::locale_datetime(1793369700000.0, "es-MX", utc), "30 oct 2026, 2:15 p.m.");
}
