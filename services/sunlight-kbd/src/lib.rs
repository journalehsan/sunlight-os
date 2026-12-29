#![no_std]
pub mod layout;
pub mod live;
mod settings;
pub mod sources;
use layout::{lookup, Model, BUILTINS, MAP_BYTES};
use sunlight_ipc::{KEY_ALTGR, KEY_EXTENDED, KEY_PHYSICAL, KEY_REPEAT};

#[derive(Default, Clone, Copy)]
struct Modifiers {
    sides: u8,
    ctrl: bool,
    alt: bool,
    shift: bool,
    super_key: bool,
}

/// Decode the prefixes needed by the physical event protocol. Pause has
/// no event in that protocol; its embedded Ctrl and Num Lock bytes are not
/// separate keys.
#[derive(Default)]
pub struct Set1Decoder {
    extended: bool,
    pause_bytes: usize,
}

impl Set1Decoder {
    pub fn push(&mut self, byte: u8) -> Option<(u8, bool)> {
        const PAUSE_TAIL: [u8; 5] = [0x1d, 0x45, 0xe1, 0x9d, 0xc5];
        if self.pause_bytes != 0 {
            let next = self.pause_bytes - 1;
            self.pause_bytes = 0;
            if byte == PAUSE_TAIL[next] {
                if next + 1 < PAUSE_TAIL.len() {
                    self.pause_bytes = next + 2;
                }
                return None;
            }
            // Recover on the first unexpected byte.
        }
        match byte {
            0xe1 => {
                self.extended = false;
                self.pause_bytes = 1;
                None
            }
            0xe0 => {
                self.extended = true;
                None
            }
            _ => Some((byte, core::mem::take(&mut self.extended))),
        }
    }
}

