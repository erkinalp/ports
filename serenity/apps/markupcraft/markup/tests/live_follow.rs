//! `live-follow.js` tracker state and leader detection.

use cc_markup::live_follow::{FollowTracker, FollowView};
use serde_json::{Value, json};

struct View;
impl FollowView for View {
    fn mine(&mut self) -> Option<Value> {
        Some(json!({"k":"2d","c":[0,0],"u":1,"w":100,"h":100}))
    }
    fn move_view(&mut self, _their: &Value, _use_apply: bool) -> bool {
        true
    }
    fn go_space(&mut self, _sp: &str) -> bool {
        false
    }
    fn space_name(&self, sp: &str) -> String {
        sp.to_string()
    }
}

#[test]
fn follow_tracker_tracks_the_leader_and_stops() {
    let peers = vec![(1.0, json!({"c":1,"name":"Host","role":"host","state":"in"}))];
    let presence = vec![(1.0, json!({"ld":1}))];
    assert_eq!(FollowTracker::leader_now(&peers, &presence, 2.0), 1.0);
    let mut t = FollowTracker::default();
    t.follow(1.0, true);
    assert_eq!(t.following, 1.0);
    assert!(t.by_lead);
    t.stop();
    assert_eq!(t.following, 0.0);
    // a missing followed peer stops the tracker
    let mut t2 = FollowTracker::default();
    t2.follow(9.0, false);
    t2.track(&[], &[], 2.0, "s1", &mut View);
    assert_eq!(t2.following, 0.0);
}
