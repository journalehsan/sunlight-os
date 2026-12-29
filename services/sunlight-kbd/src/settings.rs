//! Account-scoped preferences. Callers must derive uid from authenticated
//! login, never from an application request or the service's own getuid().
fn key<'a>(buf: &'a mut [u8; 48], mut uid: u32, suffix: &str) -> &'a str {
    let mut at = 20;
    buf[at..at + suffix.len()].copy_from_slice(suffix.as_bytes());
    loop {
        at -= 1;
        buf[at] = b'0' + (uid % 10) as u8;
        uid /= 10;
        if uid == 0 {
            break;
        }
    }
    buf[at - 8..at].copy_from_slice(b"account:");
    core::str::from_utf8(&buf[at - 8..20 + suffix.len()]).unwrap()
}
use crate::{layout, Keyboard};

impl Keyboard {
    pub fn preferences(&self) -> [u8; 6] {
        [
            1,
            self.model as u8,
            self.selected as u8,
            self.repeat_enabled as u8,
            self.repeat_interval_ms as u8,
            (self.repeat_interval_ms >> 8) as u8,
        ]
    }

    pub fn configure(&mut self, data: &[u8]) -> bool {
        let [1, model, index, enabled @ 0..=1, lo, hi] = *data else {
            return false;
        };
        let Some(&model) = layout::MODELS.get(model as usize) else {
            return false;
        };
        if index as usize >= self.layouts().count() {
            return false;
        }
        self.model = model;
        self.selected = index as usize;
        self.repeat_enabled = enabled != 0;
        self.repeat_interval_ms = u16::from_le_bytes([lo, hi]);
        self.composition = None;
        true
    }

    pub fn load(uid: u32) -> Self {
        let mut keyboard = Self::default();
        // One extra byte detects truncated oversized KV values.
        let mut buf = [0; layout::MAP_BYTES + 1];
        let mut name = [0; 48];
        let path = key(&mut name, uid, ":input:map");
        if let Some(size) = sunlight_ipc::notification_kv_get_into(path, &mut buf) {
            keyboard.install(&buf[..size]);
        }
        let mut name = [0; 48];
        let path = key(&mut name, uid, ":input:preferences");
        if let Some(size) = sunlight_ipc::notification_kv_get_into(path, &mut buf) {
            keyboard.configure(&buf[..size]);
        }
        keyboard
    }

    /// Account KV verifies the caller. The live seat only reads the map
    /// on the next authenticated session activation.
    pub fn install_for_account(uid: u32, bytes: &[u8]) -> bool {
        let mut name = [0; 48];
        layout::validate(bytes).is_some()
            && sunlight_ipc::notification_kv_put(key(&mut name, uid, ":input:map"), bytes)
    }

    pub fn save(&self, uid: u32) -> bool {
        let mut name = [0; 48];
        let path = key(&mut name, uid, ":input:preferences");
        sunlight_ipc::notification_kv_put(path, &self.preferences())
    }
}
