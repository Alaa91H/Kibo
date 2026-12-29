use super::*;

#[test]
fn probe_tracker_accepts_only_current_pending_result() {
    let mut tracker = ProbeTracker::default();
    let first = match tracker.start("mozhi", "mozhi@http://a") {
        Some(token) => token,
        None => panic!("first probe must start"),
    };
    assert!(tracker.start("mozhi", "mozhi@http://a").is_none());
    assert!(tracker.pending().is_some());
    let pending = match tracker.pending() {
        Some(token) => token,
        None => panic!("probe must be pending"),
    };
    assert!(pending.matches_current("mozhi", "mozhi@http://a"));
    // Selecting another provider mid-probe is not "checking".
    assert!(!pending.matches_current("google", "google"));
    // A URL change makes the in-flight probe stale.
    assert!(!pending.matches_current("mozhi", "mozhi@http://b"));
    assert!(tracker.matches_result(&first, "mozhi@http://a"));
    assert!(!tracker.matches_result(&first, "mozhi@http://b"));
    tracker.clear();
    assert!(tracker.pending().is_none());
    assert!(!tracker.matches_result(&first, "mozhi@http://a"));
    // A new same-scope probe gets a new sequence; the old token stays stale.
    let second = match tracker.start("mozhi", "mozhi@http://a") {
        Some(token) => token,
        None => panic!("second probe must start"),
    };
    assert_ne!(first, second);
    assert!(!tracker.matches_result(&first, "mozhi@http://a"));
    assert!(tracker.matches_result(&second, "mozhi@http://a"));
    tracker.clear();
    assert!(tracker.pending().is_none());
    assert!(!tracker.matches_result(&second, "mozhi@http://a"));
}
