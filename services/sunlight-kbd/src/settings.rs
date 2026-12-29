//! Account-scoped keyboard preferences. Callers must derive uid from the
//! authenticated login, never from an application request or service identity.
use crate::{layout, Keyboard, SwitchShortcut};

const PREF_BYTES: usize = 18;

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

impl Keyboard {
    /// Version 2: model, enabled-layout order, default index, shortcut and
    /// repeat controls. The map IDs are indices into the validated built-in
    /// registry; ID 9 is admitted only after a validated custom map is loaded.
    pub fn preferences(&self) -> [u8; PREF_BYTES] {
        let mut bytes = [0; PREF_BYTES];
        bytes[0] = 2;
        bytes[1] = self.model as u8;
        bytes[2] = self.enabled_count as u8;
        bytes[3] = self.default_slot as u8;
        bytes[4] = self.shortcut as u8;
        bytes[5] = self.repeat_enabled as u8;
        bytes[6..8].copy_from_slice(&self.repeat_interval_ms.to_le_bytes());
        bytes[8..8 + self.enabled_count].copy_from_slice(&self.enabled[..self.enabled_count]);
        bytes
    }

    pub fn configure(&mut self, data: &[u8]) -> bool {
        // Read old SUNINPUT-01 preferences as a one-layout migration.
        if let [1, model, selected, enabled @ 0..=1, lo, hi] = data {
            let Some(&model) = layout::MODELS.get(*model as usize) else {
                return false;
            };
            if *selected as usize >= layout::BUILTINS.len() {
                return false;
            }
            self.model = model;
            self.enabled = [*selected, 0, 0, 0, 0, 0, 0, 0, 0, 0];
            self.enabled_count = 1;
            self.selected = 0;
            self.default_slot = 0;
            self.repeat_enabled = *enabled != 0;
            self.repeat_interval_ms = u16::from_le_bytes([*lo, *hi]);
            return true;
        }
        if data.len() != PREF_BYTES || data[0] != 2 || data[5] > 1 {
            return false;
        }
        let Some(&model) = layout::MODELS.get(data[1] as usize) else {
            return false;
        };
        let count = data[2] as usize;
        let default = data[3] as usize;
        let Some(shortcut) = (match data[4] {
            0 => Some(SwitchShortcut::AltShift),
            1 => Some(SwitchShortcut::SuperSpace),
            _ => None,
        }) else {
            return false;
        };
        if count == 0 || count > self.enabled.len() || default >= count {
            return false;
        }
        let mut seen = [false; 10];
        for &id in &data[8..8 + count] {
            if id as usize > layout::BUILTINS.len()
                || (id == 9 && self.custom.is_none())
                || seen[id as usize]
            {
                return false;
            }
            seen[id as usize] = true;
        }
        if data[8 + count..].iter().any(|&byte| byte != 0) {
            return false;
        }
        self.model = model;
        self.enabled = [0; 10];
        self.enabled[..count].copy_from_slice(&data[8..8 + count]);
        self.enabled_count = count;
        self.selected = default;
        self.default_slot = default;
        self.shortcut = shortcut;
        self.repeat_enabled = data[5] != 0;
        self.repeat_interval_ms = u16::from_le_bytes([data[6], data[7]]);
        self.composition = None;
        true
    }

    pub fn load(uid: u32) -> Self {
        let mut keyboard = Self::default();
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

    /// Validate before writing. KV enforces caller account scope.
    pub fn install_for_account(uid: u32, bytes: &[u8]) -> bool {
        let mut name = [0; 48];
        layout::validate(bytes).is_some()
            && sunlight_ipc::notification_kv_put(key(&mut name, uid, ":input:map"), bytes)
    }

    pub fn save(&self, uid: u32) -> bool {
        let mut name = [0; 48];
        sunlight_ipc::notification_kv_put(
            key(&mut name, uid, ":input:preferences"),
            &self.preferences(),
        )
    }
}
