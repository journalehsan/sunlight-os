//! Minimal future client shape. Native transport binding is intentionally deferred.
use sunlight_state_storage::protocol::{Frame, Request};

fn main() {
    let frame = Frame::new(Request::Read {
        name: "example.json".into(),
    });
    println!("state protocol v{} request={frame:?}", frame.version);
}
