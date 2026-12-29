use super::*;
use sunlight_edit::text_buffer::TextPosition;

struct Snapshot {
    text: String,
    cursor: TextPosition,
    anchor: Option<TextPosition>,
}

impl Snapshot {
    fn capture(buffer: &TextBuffer, selection: &TextEditorState) -> Self {
        Self {
            text: buffer.to_utf8_string(),
            cursor: buffer.cursor(),
            anchor: selection.anchor,
        }
    }
}

pub(super) struct Document {
    pub buffer: TextBuffer,
    pub backing_path: Option<PathBuf>,
    pub user_path: Option<PathBuf>,
    pub is_temporary: bool,
    pub selection: TextEditorState,
    pub scroll_line: usize,
    pub read_only: bool,
    pub crlf: bool,
    pub dirty: bool,
    saved: String,
    current: Snapshot,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    name: String,
}

impl Document {
    pub fn new(number: usize) -> Self {
        let buffer = TextBuffer::new();
        let selection = TextEditorState::new();
        Self {
            current: Snapshot::capture(&buffer, &selection),
            buffer,
            selection,
            backing_path: None,
            user_path: None,
            is_temporary: true,
            scroll_line: 0,
            read_only: false,
            crlf: false,
            dirty: false,
            saved: String::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            name: if number == 1 {
                UNTITLED_DISPLAY.into()
            } else {
                alloc::format!("Untitled {number}")
            },
        }
    }

    pub fn label(&self) -> &str {
        self.user_path
            .as_ref()
            .map(PathBuf::file_name)
            .unwrap_or(&self.name)
    }

    pub fn load(&mut self, text: &str, path: PathBuf, read_only: bool) {
        self.buffer = TextBuffer::from_utf8(text);
        self.crlf = text.contains("\r\n")
            && text
                .split_inclusive('\n')
                .all(|line| !line.ends_with('\n') || line.ends_with("\r\n"));
        self.current = Snapshot::capture(&self.buffer, &self.selection);
        self.backing_path = Some(path);
        self.user_path = Some(path);
        self.is_temporary = false;
        self.read_only = read_only;
        self.mark_saved();
    }

    pub fn encoded(&self) -> String {
        if self.crlf {
            self.buffer.lines().join("\r\n")
        } else {
            self.buffer.to_utf8_string()
        }
    }

    pub fn mark_saved(&mut self) {
        self.buffer.mark_saved();
        self.saved.clone_from(&self.current.text);
        self.dirty = false;
    }

    pub fn remember_position(&mut self) {
        self.current.cursor = self.buffer.cursor();
        self.current.anchor = self.selection.anchor;
    }

    pub fn record(&mut self) {
        let next = Snapshot::capture(&self.buffer, &self.selection);
        if next.text == self.current.text {
            return;
        }
        self.redo.clear();
        self.dirty = next.text != self.saved;
        self.undo.push(core::mem::replace(&mut self.current, next));
        // Bound both tiny edits and large pastes. Redo moves the same entries.
        let mut bytes = 0;
        let keep = self
            .undo
            .iter()
            .rev()
            .take(128)
            .take_while(|s| {
                bytes += s.text.capacity();
                bytes <= 2 * 1024 * 1024
            })
            .count();
        self.undo.drain(..self.undo.len() - keep);
    }

    pub fn can_step(&self, redo: bool) -> bool {
        !self.read_only && !(if redo { &self.redo } else { &self.undo }).is_empty()
    }

    pub fn step(&mut self, redo: bool) -> bool {
        if !self.can_step(redo) {
            return false;
        }
        self.remember_position();
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        to.push(core::mem::replace(&mut self.current, from.pop().unwrap()));
        self.buffer = TextBuffer::from_utf8(&self.current.text);
        self.buffer.set_cursor(self.current.cursor);
        self.selection.clear_selection();
        self.selection.anchor = self.current.anchor;
        self.dirty = self.current.text != self.saved;
        true
    }
}

impl EditApp<'_> {
    pub(super) fn count(&self) -> usize {
        self.others.len() + 1
    }
    pub(super) fn at(&self, index: usize) -> &Document {
        if index == self.active {
            &self.doc
        } else {
            &self.others[index - usize::from(index > self.active)]
        }
    }

    pub(super) fn switched(&mut self) {
        self.close_menu();
        self.hide_find();
        self.find = FindState::new(self.find.font);
        self.document_revision = self.document_revision.wrapping_add(1);
        self.status_center.clear();
        self.startup_error.clear();
        self.refresh_status_bars();
        self.caret_visible = true;
    }

    pub(super) fn select(&mut self, index: usize) {
        if index == self.active || index >= self.count() {
            return;
        }
        self.doc.selection.close_context_menu();
        self.doc.selection.drag_anchor = None;
        self.doc.selection.drag_active = false;
        let next = self.others.remove(index - usize::from(index > self.active));
        self.others.insert(
            self.active - usize::from(index < self.active),
            core::mem::replace(&mut self.doc, next),
        );
        self.active = index;
        self.switched();
    }

    pub(super) fn append(&mut self) {
        self.serial += 1;
        self.others.insert(
            self.active,
            core::mem::replace(&mut self.doc, Document::new(self.serial)),
        );
        self.active = self.others.len();
        self.switched();
    }

    pub(super) fn close_tab(&mut self, index: usize) {
        self.select(index);
        self.quitting = false;
        self.try_close();
    }

    pub(super) fn finish_close(&mut self) {
        if self.others.is_empty() {
            request_close();
            return;
        }
        self.active = self.active.min(self.others.len() - 1);
        self.doc = self.others.remove(self.active);
        self.switched();
        if self.quitting {
            self.try_close()
        }
    }
}
