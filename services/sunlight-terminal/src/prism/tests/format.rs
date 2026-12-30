use super::*;
use crate::prism::format::table;
#[test]
fn golden() {
    let rows = [("سلام.txt", 0), ("naïve.txt", 42), ("z", 1234567)]
        .map(|(name, n)| Object::item(name, false, n, 0, false));
    assert_eq!(table(&rows, 80), include_str!("golden/files.txt"));
}
#[test]
fn widths() {
    for width in [40, 80, 112] {
        let text = table(
            &[Object::item(&"界".repeat(120), false, 1, 0, false)],
            width,
        );
        assert_eq!(text.matches('…').count(), 1);
        assert!(text.lines().all(|l| sunlight_tui::width::cells(l) <= width));
        assert_eq!(
            sunlight_tui::width::cells(text.lines().nth(3).unwrap()),
            width
        );
    }
}
#[test]
fn mixed() {
    assert_eq!(
        table(
            &[
                Object::item("a", true, 0, 0, false),
                Object::item("b", false, 0, 0, false)
            ],
            40
        ),
        "\nName\n----\na\nb\n\n"
    );
}

#[test]
fn directory_and_negative_time() {
    let rows = [Object::item("/dir", true, 0, -1, false)];
    assert_eq!(
        table(&rows, 80),
        "\nName LastWriteTime\n---- -------------\ndir  1969-12-31 23:59\n\n"
    );
    for width in 0..40 {
        assert!(table(&rows, width)
            .lines()
            .all(|s| sunlight_tui::width::cells(s) <= width));
    }
}
