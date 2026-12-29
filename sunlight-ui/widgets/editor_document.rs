//! Owned, portable plain text editing session. Positions are zero-based
//! Unicode scalar columns, ranges are half-open. Persistence belongs to the host.
use super::{TextBuffer, TextEditor, TextEditorState, TextPosition, TextRange};
use crate::{Color, Rect};
use alloc::{collections::BTreeSet, string::String, vec::Vec};
use core::sync::atomic::{AtomicU64, Ordering};

// A late result must not match another tab or a replacement at the same address.
fn next_revision() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Most recent transition. Resynchronize if previous differs from your snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorChange {
    pub previous: u64,
    pub revision: u64,
    pub replaced: TextRange,
    pub inserted: TextRange,
}

/// Styling is projected through the same visual layout as selection.
#[derive(Clone, Copy)]
pub enum DecorationStyle {
    Foreground(Color),
    Background(Color),
    Diagnostic(Color),
    Search { current: bool },
    Gutter(Color),
}
#[derive(Clone, Copy)]
pub struct Decoration {
    pub range: TextRange,
    pub style: DecorationStyle,
}

/// Owned provider result. Build on a worker and move to the UI thread.
/// Prefix maxima preserve overlapping multiline spans during viewport lookup.
pub struct DecorationLayer {
    revision: u64,
    items: Vec<Decoration>,
    ends: Vec<usize>,
}
impl DecorationLayer {
    pub fn new(revision: u64, mut items: Vec<Decoration>) -> Self {
        items.sort_by_key(|d| d.range.start);
        let mut last = 0;
        let ends = items
            .iter()
            .map(|d| {
                last = last.max(d.range.end.line);
                last
            })
            .collect();
        Self {
            revision,
            items,
            ends,
        }
    }
    pub(super) fn visible(&self, first: usize, limit: usize) -> impl Iterator<Item = &Decoration> {
        let start = self.ends.partition_point(|&line| line < first);
        self.items[start..]
            .iter()
            .take_while(move |d| d.range.start.line < limit)
            .filter(move |d| d.range.end.line >= first)
    }
}

type Position = (TextPosition, Option<TextPosition>);
struct Edit {
    old: TextRange,
    new: TextRange,
    removed: String,
    inserted: String,
    before: Position,
    after: Position,
}

// Exact content equality even when edits manually restore the save point.
// Only a change in line count can invalidate the suffix alignment.
#[derive(Default)]
struct SavePoint {
    text: String,
    starts: Vec<usize>,
    changed: BTreeSet<usize>,
}

impl SavePoint {
    fn capture(buffer: &TextBuffer) -> Self {
        let mut offset = 0;
        let starts = buffer
            .lines()
            .iter()
            .map(|line| {
                let start = offset;
                offset += line.len() + 1;
                start
            })
            .collect();
        Self {
            text: buffer.to_utf8_string(),
            starts,
            changed: BTreeSet::new(),
        }
    }
    fn update(&mut self, buffer: &TextBuffer, old: TextRange, new: TextRange) -> bool {
        if buffer.line_count() != self.starts.len() {
            return true;
        }
        let rows = if old.end.line != new.end.line {
            self.changed.clear();
            0..buffer.line_count()
        } else {
            new.start.line..new.end.line + 1
        };
        for row in rows {
            let end = self.starts.get(row + 1).map_or(self.text.len(), |i| i - 1);
            if buffer.lines()[row] == self.text[self.starts[row]..end] {
                self.changed.remove(&row);
            } else {
                self.changed.insert(row);
            }
        }
        !self.changed.is_empty()
    }
}

pub(super) struct History {
    revision: u64,
    change: Option<EditorChange>,
    saved: SavePoint,
    dirty: bool,
    undo: Vec<Edit>,
    redo: Vec<Edit>,
    pub layers: Vec<(u32, DecorationLayer)>,
}

