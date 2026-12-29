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
    pub layers: Vec<(u32, Vec<Decoration>)>,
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
    /// Install a completed layer on the UI thread, in ascending layer order.
    /// Sort by start position off-thread. Empty results remove the layer.
    pub fn set_layer(&mut self, revision: u64, id: u32, items: Vec<Decoration>) -> bool {
        if revision != self.revision() || !items.is_sorted_by_key(|d| d.range.start) {
            return false;
        }
        let layers = &mut self.history.layers;
        let i = layers.partition_point(|(key, _)| *key < id);
        if layers.get(i).is_some_and(|(key, _)| *key == id) {
            layers.remove(i);
        }
        if !items.is_empty() {
            layers.insert(i, (id, items));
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