/// Native scalar composition: Ctrl+Shift+U, one to six hex digits, Enter.
/// Preedit stays private here; Escape cancels and Backspace removes a digit.
/// No partial text reaches an application or diagnostic output.
pub struct Keyboard {
    pub model: Model,
    selected: usize,
    default_slot: usize,
    enabled: [u8; 10],
    enabled_count: usize,
    shortcut: SwitchShortcut,
    switch_candidate: bool,
    switch_chord_used: bool,
    custom: Option<[u8; MAP_BYTES]>,
    pub repeat_enabled: bool,
    /// Optional throttle on source typematic. Zero preserves the hardware rate.
    pub repeat_interval_ms: u16,
    last_repeat: Option<(u8, u64)>,
    mods: Modifiers,
    composition: Option<(u32, u8)>,
    down: [u64; 4],
    locks: u8,
}
impl Default for Keyboard {
    fn default() -> Self {
        Self {
            model: Model::Generic,
            selected: 0,
            default_slot: 0,
            enabled: [0; 10],
            enabled_count: 1,
            shortcut: SwitchShortcut::AltShift,
            switch_candidate: false,
            switch_chord_used: false,
            custom: None,
            repeat_enabled: true,
            repeat_interval_ms: 0,
            last_repeat: None,
            mods: Modifiers::default(),
            composition: None,
            down: [0; 4],
            locks: 0,
        }
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum SwitchShortcut {
    #[default]
    AltShift = 0,
    SuperSpace = 1,
}

impl Keyboard {
    pub fn layouts(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.enabled[..self.enabled_count].iter().map(|&id| {
            if id == 9 {
                "custom"
            } else {
                BUILTINS[id as usize].0
            }
        })
    }
    pub fn active(&self) -> &'static str {
        self.layout_id(self.selected).map_or("us", |id| {
            if id == 9 {
                "custom"
            } else {
                BUILTINS[id as usize].0
            }
        })
    }
    fn layout_id(&self, position: usize) -> Option<u8> {
        self.enabled
            .get(position)
            .copied()
            .filter(|_| position < self.enabled_count)
    }
    fn position_of(&self, id: u8) -> Option<usize> {
        self.enabled[..self.enabled_count]
            .iter()
            .position(|&entry| entry == id)
    }
    pub fn enabled_ids(&self) -> ([u8; 10], usize) {
        (self.enabled, self.enabled_count)
    }
    pub fn default_index(&self) -> usize {
        self.default_slot
    }
    pub fn shortcut(&self) -> SwitchShortcut {
        self.shortcut
    }
    pub fn set_shortcut(&mut self, shortcut: SwitchShortcut) {
        self.shortcut = shortcut;
        self.switch_candidate = false;
    }
    pub fn add_layout(&mut self, name: &str) -> bool {
        let Some(id) = BUILTINS
            .iter()
            .position(|(id, _)| *id == name)
            .map(|id| id as u8)
            .or_else(|| (name == "custom" && self.custom.is_some()).then_some(9))
        else {
            return false;
        };
        if self.position_of(id).is_some() || self.enabled_count == self.enabled.len() {
            return false;
        }
        self.enabled[self.enabled_count] = id;
        self.enabled_count += 1;
        true
    }
    pub fn remove_layout(&mut self, position: usize) -> bool {
        if self.enabled_count <= 1 || position >= self.enabled_count {
            return false;
        }
        for i in position..self.enabled_count - 1 {
            self.enabled[i] = self.enabled[i + 1];
        }
        self.enabled_count -= 1;
        if self.selected == position {
            self.selected = position.min(self.enabled_count - 1);
        } else if self.selected > position {
            self.selected -= 1;
        }
        if self.default_slot == position {
            self.default_slot = position.min(self.enabled_count - 1);
        } else if self.default_slot > position {
            self.default_slot -= 1;
        }
        self.switch_candidate = false;
        true
    }
    pub fn move_layout(&mut self, position: usize, delta: isize) -> bool {
        let Some(target) = position.checked_add_signed(delta) else {
            return false;
        };
        if position >= self.enabled_count || target >= self.enabled_count {
            return false;
        }
        self.enabled.swap(position, target);
        if self.selected == position {
            self.selected = target;
        } else if self.selected == target {
            self.selected = position;
        }
        if self.default_slot == position {
            self.default_slot = target;
        } else if self.default_slot == target {
            self.default_slot = position;
        }
        true
    }
    pub fn set_default(&mut self, position: usize) -> bool {
        if position >= self.enabled_count {
            return false;
        }
        self.default_slot = position;
        self.selected = position;
        self.composition = None;
        true
    }
    /// Short printable identifier for password prompts and shell chrome.
    pub fn indicator(&self) -> [u8; 4] {
        let mut bytes = [0; 4];
        let label = layout::language(self.active())
            .map(|language| language.indicator)
            .unwrap_or("CU");
        for (byte, ch) in bytes.iter_mut().zip(label.bytes()) {
            *byte = ch.to_ascii_uppercase();
        }
        bytes
    }
    pub fn select(&mut self, name: &str) -> bool {
        let Some(id) = BUILTINS
            .iter()
            .position(|x| x.0 == name)
            .map(|x| x as u8)
            .or_else(|| (name == "custom" && self.custom.is_some()).then_some(9))
        else {
            return false;
        };
        let Some(index) = self.position_of(id) else {
            return false;
        };
        self.selected = index;
        self.composition = None;
        true
    }
    pub fn install(&mut self, data: &[u8]) -> bool {
        let Some(map) = layout::validate(data) else {
            return false;
        };
        self.custom = Some(*map);
        if self.position_of(9).is_none() && self.enabled_count < self.enabled.len() {
            self.enabled[self.enabled_count] = 9;
            self.enabled_count += 1;
        }
        self.composition = None;
        true
    }
    fn map(&self) -> &[u8; MAP_BYTES] {
        let id = self.layout_id(self.selected).unwrap_or(0);
        if id == 9 {
            self.custom.as_ref().unwrap_or(BUILTINS[0].1)
        } else {
            BUILTINS[id as usize].1
        }
    }
    pub fn preview_character(&self, name: &str, position: u8, shift: bool) -> Option<char> {
        let id = BUILTINS.iter().position(|(id, _)| *id == name)?;
        let level = u8::from(shift) | ((self.locks & 2) << 1);
        lookup(BUILTINS[id].1, self.model, position, level)
    }
    pub fn reset_focus(&mut self) {
        self.composition = None;
        self.mods = Modifiers::default();
        self.down = [0; 4];
        self.switch_candidate = false;
        self.switch_chord_used = false;
        self.last_repeat = None;
    }

    /// Called only by the authenticated owner of this seat.
    pub fn route(&mut self, event: u64, allow_switch: bool) -> Option<(u64, Option<u64>)> {
        let now = if self.repeat_interval_ms != 0 && event & KEY_REPEAT != 0 {
            sunlight_ipc::monotonic_millis()
        } else {
            0
        };
        self.route_at(event, allow_switch, now)
    }

    pub fn route_at(
        &mut self,
        event: u64,
        allow_switch: bool,
        now: u64,
    ) -> Option<(u64, Option<u64>)> {
        if event & sunlight_ipc::KEY_DEVICE_RESET != 0 {
            self.composition = None;
            return None;
        }
        let (key, down, ..) = sunlight_ipc::unpack_key_event(event);
        let ext = event & KEY_EXTENDED != 0;
        let id = key | ((ext as u8) << 7);
        if event & KEY_REPEAT != 0
            && (!self.repeat_enabled || self.down[(id / 64) as usize] & (1u64 << (id % 64)) == 0)
        {
            return None;
        }
        if event & KEY_REPEAT != 0 {
            if self.last_repeat.is_some_and(|(previous, at)| {
                previous == id && now.saturating_sub(at) < self.repeat_interval_ms as u64
            }) {
                return None;
            }
            self.last_repeat = Some((id, now));
        } else if self.last_repeat.is_some_and(|(previous, _)| previous == id) {
            self.last_repeat = None;
        }
        let result = self.process(key | if down { 0 } else { 128 }, ext);
        let switch_key = match self.shortcut {
            SwitchShortcut::AltShift => {
                (key == 0x38 && !ext) || ((key == 0x2a || key == 0x36) && !ext)
            }
            SwitchShortcut::SuperSpace => key == 0x39 && !ext,
        };
        if switch_key || self.switch_candidate {
            let chord = match self.shortcut {
                SwitchShortcut::AltShift => {
                    (self.mods.sides & 0x10 != 0)
                        && self.mods.sides & 0x20 == 0
                        && self.mods.shift
                        && !self.mods.ctrl
                        && !self.mods.super_key
                }
                SwitchShortcut::SuperSpace => {
                    self.mods.super_key && !self.mods.alt && !self.mods.ctrl
                }
            };
            let consume_space = self.shortcut == SwitchShortcut::SuperSpace
                && switch_key
                && (self.switch_candidate || (allow_switch && down && chord));
            if allow_switch && down && switch_key && chord && !self.switch_candidate {
                self.switch_candidate = true;
                self.switch_chord_used = false;
            } else if self.switch_candidate
                && down
                && !switch_key
                && !matches!(
                    (key, ext),
                    (0x38, false) | (0x2a, false) | (0x36, false) | (0x5b, true) | (0x5c, true)
                )
            {
                self.switch_chord_used = true;
            }
            let completed = self.switch_candidate && !down && switch_key;
            if completed {
                if allow_switch && !self.switch_chord_used {
                    let count = self.enabled_count;
                    if count > 1 {
                        self.selected = (self.selected + 1) % count;
                        self.composition = None;
                    }
                }
                self.switch_candidate = false;
            }
            // Forward modifier edges for Alt+Tab and Alt+F4. Never eat plain Space.
            if consume_space {
                return None;
            }
        }
        Some(result)
    }

    pub fn leds(&self) -> u8 {
        self.locks
    }

    pub fn physical(&mut self, scancode: u8, extended: bool) -> u64 {
        let pressed = scancode & 0x80 == 0;
        let code = scancode & 0x7f;
        let side = match (extended, code) {
            (false, 0x2a) => 1,
            (false, 0x36) => 2,
            (false, 0x1d) => 4,
            (true, 0x1d) => 8,
            (false, 0x38) => 16,
            (true, 0x38) => 32,
            (true, 0x5b) => 64,
            (true, 0x5c) => 128,
            _ => 0,
        };
        if pressed {
            self.mods.sides |= side;
        } else {
            self.mods.sides &= !side;
        }
        self.mods.shift = self.mods.sides & 3 != 0;
        self.mods.ctrl = self.mods.sides & 12 != 0;
        self.mods.alt = self.mods.sides & 48 != 0;
        self.mods.super_key = self.mods.sides & 192 != 0;
        let identity = code | (u8::from(extended) << 7);
        let word = &mut self.down[usize::from(identity / 64)];
        let mask = 1u64 << (identity % 64);
        let repeated = pressed && *word & mask != 0;
        if pressed {
            if *word & mask == 0 && !extended {
                self.locks ^= match code {
                    0x45 => 1,
                    0x3a => 2,
                    0x46 => 4,
                    _ => 0,
                };
            }
            *word |= mask;
        } else {
            *word &= !mask;
        }
        sunlight_ipc::pack_key_event(
            code,
            pressed,
            self.mods.shift,
            self.mods.ctrl,
            self.mods.alt,
            self.mods.super_key,
            None,
        ) | KEY_PHYSICAL
            | if extended { KEY_EXTENDED } else { 0 }
            | if repeated { KEY_REPEAT } else { 0 }
    }

    pub fn process(&mut self, scancode: u8, extended: bool) -> (u64, Option<u64>) {
        let event = self.physical(scancode, extended);
        let (code, pressed, ..) = sunlight_ipc::unpack_key_event(event);
        let side = sources::modifier(code | ((extended as u8) << 7));
        let altgr = self.mods.sides & 32 != 0 && self.map()[4] != 0;
        let alt = self.mods.sides & 16 != 0 || (self.mods.alt && !altgr);
        let level = self.mods.shift as u8 | ((altgr as u8) << 1) | ((self.locks & 2) << 1);
        let text = match (pressed, extended, code) {
            (true, _, 0x1c) => Some('\n'),
            (true, true, 0x35) => Some('/'),
            (true, false, 0x01) => Some('\x1b'),
            (true, false, 0x0e) => Some('\x08'),
            (true, false, 0x0f) => Some('\t'),
            (true, false, 0x37) => Some('*'),
            (true, false, 0x4a) => Some('-'),
            (true, false, 0x4e) => Some('+'),
            (true, false, 0x47..=0x53) if (self.locks & 1 != 0) != self.mods.shift => {
                Some(b"789-456+1230."[(code - 0x47) as usize] as char)
            }
            (true, false, _) if self.mods.ctrl || alt || self.mods.super_key => {
                lookup(BUILTINS[0].1, self.model, code, level & 5)
            }
            (true, false, _) => lookup(self.map(), self.model, code, level),
            _ => None,
        };
        let mut ascii = text.filter(char::is_ascii).map(|c| c as u8);
        let mut commit = None;
        let was_composing = self.composition.is_some();
        // Preserve every physical transition, including releases during preedit.
        if pressed && code == 0x16 && self.mods.ctrl && self.mods.shift {
            self.composition = Some((0, 0));
            ascii = None;
        } else if let Some((value, digits)) = self.composition {
            ascii = None;
            if pressed {
                match code {
                    0x01 => self.composition = None,
                    0x0e => self.composition = Some((value >> 4, digits.saturating_sub(1))),
                    0x1c | 0x39 => {
                        commit = char::from_u32(value)
                            .filter(|c| digits > 0 && !c.is_control())
                            .map(sunlight_ipc::pack_text_commit);
                        self.composition = None;
                    }
                    _ => {
                        if let Some(digit) =
                            lookup(BUILTINS[0].1, self.model, code, 0).and_then(|c| c.to_digit(16))
                        {
                            if digits < 6 {
                                self.composition = Some(((value << 4) | digit, digits + 1));
                            }
                        }
                    }
                }
            }
        }
        // Printable input commits separately from physical identifiers. Legacy
        // control payloads keep existing TTY/application command behavior.
        if !was_composing
            && self.composition.is_none()
            && !self.mods.ctrl
            && !alt
            && !self.mods.super_key
        {
            commit = text
                .filter(|c| !c.is_control())
                .map(sunlight_ipc::pack_text_commit);
        }
        let mut raw = sunlight_ipc::pack_key_event(
            code,
            pressed,
            self.mods.shift,
            self.mods.ctrl,
            alt,
            self.mods.super_key,
            ascii,
        );
        if extended {
            raw |= sunlight_ipc::KEY_EXTENDED;
        }
        raw |= sunlight_ipc::KEY_SEPARATE_TEXT | (event & KEY_REPEAT);
        if altgr {
            raw |= KEY_ALTGR;
        }
        // Composition command keys must not execute editing/submission defaults.
        if !side && (was_composing || self.composition.is_some()) {
            raw |= sunlight_ipc::KEY_COMPOSING;
        }
        (raw, commit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pause_does_not_emit_phantom_ctrl_or_num_lock() {
        let mut decoder = Set1Decoder::default();
        for byte in [0xe1, 0x1d, 0x45, 0xe1, 0x9d, 0xc5] {
            assert_eq!(decoder.push(byte), None);
        }
        assert_eq!(decoder.push(0x45), Some((0x45, false)));
        assert_eq!(decoder.push(0xc5), Some((0xc5, false)));
        assert_eq!(decoder.push(0xe0), None);
        assert_eq!(decoder.push(0x48), Some((0x48, true)));
        assert_eq!(decoder.push(0x48), Some((0x48, false)));
        assert_eq!(decoder.push(0xe1), None);
        assert_eq!(decoder.push(0x48), Some((0x48, false)));
    }

    #[test]
    fn lock_leds_toggle_once_per_press_and_keypad_uses_num_lock() {
        let mut keyboard = Keyboard::default();
        keyboard.process(0x45, false);
        keyboard.process(0x45, false);
        assert_eq!(keyboard.leds(), 1);
        assert_eq!(
            sunlight_ipc::unpack_text_commit(keyboard.process(0x4f, false).1.unwrap()),
            Some('1')
        );
        keyboard.process(0xc5, false);
        keyboard.process(0x45, false);
        assert_eq!(keyboard.leds(), 0);
        assert_eq!(keyboard.process(0x4f, false).1, None);
        keyboard.process(0x3a, false);
        assert_eq!(keyboard.leds(), 2);
        assert_eq!(
            sunlight_ipc::unpack_text_commit(keyboard.process(0x1e, false).1.unwrap()),
            Some('A')
        );
    }

    fn unicode(k: &mut Keyboard, digits: &[u8]) -> Option<char> {
        k.process(0x1d, false);
        k.process(0x2a, false);
        k.process(0x16, false);
        k.process(0x96, false);
        let shift_up = k.process(0xaa, false).0;
        let ctrl_up = k.process(0x9d, false).0;
        assert_eq!(shift_up & sunlight_ipc::KEY_COMPOSING, 0);
        assert_eq!(ctrl_up & sunlight_ipc::KEY_COMPOSING, 0);
        for &code in digits {
            assert!(k.process(code, false).1.is_none());
            k.process(code | 0x80, false);
        }
        let (raw, commit) = k.process(0x1c, false);
        assert_ne!(raw & (1 << 58), 0, "composition Enter must not submit");
        commit.and_then(sunlight_ipc::unpack_text_commit)
    }
    #[test]
    fn both_control_sides_decode_session_function_keys_and_release() {
        for extended in [false, true] {
            let mut k = Keyboard::default();
            for function in [0x3b, 0x3c] {
                k.process(0x1d, extended);
                let (key, pressed, _, ctrl, _, _, ascii) =
                    sunlight_ipc::unpack_key_event(k.process(function, false).0);
                assert_eq!(key, function);
                assert!(pressed && ctrl);
                assert_eq!(ascii, None);
                assert!(!sunlight_ipc::unpack_key_event(k.process(function | 0x80, false).0).1);
                k.process(0x9d, extended);
                assert!(!sunlight_ipc::unpack_key_event(k.process(function, false).0).3);
                k.process(function | 0x80, false);
            }
        }
    }

    #[test]
    fn native_unicode_composition_and_invalid_scalars() {
        let mut k = Keyboard::default();
        assert_eq!(unicode(&mut k, &[0x12, 0x0a]), Some('é')); // e9
        assert_eq!(unicode(&mut k, &[0x02, 0x21, 0x07, 0x03, 0x0b]), Some('😠')); // 1f620
        assert_eq!(unicode(&mut k, &[0x20, 0x09, 0x0b, 0x0b]), None); // d800
        assert_eq!(unicode(&mut k, &[0x02, 0x02, 0x0b, 0x0b, 0x0b, 0x0b]), None);
    }
    #[test]
    fn overlapping_modifier_releases_and_shift_tab() {
        let mut k = Keyboard::default();
        k.process(0x2a, false);
        k.process(0x36, false);
        k.process(0xaa, false);
        let (tab, _) = k.process(0x0f, false);
        assert!(sunlight_ipc::unpack_key_event(tab).2);
        k.process(0xb6, false);
        assert!(!sunlight_ipc::unpack_key_event(k.process(0x0f, false).0).2);
        for code in [0x1d, 0x38, 0x5b] {
            k.process(code, code == 0x5b);
            k.process(if code == 0x5b { 0x5c } else { code }, true);
            let (release, _) = k.process(code | 0x80, code == 0x5b);
            let (_, _, _, ctrl, alt, meta, _) = sunlight_ipc::unpack_key_event(release);
            assert!(match code {
                0x1d => ctrl,
                0x38 => alt,
                _ => meta,
            });
        }
    }
    #[test]
    fn shift_breaks_clear_only_the_addressed_side_in_either_order() {
        for (first, second, first_bit, second_bit) in [(0x2a, 0x36, 1, 2), (0x36, 0x2a, 2, 1)] {
            let mut keyboard = Keyboard::default();
            for (scan, held) in [
                (first, first_bit),
                (second, 3),
                (first | 0x80, second_bit),
                (0x4d, second_bit),
                (second | 0x80, 0),
                (0xcd, 0),
                (first, first_bit),
                (first, first_bit),
                (second, 3),
                (first | 0x80, second_bit),
                (0x4d, second_bit),
                (first, 3),
                (second | 0x80, first_bit),
                (first | 0x80, 0),
                (0x4d, 0),
            ] {
                let extended = scan & 0x7f == 0x4d;
                let (event, commit) = keyboard.process(scan, extended);
                let (code, pressed, shift, _, _, _, _) = sunlight_ipc::unpack_key_event(event);
                assert_eq!(
                    (code, pressed, shift),
                    (scan & 0x7f, scan < 0x80, held != 0)
                );
                assert_eq!(keyboard.mods.sides & 3, held, "scan={scan:02x}");
                assert_eq!(commit, None);
            }
        }
    }

    #[test]
    fn composition_cancel_and_backspace_are_private() {
        let mut k = Keyboard::default();
        k.process(0x1d, false);
        k.process(0x2a, false);
        k.process(0x16, false);
        k.process(0x9d, false);
        k.process(0xaa, false);
        assert!(k.process(0x12, false).1.is_none());
        assert!(k.process(0x0e, false).1.is_none());
        let (escape, commit) = k.process(0x01, false);
        assert!(commit.is_none());
        assert_ne!(escape & (1 << 58), 0);
        assert_eq!(
            k.process(0x1e, false)
                .1
                .and_then(sunlight_ipc::unpack_text_commit),
            Some('a')
        );
    }
}

#[cfg(test)]
mod qualification;
