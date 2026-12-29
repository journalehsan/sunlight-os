extern crate std;

use super::*;
use sunlight_ipc::unpack_text_commit;

fn tap(k: &mut Keyboard, code: u8) -> Option<char> {
    let (_, commit) = k.process(code, false);
    assert!(k.process(code | 128, false).1.is_none());
    commit.and_then(unpack_text_commit)
}

#[test]
fn xkb_reference_positions() {
    // xkeyboard-config 2.49 symbols, independent of the generated offsets.
    let mut k = Keyboard::default();
    for &(id, key, character) in &[
        ("us", 0x10, 'q'),
        ("gb", 0x2b, '#'),
        ("de", 0x15, 'z'),
        ("fr", 0x10, 'a'),
        ("ir", 0x1e, 'ش'),
        ("ara", 0x10, 'ض'),
        ("ru", 0x10, 'й'),
        ("dvorak", 0x10, '\''),
        ("colemak", 0x12, 'f'),
    ] {
        if id != "us" {
            assert!(k.add_layout(id));
        }
        assert!(k.select(id));
        assert_eq!(tap(&mut k, key), Some(character), "{id}");
    }
    k.select("ir");
    assert_eq!(tap(&mut k, 2), Some('۱'));
    k.process(0x2a, false);
    assert_eq!(tap(&mut k, 0x39), Some('\u{200c}'));
    k.select("gb");
    assert_eq!(tap(&mut k, 4), Some('£'));
    k.process(0xaa, false);
    k.select("de");
    k.process(0x38, true);
    let (word, commit) = k.process(0x10, false);
    assert_ne!(word & KEY_ALTGR, 0);
    assert!(!sunlight_ipc::unpack_key_event(word).4);
    assert_eq!(commit.and_then(unpack_text_commit), Some('@'));
    assert_eq!(tap(&mut k, 0x12), Some('€'));
    k.process(0xb8, true);
    k.select("ru");
    tap(&mut k, 0x3a);
    assert_eq!(tap(&mut k, 0x10), Some('Й'));
    k.process(0x36, false);
    assert_eq!(tap(&mut k, 0x10), Some('й'));
}

#[test]
fn geometry_and_navigation_preserve_identity() {
    for model in layout::MODELS {
        let mut k = Keyboard {
            model,
            ..Keyboard::default()
        };
        assert_eq!(tap(&mut k, 0x1e), Some('a'));
        for code in [0x56, 0x73, 0x7d, 0x79, 0x7b, 0x3b, 0x58] {
            let word = k.physical(code, false);
            assert_eq!(word as u8, code);
            assert_eq!(word & KEY_EXTENDED, 0);
        }
        let arrow = k.physical(0x48, true);
        assert_ne!(arrow & KEY_EXTENDED, 0);
        assert_eq!(k.process(0x48, true).1, None);
        assert_eq!(
            model.position(0x56).is_some(),
            matches!(model, Model::Generic | Model::Iso)
        );
        assert_eq!(
            model.position(0x73).is_some(),
            matches!(model, Model::Generic | Model::Jis)
        );
    }
}

#[test]
fn isolated_seats_repeat_switch_and_retirement() {
    let mut source = Keyboard::default();
    let mut a = Keyboard::default();
    let mut b = Keyboard::default();
    a.add_layout("gb");
    b.add_layout("gb");
    for (scan, ext) in [(0x38, false), (0x2a, false), (0xaa, false), (0xb8, false)] {
        let raw = source.physical(scan, ext);
        a.route(raw, true);
        b.route(raw, false);
    }
    assert_eq!((a.active(), b.active()), ("gb", "us"));
    let first = source.physical(0x1e, false);
    let repeat = source.physical(0x1e, false);
    assert_ne!(repeat & KEY_REPEAT, 0);
    assert!(a.route(first, true).unwrap().1.is_some());
    assert!(a.route(repeat, true).unwrap().1.is_some());
    assert_eq!(b.route(repeat, true), None);
    a.repeat_interval_ms = 75;
    assert!(a.route_at(repeat, true, 100).is_some());
    assert!(a.route_at(repeat, true, 140).is_none());
    assert!(a.route_at(repeat, true, 175).is_some());
    a.repeat_interval_ms = 0;
    a.repeat_enabled = false;
    assert_eq!(a.route(repeat, true), None);
    a.repeat_enabled = true;
    a.reset_focus();
    assert_eq!(a.route(repeat, true), None);
    for scan in [0x1d, 0x2a, 0x16, 0xaa, 0x9d, 0x05, 0x02] {
        a.process(scan, false);
    }
    a.route(sunlight_ipc::KEY_DEVICE_RESET | KEY_PHYSICAL, true);
    assert_eq!(tap(&mut a, 0x1c), None);
}

fn routed_physical(k: &mut Keyboard, scan: u8, extended: bool) {
    let event = k.physical(scan, extended);
    k.route(event, true);
}

