//! Run with cargo run -p sunlight-ui --target x86_64-unknown-linux-gnu --example two_editors
use sunlight_ui::{widgets::EditorDocument, Canvas, Event, Rect, Theme};

fn main() {
    let mut left = EditorDocument::new("source");
    let mut right = EditorDocument::new("preview");
    let a = Rect::new(0, 0, 240, 160);
    let b = Rect::new(240, 0, 240, 160);
    let mut pixels = vec![0; 480 * 160];
    let mut canvas = Canvas::new(&mut pixels, 480, 480, 160);
    let theme = Theme::sunlight_light();
    for event in [
        Event::click(40, 5),
        Event::Key('A'),
        Event::click(247, 5),
        Event::Key('B'),
    ] {
        left.widget(a).with_gutter_width(32).update(event);
        right.widget(b).update(event);
    }
    left.widget(a)
        .with_gutter_width(32)
        .draw(&mut canvas, &theme);
    right.widget(b).draw(&mut canvas, &theme);
    assert_eq!(left.encoded(), "Asource");
    assert_eq!(right.encoded(), "Bpreview");
    assert!(left.step(false));
    assert_eq!(left.encoded(), "source");
    assert_eq!(right.encoded(), "Bpreview");
}