/// One independent buffer, selection, viewport, save point and undo chain.
pub struct EditorDocument {
    buffer: TextBuffer,
    history: History,
    /// Focus, anchor, scroll_line (rows) and scroll_x (pixels).
    pub selection: TextEditorState,
    /// Blocks commands, input, edits and history traversal. Host load remains available.
    pub read_only: bool,
    crlf: bool,
    saved_crlf: bool,
}

impl Default for EditorDocument {
    fn default() -> Self {
        Self::new("")
    }
}

impl EditorDocument {
    /// Load UTF-8, detecting uniform CRLF. Mixed separators become LF.
    pub fn new(text: &str) -> Self {
        let buffer = TextBuffer::from_utf8(text);
        let saved = SavePoint::capture(&buffer);
        let crlf = text.contains("\r\n")
            && text
                .split_inclusive('\n')
                .all(|line| !line.ends_with('\n') || line.ends_with("\r\n"));
        Self {
            buffer,
            selection: TextEditorState::new(),
            read_only: false,
            crlf,
            saved_crlf: crlf,
            history: History {
                revision: next_revision(),
                change: None,
                saved,
                dirty: false,
                undo: Vec::new(),
                redo: Vec::new(),
                layers: Vec::new(),
            },
        }
    }
    /// Reset history, selection and viewport. Preserve access mode.
    pub fn load_text(&mut self, text: &str) {
        let old = self.buffer.select_all_range();
        let previous = self.revision();
        *self = Self {
            read_only: self.read_only,
            ..Self::new(text)
        };
        self.history.change = Some(EditorChange {
            previous,
            revision: self.revision(),
            replaced: old,
            inserted: self.buffer.select_all_range(),
        });
    }
    /// Borrow lines, scalar cursor and search helpers without serializing.
    pub fn buffer(&self) -> &TextBuffer {
        &self.buffer
    }
    pub fn revision(&self) -> u64 {
        self.history.revision
    }
    /// Poll after a command or event, including undo/redo and load.
    pub fn last_change(&self) -> Option<EditorChange> {
        self.history.change
    }
    pub fn crlf(&self) -> bool {
        self.crlf
    }
    /// Output policy only. Normalized text revisions remain valid.
    pub fn set_crlf(&mut self, value: bool) {
        self.crlf = value;
    }
    pub fn encoded(&self) -> String {
        self.buffer
            .lines()
            .join(if self.crlf { "\r\n" } else { "\n" })
    }
    pub fn dirty(&self) -> bool {
        self.history.dirty || self.crlf != self.saved_crlf
    }
    pub fn mark_saved(&mut self) {
        self.history.saved = SavePoint::capture(&self.buffer);
        self.history.dirty = false;
        self.saved_crlf = self.crlf;
        self.buffer.mark_saved();
    }
    pub fn set_cursor(&mut self, pos: TextPosition) {
        self.selection.clear_selection();
        self.selection.preferred_col = None;
        self.buffer.set_cursor(pos);
    }
    pub fn select_range(&mut self, anchor: TextPosition, caret: TextPosition) {
        self.set_cursor(caret);
        self.selection.anchor = Some(self.buffer.clamp_position(anchor));
    }
    pub fn selection_range(&self) -> Option<TextRange> {
        self.selection.selection_range(&self.buffer)
    }
    /// Replace a clamped, normalized range as one undo unit. Empty range inserts.
    pub fn edit(&mut self, range: TextRange, text: &str) -> bool {
        !self.read_only
            && self
                .history
                .edit(&mut self.buffer, &mut self.selection, range, text)
    }
    pub fn can_step(&self, redo: bool) -> bool {
        !self.read_only && self.history.can_step(redo)
    }
    /// False selects undo, true selects redo.
    pub fn step(&mut self, redo: bool) -> bool {
        !self.read_only
            && self
                .history
                .step(&mut self.buffer, &mut self.selection, redo)
    }
    /// Borrow the session for immediate-mode input, viewport reveal or painting.
    pub fn widget(&mut self, rect: Rect) -> TextEditor<'_> {
        let mut widget = TextEditor::new(rect, &mut self.buffer, &mut self.selection)
            .with_editable(!self.read_only);
        widget.history = Some(&mut self.history);
        widget
    }
    /// Synchronous convenience for small layers.
    pub fn set_layer(&mut self, revision: u64, id: u32, items: Vec<Decoration>) -> bool {
        revision == self.revision() && self.install_layer(id, DecorationLayer::new(revision, items))
    }
    /// Install a completed layer without sorting or waiting for the producer.
    /// Higher IDs paint later. Empty results remove the layer.
    pub fn install_layer(&mut self, id: u32, layer: DecorationLayer) -> bool {
        if layer.revision != self.revision() {
            return false;
        }
        let layers = &mut self.history.layers;
        let i = layers.partition_point(|(key, _)| *key < id);
        if layers.get(i).is_some_and(|(key, _)| *key == id) {
            layers.remove(i);
        }
        if !layer.items.is_empty() {
            layers.insert(i, (id, layer));
        }
        true
    }
}

