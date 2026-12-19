//! `addon-job-worker.js`'s progress/error rules.

use cc_markup::addon_job::*;

#[test]
fn addon_progress_and_errors_follow_the_worker() {
    assert_eq!(clamp_progress(f64::NAN), 0.0);
    assert_eq!(clamp_progress(2.0), 1.0);
    assert_eq!(clamp_progress(-1.0), 0.0);
    assert!(!progress_due(1000.0, 960.0, 0.5));
    assert!(progress_due(1000.0, 960.0, 1.0));
    assert!(progress_due(1000.0, 900.0, 0.5));
    assert_eq!(error_code(None, false), "job_failed");
    assert_eq!(error_code(None, true), "cancelled");
    assert_eq!(error_code(Some("bad_fn"), true), "bad_fn");
    assert_eq!(error_message(&"x".repeat(600)).chars().count(), 500);
    let mut s = Stop::default();
    assert!(!s.cancelled());
    s.cancel();
    assert!(s.cancelled());
}
