use super::*;
use sunlight_ui::widgets::EditorDocument;

pub(super) struct Document {
    pub language: Option<Language>,
    pub syntax: SyntaxProvider,
    pub editor: EditorDocument,
    pub backing_path: Option<PathBuf>,
    pub user_path: Option<PathBuf>,
    pub is_temporary: bool,
    name: String,
}

impl Document {
    pub fn new(number: usize) -> Self {
        Self {
            language: None,
            syntax: SyntaxProvider::default(),
            editor: EditorDocument::default(),
            backing_path: None,
            user_path: None,
            is_temporary: true,
            name: if number == 1 {
                UNTITLED_DISPLAY.into()
            } else {
                alloc::format!("Untitled {number}")
            },
        }
    }

    pub fn detected(&self) -> Language {
        self.language.unwrap_or_else(|| {
            Language::detect(self.label(), self.editor.buffer().line(0).unwrap_or(""))
        })
    }

    pub fn label(&self) -> &str {
        self.user_path
            .as_ref()
            .map(PathBuf::file_name)
            .unwrap_or(&self.name)
    }

    pub fn load(&mut self, text: &str, path: PathBuf, read_only: bool) {
        self.editor.load_text(text);
        self.editor.read_only = read_only;
        self.backing_path = Some(path);
        self.user_path = Some(path);
        self.is_temporary = false;
        self.restore_language();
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
        self.status_center.clear();
        self.startup_error.clear();
        self.refresh_status_bars();
        self.caret_visible = true;
    }

    pub(super) fn select(&mut self, index: usize) {
        if index == self.active || index >= self.count() {
            return;
        }
        self.doc.editor.selection.close_context_menu();
        self.doc.editor.selection.drag_anchor = None;
        self.doc.editor.selection.drag_active = false;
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
