use super::Host;
use crate::Event;
use std::{fs::File, os::unix::fs::FileExt};
use wayland_client::{
    protocol::{wl_keyboard, wl_seat},
    Connection, Dispatch, Proxy, QueueHandle, WEnum,
};
use xkbcommon::xkb::{self, keysyms::*};

#[derive(Default)]
pub(super) struct Keyboard {
    proxy: Option<wl_keyboard::WlKeyboard>,
    state: Option<xkb::State>,
    focused: bool,
}

impl Host {
    pub(super) fn keyboard_capability(
        &mut self,
        seat: &wl_seat::WlSeat,
        handle: &QueueHandle<Self>,
        present: bool,
    ) {
        if present && self.keyboard.proxy.is_none() {
            self.keyboard.proxy = Some(seat.get_keyboard(handle, ()));
        } else if !present {
            if let Some(proxy) = self.keyboard.proxy.take() {
                if proxy.version() >= 3 {
                    proxy.release();
                }
                self.keyboard.state = None;
                if core::mem::take(&mut self.keyboard.focused) {
                    self.input(Some(Event::FocusChanged { focused: false }));
                }
            }
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for Host {
    fn event(
        host: &mut Self,
        proxy: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let keyboard = &mut host.keyboard;
        if keyboard.proxy.as_ref() != Some(proxy) {
            return;
        }
        let input = match event {
            wl_keyboard::Event::Keymap { format, fd, size } => {
                keyboard.state = None;
                if format != WEnum::Value(wl_keyboard::KeymapFormat::XkbV1) || size > 1024 * 1024 {
                    return;
                }
                let mut bytes = std::vec![0; size as usize];
                if File::from(fd).read_exact_at(&mut bytes, 0).is_ok()
                    && bytes.pop() == Some(0)
                    && !bytes.contains(&0)
                {
                    keyboard.state = std::string::String::from_utf8(bytes)
                        .ok()
                        .and_then(|source| {
                            xkb::Keymap::new_from_string(
                                &xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
                                source,
                                xkb::KEYMAP_FORMAT_TEXT_V1,
                                xkb::KEYMAP_COMPILE_NO_FLAGS,
                            )
                        })
                        .map(|keymap| xkb::State::new(&keymap));
                }
                None
            }
            wl_keyboard::Event::Enter { surface, .. } if surface == host.surface => {
                keyboard.focused = true;
                Some(Event::FocusChanged { focused: true })
            }
            wl_keyboard::Event::Leave { surface, .. } if surface == host.surface => {
                keyboard.focused = false;
                Some(Event::FocusChanged { focused: false })
            }
            wl_keyboard::Event::Modifiers {
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
                ..
            } => {
                if let Some(state) = &mut keyboard.state {
                    state.update_mask(mods_depressed, mods_latched, mods_locked, 0, 0, group);
                }
                None
            }
            wl_keyboard::Event::Key {
                key,
                state: WEnum::Value(wl_keyboard::KeyState::Pressed),
                ..
            } if keyboard.focused => keyboard
                .state
                .as_ref()
                .and_then(|state| translate(state, key)),
            _ => None,
        };
        host.input(input);
    }
}

#[allow(non_upper_case_globals)]
fn translate(state: &xkb::State, key: u32) -> Option<Event> {
    let code = xkb::Keycode::new(key.checked_add(8)?);
    let symbol = state.key_get_one_sym(code).raw();
    let modifier = |name| state.mod_name_is_active(name, xkb::STATE_MODS_EFFECTIVE);
    let shift = modifier(xkb::MOD_NAME_SHIFT);
    let ctrl = modifier(xkb::MOD_NAME_CTRL);
    let alt = modifier(xkb::MOD_NAME_ALT);
    let super_key = modifier(xkb::MOD_NAME_LOGO);
    let raw = match symbol {
        KEY_Escape => 0x01,
        KEY_Tab | KEY_ISO_Left_Tab => 0x0f,
        KEY_Return | KEY_KP_Enter if !shift && !ctrl && !alt && !super_key => {
            return Some(Event::key('\n'))
        }
        KEY_Return | KEY_KP_Enter => 0x1c,
        KEY_Home | KEY_KP_Home => 0x47,
        KEY_Left | KEY_KP_Left => 0x4b,
        KEY_Right | KEY_KP_Right => 0x4d,
        KEY_End | KEY_KP_End => 0x4f,
        KEY_Delete | KEY_KP_Delete => 0x53,
        KEY_Page_Up => 0x49,
        KEY_Page_Down => 0x51,
        KEY_Up | KEY_KP_Up => 0x48,
        KEY_Down | KEY_KP_Down => 0x50,
        KEY_Insert => 0x52,
        KEY_F1..=KEY_F10 => (symbol - KEY_F1) as u8 + 0x3b,
        KEY_F11 => 0x57,
        KEY_F12 => 0x58,
        KEY_c | KEY_C if ctrl => 0x2e,
        KEY_v | KEY_V if ctrl => 0x2f,
        KEY_x | KEY_X if ctrl => 0x2d,
        KEY_a | KEY_A if ctrl => 0x1e,
        KEY_q | KEY_Q if ctrl => 0x10,
        _ if (ctrl || alt) && !super_key => u8::try_from(key).ok()?,
        KEY_BackSpace if !alt && !super_key => return Some(Event::key('\u{8}')),
        _ if !alt && !super_key => {
            let character = char::from_u32(state.key_get_utf32(code))?;
            return (!character.is_control()).then_some(Event::key(character));
        }
        _ => return None,
    };
    Some(Event::key_press(raw, true, shift, ctrl, alt, super_key))
}