impl History {
    fn notify(&mut self, buffer: &mut TextBuffer, replaced: TextRange, inserted: TextRange) {
        let previous = self.revision;
        self.revision = next_revision();
        self.change = Some(EditorChange {
            previous,
            revision: self.revision,
            replaced,
            inserted,
        });
        self.layers.clear();
        self.dirty = self.saved.update(buffer, replaced, inserted);
        if !self.dirty {
            buffer.mark_saved();
        }
    }
    pub fn edit(
        &mut self,
        b: &mut TextBuffer,
        s: &mut TextEditorState,
        range: TextRange,
        text: &str,
    ) -> bool {
        let old = b.normalized_range(range.start, range.end);
        let before = (b.cursor(), s.anchor);
        let removed = b.extract_range(old.start, old.end);
        let inserted = text.replace(['\r', '\u{8}'], "");
        if removed == inserted {
            return false;
        }
        b.restore_range(old, &inserted);
        s.clear_selection();
        s.preferred_col = None;
        let new = TextRange {
            start: old.start,
            end: b.cursor(),
        };
        self.notify(b, old, new);
        self.redo.clear();
        self.undo.push(Edit {
            old,
            new,
            removed,
            inserted,
            before,
            after: (b.cursor(), None),
        });
        let mut bytes = 0;
        let keep = self
            .undo
            .iter()
            .rev()
            .take(128)
            .take_while(|e| {
                bytes += e.removed.capacity() + e.inserted.capacity();
                bytes <= 2 * 1024 * 1024
            })
            .count();
        self.undo.drain(..self.undo.len() - keep);
        true
    }
    pub fn can_step(&self, redo: bool) -> bool {
        !(if redo { &self.redo } else { &self.undo }).is_empty()
    }
    pub fn step(&mut self, b: &mut TextBuffer, s: &mut TextEditorState, redo: bool) -> bool {
        let Some(mut edit) = (if redo { &mut self.redo } else { &mut self.undo }).pop() else {
            return false;
        };
        let here = (b.cursor(), s.anchor);
        let (old, new, inserted, pos) = if redo {
            edit.before = here;
            (edit.old, edit.new, &edit.inserted, edit.after)
        } else {
            edit.after = here;
            (edit.new, edit.old, &edit.removed, edit.before)
        };
        b.restore_range(old, inserted);
        b.set_cursor(pos.0);
        s.clear_selection();
        s.anchor = pos.1;
        s.preferred_col = None;
        self.notify(b, old, new);
        (if redo { &mut self.undo } else { &mut self.redo }).push(edit);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{widgets::TextCommand, Canvas, Event, Theme};
    use alloc::vec;
    const RECT: Rect = Rect::new(0, 0, 160, 64);
    fn p(line: usize, col: usize) -> TextPosition {
        TextPosition { line, col }
    }
    fn range(start: usize, end: usize) -> TextRange {
        TextRange {
            start: p(0, start),
            end: p(0, end),
        }
    }

    #[test]
    fn scalar_byte_and_grapheme_units_are_distinct() {
        let mut d = EditorDocument::new("a\u{301}🌞 سلام\r\nnext");
        assert_eq!(d.buffer().byte_in_line(p(0, 3)), Some(7));
        assert_eq!(d.buffer().position_at_byte(0, 7), Some(p(0, 3)));
        assert_eq!(d.buffer().position_at_byte(0, 5), None);
        assert!(!d.buffer().is_grapheme_boundary(p(0, 1)));
        assert!(d.buffer().is_grapheme_boundary(p(0, 2)));
        d.select_range(p(1, 1), p(0, 2));
        let before = d.revision();
        let selection = d.selection_range().unwrap();
        assert!(d.edit(selection, "درود\r\nabc"));
        assert_eq!(d.encoded(), "a\u{301}درود\r\nabcext");
        let change = d.last_change().unwrap();
        assert_eq!(change.previous, before);
        assert_eq!(change.inserted.end, p(1, 3));
        assert_eq!(change.replaced, selection);
        assert!(d.step(false));
        assert_eq!(d.selection_range(), Some(selection));
        assert_eq!(d.buffer().cursor(), p(0, 2));
        assert!(!d.dirty());
        assert!(d.step(true));
        d.mark_saved();
        d.set_crlf(false);
        assert!(d.dirty());
        assert_eq!(d.encoded(), "a\u{301}درود\nabcext");
    }

    #[test]
    fn focus_history_access_and_replacement_are_local() {
        for _ in 0..256 {
            let mut d = EditorDocument::new("abc");
            let mut other = EditorDocument::new("abc");
            d.selection.focused = true;
            assert!(d.widget(RECT).update(Event::Key('x')).changed);
            assert!(!other.widget(RECT).update(Event::Key('x')).changed);
            let revision = d.revision();
            d.read_only = true;
            assert!(!d.edit(range(0, 1), ""));
            assert!(
                !d.widget(RECT)
                    .with_editable(true)
                    .update(Event::Key('y'))
                    .changed
            );
            for command in [
                TextCommand::Delete,
                TextCommand::Cut,
                TextCommand::Paste,
                TextCommand::Undo,
            ] {
                assert!(!d.widget(RECT).command(command).changed);
            }
            assert_eq!(d.revision(), revision);
            assert_eq!(other.encoded(), "abc");
            assert!(!other.can_step(false));
            d.read_only = false;
            assert!(d.widget(RECT).command(TextCommand::Undo).changed);
            assert!(d.widget(RECT).command(TextCommand::Redo).changed);
            assert_eq!(d.encoded(), "xabc");
            d.load_text("reset");
            assert!(!d.dirty() && !d.can_step(false));
            assert_ne!(d.revision(), revision);
        }
    }

    #[test]
    fn identical_replacement_collapses_selection_without_a_revision() {
        let mut d = EditorDocument::new("x");
        d.selection.focused = true;
        d.select_range(p(0, 1), p(0, 0));
        let rev = d.revision();
        let response = d.widget(RECT).update(Event::Key('x'));
        assert!(response.selection_changed && !response.changed);
        assert_eq!(rev, d.revision());
        assert!(!d.can_step(false));
        d.widget(RECT).update(Event::Key('y'));
        assert_eq!(d.encoded(), "xy");
    }

    #[test]
    fn bounded_history_and_manual_save_point_restoration() {
        let mut d = EditorDocument::default();
        for _ in 0..140 {
            assert!(d.edit(range(0, 0), "x"));
        }
        for _ in 0..128 {
            assert!(d.step(false));
        }
        assert!(!d.step(false));
        d.mark_saved();
        assert!(d.edit(range(0, 0), "a\nb"));
        assert!(!d.can_step(true));
        assert!(d.edit(
            TextRange {
                start: p(0, 0),
                end: p(1, 1)
            },
            ""
        ));
        assert!(!d.dirty());
        assert!(d.edit(range(0, 0), &"x".repeat(2 * 1024 * 1024 + 1)));
        assert!(!d.can_step(false));
    }

    #[test]
    fn layers_follow_revision_theme_and_viewport() {
        fn paint(d: &mut EditorDocument, theme: Theme) -> Vec<u32> {
            let mut pixels = vec![0; 160 * 64];
            d.widget(RECT)
                .with_gutter_width(32)
                .draw(&mut Canvas::new(&mut pixels, 160, 160, 64), &theme);
            pixels
        }
        let mut d = EditorDocument::new(&"word\n".repeat(100));
        let revision = d.revision();
        let dark = paint(&mut d, Theme::sunlight_dark());
        let mark = |style| Decoration {
            range: range(0, 3),
            style,
        };
        let red = Color::rgb(255, 0, 0);
        assert!(d.set_layer(
            revision,
            2,
            vec![mark(DecorationStyle::Search { current: true })]
        ));
        let search = paint(&mut d, Theme::sunlight_dark());
        assert_ne!(dark, search);
        assert!(d.set_layer(
            revision,
            1,
            vec![
                mark(DecorationStyle::Gutter(red)),
                mark(DecorationStyle::Diagnostic(red)),
                mark(DecorationStyle::Foreground(red))
            ]
        ));
        let both = paint(&mut d, Theme::sunlight_dark());
        assert_ne!(search, both);
        assert_eq!(both[0], red.0);
        assert_ne!(both, paint(&mut d, Theme::sunlight_light()));
        d.widget(RECT).scroll_to(999, 10);
        assert!(d.selection.scroll_line > 90 && d.selection.scroll_x == 10);
        assert_ne!(paint(&mut d, Theme::sunlight_dark())[0], red.0);
        assert!(d.edit(range(0, 1), "w!"));
        assert!(d.history.layers.is_empty());
        assert!(d.step(false));
        assert!(!d.set_layer(revision, 1, vec![]));
        assert!(!EditorDocument::default().set_layer(d.revision(), 1, vec![]));
    }

    #[test]
    fn worker_result_keeps_overlaps_and_rejects_late_delivery() {
        let mut d = EditorDocument::new(&"word\n".repeat(90));
        let rev = d.revision();
        let worker = std::thread::spawn(move || {
            DecorationLayer::new(
                rev,
                [(8, 9), (0, 70), (55, 56), (80, 81)]
                    .map(|(a, b)| Decoration {
                        range: TextRange {
                            start: p(a, 0),
                            end: p(b, 1),
                        },
                        style: DecorationStyle::Search { current: false },
                    })
                    .into(),
            )
        });
        d.edit(range(0, 0), "x");
        let layer = worker.join().unwrap();
        assert_eq!(layer.visible(50, 60).count(), 2);
        assert!(!d.install_layer(0, layer));
    }
    #[cfg(all(feature = "wayland", target_os = "linux"))]
    #[test]
    #[ignore = "requires a disposable compositor and wl-clipboard"]
    fn isolated_clipboard() {
        assert_eq!(std::env::var("WAYLAND_DISPLAY").unwrap(), "sunedit-test");
        let mut a = EditorDocument::new("سلام abc");
        let mut b = EditorDocument::default();
        a.widget(RECT).command(TextCommand::SelectAll);
        assert!(a.widget(RECT).command(TextCommand::Cut).changed);
        assert!(b.widget(RECT).command(TextCommand::Paste).changed);
        assert_eq!(b.encoded(), "سلام abc");
        assert!(a.step(false));
        a.read_only = true;
        assert!(a
            .widget(RECT)
            .command(TextCommand::Copy)
            .clipboard_error
            .is_none());
        assert_eq!(crate::clipboard::get_text().unwrap(), b.encoded());
        assert!(b.step(false));
        assert_eq!(b.encoded(), "");
    }
}