#[test]
fn shortcut_is_single_edge_ignores_alt_shift_tab_and_altgr() {
    let mut k = Keyboard::default();
    assert!(k.add_layout("gb"));
    for scan in [0x38, 0x2a] {
        routed_physical(&mut k, scan, false);
    }
    routed_physical(&mut k, 0x0f, false); // Alt+Shift+Tab consumes the chord.
    routed_physical(&mut k, 0xaa, false);
    routed_physical(&mut k, 0x8f, false);
    routed_physical(&mut k, 0xb8, false);
    assert_eq!(k.active(), "us");
    // Right Alt is AltGr and cannot arm the language shortcut.
    routed_physical(&mut k, 0x38, true);
    routed_physical(&mut k, 0x2a, false);
    routed_physical(&mut k, 0xaa, false);
    routed_physical(&mut k, 0xb8, true);
    assert_eq!(k.active(), "us");
    // Left Alt+Shift with no intervening key switches once on release.
    for scan in [0x38, 0x2a, 0xaa, 0xb8] {
        routed_physical(&mut k, scan, false);
    }
    assert_eq!(k.active(), "gb");
    assert_eq!(k.default_index(), 0);
    k.set_shortcut(SwitchShortcut::SuperSpace);
    for scan in [0x5b, 0x39, 0xb9, 0xdb] {
        routed_physical(&mut k, scan, scan == 0x5b || scan == 0xdb);
    }
    assert_eq!(k.active(), "us");
}

#[test]
fn layout_order_remove_and_round_trip_preferences() {
    let mut k = Keyboard::default();
    assert!(k.add_layout("de"));
    assert!(!k.add_layout("de"));
    assert!(k.add_layout("fr"));
    assert!(k.move_layout(2, -1));
    assert_eq!(
        k.layouts().collect::<std::vec::Vec<_>>(),
        ["us", "fr", "de"]
    );
    assert!(k.set_default(1));
    k.set_shortcut(SwitchShortcut::SuperSpace);
    k.model = Model::Jis;
    k.repeat_interval_ms = 61;
    let bytes = k.preferences();
    let mut restored = Keyboard::default();
    assert!(restored.configure(&bytes));
    assert_eq!(restored.default_index(), 1);
    assert_eq!(
        restored.layouts().collect::<std::vec::Vec<_>>(),
        ["us", "fr", "de"]
    );
    assert_eq!(restored.active(), "fr");
    assert_eq!(restored.model, Model::Jis);
    assert_eq!(restored.shortcut(), SwitchShortcut::SuperSpace);
    assert_eq!(restored.repeat_interval_ms, 61);
    assert_eq!(restored.indicator()[..2], *b"FR");
    assert!(restored.remove_layout(0));
    assert!(restored.remove_layout(0));
    assert!(!restored.remove_layout(0));
}

#[test]
fn validation_is_atomic() {
    let mut k = Keyboard::default();
    for (_, map) in BUILTINS {
        assert!(layout::validate(&map[..]).is_some());
    }
    assert!(k.install(BUILTINS[4].1));
    assert!(k.select("custom"));
    assert!(!k.select("../us"));
    assert!(!k.install(&[0; 7]));
    for (index, value) in [(0, 0), (4, 2), (5, 13), (6, 0xd8), (7, 0x11)] {
        let mut bytes = *BUILTINS[0].1;
        bytes[index] = value;
        assert!(!k.install(&bytes));
    }
    assert!(!k.configure(&[1, 4, 0, 1, 0, 0]));
    assert!(!k.configure(&[1, 1, 99, 1, 0, 0]));
    assert!(!k.configure(&[1, 1, 0, 2, 0, 0]));
    assert_eq!(k.active(), "custom");
    assert_eq!(tap(&mut k, 0x1e), Some('ش'));
    assert!(k.configure(&[1, 2, 2, 0, 50, 0]));
    assert_eq!(k.model, Model::Iso);
    let prefs = k.preferences();
    assert_eq!(&prefs[..8], &[2, 2, 1, 0, 0, 0, 50, 0]);
    assert_eq!(prefs[8], 2);
}

#[test]
#[ignore = "hosted timing sample"]
fn measure_translation() {
    use std::{hint::black_box, time::Instant};
    let mut k = Keyboard::default();
    for (id, _) in BUILTINS.iter().skip(1) {
        k.add_layout(id);
    }
    k.select("ir");
    let source = Keyboard::default().physical(0x1e, false);
    let start = Instant::now();
    for _ in 0..1_000_000 {
        black_box(k.route(black_box(source), true));
        black_box(k.route(black_box(KEY_PHYSICAL | 0x1e), true));
    }
    let elapsed = start.elapsed();
    let start = Instant::now();
    for i in 0..1_000_000 {
        black_box(k.select(black_box(BUILTINS[i % 9].0)));
    }
    std::println!(
        "make+break {:?}, select {:?}, keyboard {} bytes",
        elapsed,
        start.elapsed(),
        core::mem::size_of::<Keyboard>()
    );
}

#[test]
fn shortcuts_keep_plain_space_and_alt_edges() {
    let mut source = Keyboard::default();
    let mut seat = Keyboard::default();
    seat.add_layout("ir");
    for scan in [0x38, 0x0f, 0x8f, 0xb8] {
        assert!(seat.route(source.physical(scan, false), true).is_some());
    }
    seat.set_shortcut(SwitchShortcut::SuperSpace);
    let (raw, _) = seat.route(source.physical(0x39, false), true).unwrap();
    assert_eq!(sunlight_ipc::unpack_key_event(raw).6, Some(b' '));
    seat.route(source.physical(0xb9, false), true);
    seat.route(source.physical(0x5b, true), true);
    assert!(seat.route(source.physical(0x39, false), true).is_none());
    assert!(seat.route(source.physical(0xb9, false), true).is_none());
    assert_eq!(seat.active(), "ir");
}
