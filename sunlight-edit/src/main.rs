#![cfg_attr(not(test), no_std)]
#![cfg_attr(not(test), no_main)]
#![cfg_attr(test, allow(dead_code, unused_imports))]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;
mod chrome;
mod preferences;
use preferences::Preferences;
use sunlight_ui::widgets::{
    editor_scheme::{EditorScheme, SCHEMES},
    syntax::{Language, SyntaxProvider, LANGUAGES},
};
mod typography;
use sunlight_ui::font::VecText;
use typography::EditorFont;
mod document;
use chrome::{label, PopupMenu, Target};
use document::Document;
use sunlight_ui::WindowAction;

use sun_font::{draw_text, draw_text_vcenter, measure_text, FontRole, TextStyle, VecFont};
use sunlight_dialogs::{
    decode_result, encode_request, DialogError, DialogMsg, DialogRequest, DialogResult,
    OpenFileRequest, SaveFileRequest,
};
use sunlight_edit::args::is_ignored_launch_arg;
#[cfg(test)]
use sunlight_edit::text_buffer::TextBuffer;
use sunlight_edit::text_buffer::TextRange;
use sunlight_ipc::{
    debug_log, ipc_call,
    launch_trace::{self, LaunchSource, LaunchTrace},
    monotonic_millis, nameserver_lookup, nameserver_lookup_timeout, process_yield, shm_alloc,
    shm_free, shm_map, CapabilityToken, IpcMsg, ProcessExit, SHM_PAGE,
};
use sunlight_libc::{self as libc, crt0};
use sunlight_ui::widgets::{TextCommand, TextEditorResponse, TextInput};
use sunlight_ui::{
    request_close, App, AxisSizing, Canvas, Color, Column, Event, LayoutBox, LayoutInvalidation,
    Point, Rect, Size, Sizing, Theme, Window, WindowConfig, WindowDecoration, WindowEvent,
};

const WIN_W: u32 = 900;
const WIN_H: u32 = 640;
const HEADER_H: u32 = 34;
const TOOLBAR_H: u32 = 38;
const STATUS_H: u32 = 28;
const GUTTER_W: u32 = 56;
const PAD: i32 = 8;
const PATH_LEN: usize = 256;
const MSG_LEN: usize = 96;
const MAX_FILE_BYTES: usize = 512 * 1024;
const MAX_ARGC: usize = 8;
const UNTITLED_DISPLAY: &str = "Untitled";
const FIND_QUERY_MAX: usize = 128;
const FIND_REPLACE_MAX: usize = 128;
const MENU_W: u32 = 210;
const MENU_ITEM_H: u32 = 24;
const FIND_PANEL_H: u32 = 76;
const CLIP_SOURCE_APP: &[u8] = b"sunlight-edit";

static F_MONO: VecFont = VecFont(FontRole::MonoRegular);

const KEY_ESC: u8 = 0x01;
const KEY_A: u8 = 0x1E;
const KEY_C: u8 = 0x2E;
const KEY_F: u8 = 0x21;
const KEY_H: u8 = 0x23;
const KEY_O: u8 = 0x18;
const KEY_V: u8 = 0x2F;
const KEY_X: u8 = 0x2D;
const KEY_Y: u8 = 0x15;
const KEY_Z: u8 = 0x2C;
const KEY_LEFT: u8 = 0x4B;
const KEY_RIGHT: u8 = 0x4D;
const KEY_UP: u8 = 0x48;
const KEY_DOWN: u8 = 0x50;
#[cfg(test)]
const KEY_DELETE: u8 = 0x53;
const KEY_S: u8 = 0x1F;
const KEY_ENTER: u8 = 0x1C;

const DIALOG_W: u32 = 520;
const DIALOG_BTN_W: u32 = 88;
const DIALOG_BTN_H: u32 = 28;
const DIALOG_BTN_GAP: u32 = 10;
const DIALOG_PAD: i32 = 16;

#[cfg(not(test))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    debug_log("[EDIT] panic\n");
    loop {
        process_yield();
    }
}

#[derive(Clone, Copy)]
struct PathBuf {
    buf: [u8; PATH_LEN],
    len: usize,
}

impl PathBuf {
    const fn empty() -> Self {
        Self {
            buf: [0; PATH_LEN],
            len: 0,
        }
    }

    fn from_str(text: &str) -> Option<Self> {
        let bytes = text.as_bytes();
        if bytes.is_empty() || bytes.len() >= PATH_LEN {
            return None;
        }
        let mut out = Self::empty();
        out.buf[..bytes.len()].copy_from_slice(bytes);
        out.len = bytes.len();
        Some(out)
    }

    fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }

    fn as_bytes(&self) -> &[u8] {
        &self.buf[..self.len]
    }

    fn file_name(&self) -> &str {
        let path = self.as_str();
        path.rsplit('/').next().unwrap_or(path)
    }
}

#[derive(Clone, Copy)]
struct TextSlot {
    buf: [u8; MSG_LEN],
    len: usize,
}

impl TextSlot {
    const fn empty() -> Self {
        Self {
            buf: [0; MSG_LEN],
            len: 0,
        }
    }

    fn clear(&mut self) {
        self.len = 0;
    }

    fn set(&mut self, text: &str) {
        let bytes = text.as_bytes();
        self.len = text.floor_char_boundary(MSG_LEN.min(text.len()));
        self.buf[..self.len].copy_from_slice(&bytes[..self.len]);
    }

    fn as_str(&self) -> &str {
        if self.len == 0 {
            return "";
        }
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveDialog {
    None,
    SaveBeforeClose,
    SaveBeforeCloseTemporary,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DialogAction {
    Save,
    Discard,
    Cancel,
}

#[derive(Clone, Copy)]
struct DialogButton {
    action: DialogAction,
    rect: Rect,
    label: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FocusTarget {
    Editor,
    Find,
    Replace,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EditorAction {
    New,
    Open,
    Save,
    SaveAs,
    Find,
    Replace,
    FindNext,
    FindPrev,
    ReplaceCurrent,
    ReplaceAll,
    SelectAll,
    Cut,
    Copy,
    Paste,
    About,
    CloseTab,
    Undo,
    Redo,
    Sidebar,
    Appearance,
    Schemes,
    Languages,
    Highlight,
    Defaults,
}

struct FindState<'a> {
    font: Option<&'a dyn VecText>,
    visible: bool,
    replace_visible: bool,
    focus: FocusTarget,
    query: TextInput<'a, FIND_QUERY_MAX>,
    replace: TextInput<'a, FIND_REPLACE_MAX>,
    matches: Vec<TextRange>,
    current_match: Option<usize>,
    doc_revision: u64,
}

impl<'a> FindState<'a> {
    fn new(font: Option<&'a dyn VecText>) -> Self {
        let input = || {
            let field = TextInput::new(Rect::default());
            match font {
                Some(font) => field
                    .with_advanced_font(font)
                    .expect("bounded search input"),
                None => field,
            }
        };
        Self {
            font,
            visible: false,
            replace_visible: false,
            focus: FocusTarget::Editor,
            query: input(),
            replace: input(),
            matches: Vec::new(),
            current_match: None,
            doc_revision: 0,
        }
    }
}

struct EditApp<'a> {
    font: EditorFont,
    doc: Document,
    others: Vec<Document>,
    active: usize,
    serial: usize,
    quitting: bool,
    sidebar: Option<bool>,
    light: bool,
    prefs: Preferences,
    syntax_pending: bool,
    focused: bool,
    maximized: bool,
    window_action: Option<WindowAction>,
    last_drag: Option<(u64, Point)>,
    hover: Option<Target>,
    pressed: Option<Target>,
    startup_error: TextSlot,
    status_left: TextSlot,
    status_center: TextSlot,
    status_right: TextSlot,
    caret_visible: bool,
    caret_ticks: u8,
    status_msg_ticks: u16,
    pending_user_paths: Vec<PathBuf>,
    document_ready: bool,
    active_dialog: ActiveDialog,
    dialog_buttons: [DialogButton; 3],
    dialog_button_count: usize,
    dialog_focus: usize,

    menu: Option<PopupMenu>,
    find: FindState<'a>,

    focus: FocusTarget,
    client_bounds: Rect,
    layout_invalidation: LayoutInvalidation,
    layout: EditLayout,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct EditLayout {
    root: Rect,
    header: Rect,
    toolbar: Rect,
    find: Rect,
    sidebar: Rect,
    editor: Rect,
    status: Rect,
}

impl<'a> EditApp<'a> {
    fn new(search_font: Option<&'a dyn VecText>) -> Self {
        let mut app = Self {
            font: EditorFont::default(),
            doc: Document::new(1),
            others: Vec::new(),
            active: 0,
            serial: 1,
            quitting: false,
            sidebar: None,
            light: false,
            prefs: Preferences::default(),
            syntax_pending: false,
            focused: true,
            maximized: false,
            window_action: None,
            last_drag: None,
            hover: None,
            pressed: None,
            startup_error: TextSlot::empty(),
            status_left: TextSlot::empty(),
            status_center: TextSlot::empty(),
            status_right: TextSlot::empty(),
            caret_visible: true,
            caret_ticks: 0,
            status_msg_ticks: 0,
            pending_user_paths: Vec::new(),
            document_ready: false,
            active_dialog: ActiveDialog::None,
            dialog_buttons: [DialogButton {
                action: DialogAction::Cancel,
                rect: Rect::new(0, 0, 0, 0),
                label: "",
            }; 3],
            dialog_button_count: 0,
            dialog_focus: 0,

            menu: None,
            find: FindState::new(search_font),

            focus: FocusTarget::Editor,
            client_bounds: Rect::new(0, 0, WIN_W, WIN_H),
            layout_invalidation: LayoutInvalidation::new(),
            layout: EditLayout::default(),
        };

        app.refresh_status_right();
        app.refresh_status_left();
        let _ = app.ensure_layout();
        app.layout_find_panel();
        app
    }

    fn compute_layout(root: Rect, find_visible: bool) -> EditLayout {
        let fill = Sizing::new(AxisSizing::Fill, AxisSizing::Fill);
        let fixed_height = |height| {
            LayoutBox::new(Rect::new(0, 0, 0, height))
                .with_sizing(Sizing::new(AxisSizing::Fill, AxisSizing::Fixed(height)))
        };
        let find_height = if find_visible { FIND_PANEL_H } else { 0 };
        let mut children = [
            fixed_height(HEADER_H),
            fixed_height(TOOLBAR_H),
            fixed_height(find_height),
            LayoutBox::new(Rect::default()).with_sizing(fill),
            fixed_height(STATUS_H),
        ];
        let _ = Column::new(root).arrange(&mut children);
        EditLayout {
            root,
            header: children[0].bounds(),
            toolbar: children[1].bounds(),
            find: children[2].bounds(),
            sidebar: Rect::default(),
            editor: children[3].bounds(),
            status: children[4].bounds(),
        }
    }

    fn ensure_layout(&mut self) -> bool {
        if !self.layout_invalidation.update(self.client_bounds) {
            return false;
        }
        self.layout = Self::compute_layout(self.client_bounds, self.find.visible);
        if self.sidebar.unwrap_or(self.client_bounds.w >= 540) && self.client_bounds.w >= 360 {
            let e = &mut self.layout.editor;
            let width = (e.w * 18 / 100).clamp(156, 220);
            self.layout.sidebar = Rect::new(e.x, e.y, width, e.h);
            e.x += width as i32;
            e.w -= width;
        }
        self.close_menu();
        self.pressed = None;
        self.hover = None;
        true
    }

    fn set_client_bounds(&mut self, width: u32, height: u32) -> bool {
        let bounds = Rect::new(0, 0, width, height);
        if bounds == self.client_bounds {
            return false;
        }
        self.client_bounds = bounds;
        self.layout_invalidation.invalidate();
        let changed = self.ensure_layout();
        self.revalidate_editor_scroll();
        self.layout_find_panel();
        self.layout_dialog_buttons();
        changed
    }

    fn invalidate_structure(&mut self) {
        self.layout_invalidation.invalidate();
        let _ = self.ensure_layout();
        self.revalidate_editor_scroll();
    }

    fn revalidate_editor_scroll(&mut self) {
        self.ensure_cursor_visible();
        let max_scroll = self
            .doc
            .editor
            .buffer()
            .line_count()
            .saturating_sub(self.visible_line_count());
        self.doc.editor.selection.scroll_line =
            self.doc.editor.selection.scroll_line.min(max_scroll);
    }

    fn refresh_status_left(&mut self) {
        let mut text = String::from("Ln ");
        push_usize(&mut text, self.doc.editor.buffer().cursor_line + 1);
        text.push_str(", Col ");
        push_usize(&mut text, self.doc.editor.buffer().cursor_col + 1);
        if let Some(range) = self.selection_range() {
            text.push_str(" | Sel ");
            push_usize(&mut text, self.range_char_count(range));
        }
        self.status_left.set(&text);
    }

    fn refresh_status_right(&mut self) {
        let mut text = String::new();
        if self.doc.editor.read_only {
            text.push_str("Read-only   |   ")
        }
        if self.doc.editor.dirty() {
            text.push_str("Modified   |   ")
        }
        text.push_str(if self.doc.editor.crlf() {
            "UTF-8   |   CRLF"
        } else {
            "UTF-8   |   LF"
        });
        self.status_right.set(&text);
    }

    fn refresh_status_bars(&mut self) {
        self.refresh_status_left();
        self.refresh_status_right();
    }

    fn set_status_message(&mut self, text: &str) {
        self.status_center.set(text);
        self.status_msg_ticks = 30;
    }

    fn note_document_changed(&mut self) {
        self.startup_error.clear();
        self.doc.editor.selection.preferred_col = None;
        self.refresh_status_bars();
        self.invalidate_find_matches();
    }

    fn invalidate_find_matches(&mut self) {
        self.find.doc_revision = 0;
        self.find.matches.clear();
        self.find.current_match = None;
    }

    fn open_real_file(&mut self, path: PathBuf) {
        if let Some(i) = (0..self.count()).find(|&i| {
            self.at(i)
                .user_path
                .is_some_and(|p| p.as_str() == path.as_str())
        }) {
            self.select(i);
            return;
        }
        match read_utf8_file(path.as_bytes()) {
            Ok(content) => {
                if self.doc.backing_path.is_some() || self.doc.editor.dirty() {
                    self.append()
                }
                let read_only = libc::stat(path.as_bytes())
                    .is_ok_and(|st| st.mode & 0o222 == 0 && st.mode != 0);
                self.doc.load(&content, path, read_only);
                self.switched();
                self.set_status_message("Opened");
            }
            Err(msg) => {
                if self.doc.backing_path.is_none() {
                    self.startup_error.set(msg)
                }
                self.set_status_message(msg)
            }
        }
    }

    fn create_temp_document(&mut self) {
        self.startup_error.clear();
        match create_temp_backing_path() {
            Ok(path) => {
                self.doc.editor.load_text("");
                self.doc.backing_path = Some(path);
                self.doc.user_path = None;
                self.doc.is_temporary = true;
            }
            Err(msg) => {
                self.startup_error.set(msg);
                self.set_status_message(msg);
            }
        }
        self.refresh_status_bars();
    }

    fn initialize_document(&mut self) {
        if self.document_ready {
            return;
        }
        self.document_ready = true;
        if self.pending_user_paths.is_empty() {
            self.create_temp_document();
            return;
        }
        for path in core::mem::take(&mut self.pending_user_paths) {
            self.open_real_file(path)
        }
        self.select(0);
    }

    fn save_to_backing(&mut self) -> Result<(), &'static str> {
        let backing = self.doc.backing_path.ok_or("No save path")?;
        let content = self.doc.editor.encoded();
        write_utf8_file(backing.as_bytes(), content.as_bytes())
    }

    fn save(&mut self) {
        if self.doc.is_temporary || self.doc.editor.read_only {
            let _ = self.save_as();
            return;
        }
        match self.save_to_backing() {
            Ok(()) => {
                self.doc.editor.mark_saved();
                self.set_status_message("Saved");
            }
            Err(msg) => self.set_status_message(msg),
        }
        self.refresh_status_bars();
    }

    fn save_as(&mut self) -> bool {
        let request = DialogRequest::SaveFile(SaveFileRequest {
            title: String::from("Save File"),
            initial_dir: self.dialog_initial_dir(),
            suggested_name: Some(self.dialog_suggested_name()),
            default_extension: self.dialog_default_extension(),
            allowed_extensions: Vec::new(),
            overwrite_confirm: true,
            confirm_button_label: Some(String::from("Save")),
        });
        match show_dialog(&request) {
            Ok(DialogResult::SavePathSelected(path)) => {
                let Some(path) = PathBuf::from_str(&path) else {
                    self.set_status_message("Selected path is invalid");
                    return false;
                };
                match self.save_to_final_path(path) {
                    Ok(()) => {
                        self.set_status_message("Saved");
                        self.refresh_status_bars();
                        true
                    }
                    Err(msg) => {
                        self.set_status_message(msg);
                        false
                    }
                }
            }
            Ok(DialogResult::Cancelled | DialogResult::Cancel | DialogResult::Dismissed) => {
                self.set_status_message("Save cancelled");
                false
            }
            Ok(DialogResult::Error(message)) => {
                self.set_status_message(&message);
                false
            }
            Ok(_) => {
                self.set_status_message("Save dialog returned unexpected result");
                false
            }
            Err(message) => {
                self.set_status_message(message);
                false
            }
        }
    }

    fn save_to_final_path(&mut self, path: PathBuf) -> Result<(), &'static str> {
        if self
            .others
            .iter()
            .any(|d| d.user_path.is_some_and(|p| p.as_str() == path.as_str()))
        {
            return Err("File already open");
        }
        let content = self.doc.editor.encoded();
        write_utf8_file(path.as_bytes(), content.as_bytes())?;
        self.doc.backing_path = Some(path);
        self.doc.user_path = Some(path);
        self.doc.is_temporary = false;
        self.doc.editor.read_only = false;
        if !self.doc.save_language() {
            self.set_status_message("Language not saved");
        }
        self.doc.editor.mark_saved();
        Ok(())
    }

    fn try_close(&mut self) {
        if self.active_dialog != ActiveDialog::None {
            return;
        }
        self.close_menu();
        if self.quitting && !self.doc.editor.dirty() {
            if let Some(index) = (0..self.count()).find(|&i| self.at(i).editor.dirty()) {
                self.select(index)
            } else {
                request_close();
                return;
            }
        }
        if !self.doc.editor.dirty() {
            self.finish_close();
            return;
        }
        self.dialog_focus = 0;
        self.active_dialog = if self.doc.is_temporary {
            ActiveDialog::SaveBeforeCloseTemporary
        } else {
            ActiveDialog::SaveBeforeClose
        };
        self.layout_dialog_buttons();
    }

    fn dismiss_dialog(&mut self) {
        self.active_dialog = ActiveDialog::None;
        self.dialog_button_count = 0;
    }

    fn dialog_action(&mut self, action: DialogAction) -> bool {
        if self.active_dialog == ActiveDialog::None {
            return false;
        }
        self.dismiss_dialog();
        match action {
            DialogAction::Cancel => self.quitting = false,
            DialogAction::Discard => self.finish_close(),
            DialogAction::Save => {
                self.save();
                if self.doc.editor.dirty() {
                    self.quitting = false
                } else {
                    self.finish_close()
                }
            }
        }
        true
    }

    fn dialog_panel_rect(&self) -> Rect {
        let desired_h = match self.active_dialog {
            ActiveDialog::SaveBeforeClose | ActiveDialog::SaveBeforeCloseTemporary => 132,
            ActiveDialog::None => 0,
        };
        let w = DIALOG_W.min(self.layout.root.w);
        let h = desired_h.min(self.layout.root.h);
        Rect::new(
            self.layout.root.x + ((self.layout.root.w.saturating_sub(w)) / 2) as i32,
            self.layout.root.y + ((self.layout.root.h.saturating_sub(h)) / 2) as i32,
            w,
            h,
        )
    }

    fn layout_dialog_buttons(&mut self) {
        let panel = self.dialog_panel_rect();
        let specs: [(&str, DialogAction); 3] = match self.active_dialog {
            ActiveDialog::SaveBeforeClose | ActiveDialog::SaveBeforeCloseTemporary => [
                ("Save", DialogAction::Save),
                ("Discard", DialogAction::Discard),
                ("Cancel", DialogAction::Cancel),
            ],
            ActiveDialog::None => [
                ("", DialogAction::Cancel),
                ("", DialogAction::Cancel),
                ("", DialogAction::Cancel),
            ],
        };
        let count = match self.active_dialog {
            ActiveDialog::None => 0,
            _ => 3,
        };
        let total_w =
            count as u32 * DIALOG_BTN_W + (count as u32).saturating_sub(1) * DIALOG_BTN_GAP;
        let mut x = panel.x + ((panel.w as i32 - total_w as i32) / 2);
        let y = panel.bottom() - DIALOG_PAD - DIALOG_BTN_H as i32;
        self.dialog_button_count = count;
        for (i, (label, action)) in specs.iter().enumerate().take(count) {
            self.dialog_buttons[i] = DialogButton {
                action: *action,
                rect: Rect::new(x, y, DIALOG_BTN_W, DIALOG_BTN_H),
                label,
            };
            x += DIALOG_BTN_W as i32 + DIALOG_BTN_GAP as i32;
        }
    }

    fn dialog_button_hit(&self, x: i32, y: i32) -> Option<DialogAction> {
        for btn in &self.dialog_buttons[..self.dialog_button_count] {
            if btn.rect.contains(Point::new(x, y)) {
                return Some(btn.action);
            }
        }
        None
    }

    fn handle_dialog_key(&mut self, keycode: u8, pressed: bool) -> bool {
        if !pressed {
            return false;
        }
        match keycode {
            KEY_ESC => self.dialog_action(DialogAction::Cancel),
            KEY_ENTER => self.dialog_action(self.dialog_buttons[self.dialog_focus].action),
            KEY_LEFT | KEY_RIGHT | 0x0f => {
                self.dialog_focus =
                    (self.dialog_focus + if keycode == KEY_LEFT { 2 } else { 1 }) % 3;
                true
            }
            _ => false,
        }
    }

    fn find_panel_rect(&self) -> Rect {
        self.layout.find
    }

    fn editor_rect(&self) -> Rect {
        self.layout.editor
    }

    fn visible_line_count(&self) -> usize {
        let rect = self.editor_rect();
        let lh = self.font.line_height();
        (rect.h / lh).max(1) as usize
    }

    fn ensure_cursor_visible(&mut self) {
        let rect = self.editor_rect();
        self.doc
            .editor
            .widget(rect)
            .with_font(&self.font)
            .with_gutter_width(GUTTER_W)
            .ensure_cursor_visible();
    }

    fn update_shared_editor(&mut self, event: Event) -> bool {
        self.doc.editor.selection.focused = self.focus == FocusTarget::Editor;
        let rect = self.editor_rect();
        let response = self
            .doc
            .editor
            .widget(rect)
            .with_font(&self.font)
            .with_gutter_width(GUTTER_W)
            .with_menu_bounds(self.layout.root)
            .with_clipboard_source(CLIP_SOURCE_APP)
            .update(event);
        self.apply_editor_response(response)
    }

    fn run_shared_editor_command(&mut self, command: TextCommand) -> bool {
        self.doc.editor.selection.focused = true;
        let rect = self.editor_rect();
        let response = self
            .doc
            .editor
            .widget(rect)
            .with_font(&self.font)
            .with_gutter_width(GUTTER_W)
            .with_menu_bounds(self.layout.root)
            .with_clipboard_source(CLIP_SOURCE_APP)
            .command(command);
        self.apply_editor_response(response)
    }

    fn apply_editor_response(&mut self, response: TextEditorResponse) -> bool {
        if let Some(error) = response.clipboard_error {
            self.set_status_message(error.message());
        } else if let Some(command) = response.command {
            let status = match command {
                TextCommand::Cut => "Cut",
                TextCommand::Copy => "Copied",
                TextCommand::Paste => "Pasted",
                TextCommand::Delete => "Deleted",
                TextCommand::SelectAll => "Selected all",
                TextCommand::Undo => "Undo",
                TextCommand::Redo => "Redo",
            };
            self.set_status_message(status);
        }
        if response.changed {
            self.note_document_changed();
        } else if response.selection_changed {
            self.refresh_status_bars();
        }
        response.consumed || response.changed || response.selection_changed
    }

    fn layout_find_panel(&mut self) {
        let panel = self.find_panel_rect();
        let input_w = panel.w.saturating_sub(210).min(240);
        let input_h = 28u32;
        let y = panel.y + 10;
        self.find.query.rect = Rect::new(80, y, input_w, input_h);
        self.find.replace.rect = Rect::new(80, y + 34, input_w, input_h);
        self.find.query.active = self.find.focus == FocusTarget::Find;
        self.find.replace.active = self.find.focus == FocusTarget::Replace;
    }

    fn update_find_inputs(&mut self, event: Event) -> bool {
        if !self.find.visible {
            return false;
        }
        self.layout_find_panel();
        let query_changed = self.find.query.update(event);
        let replace_changed = self.find.replace_visible && self.find.replace.update(event);
        if query_changed {
            self.find.doc_revision = 0;
            self.sync_find_matches();
        }
        query_changed || replace_changed
    }

    fn selection_range(&self) -> Option<TextRange> {
        self.doc.editor.selection_range()
    }
    fn clear_selection(&mut self) {
        self.doc.editor.selection.clear_selection()
    }

    fn has_selection(&self) -> bool {
        self.selection_range().is_some()
    }

    fn range_char_count(&self, range: TextRange) -> usize {
        self.doc
            .editor
            .buffer()
            .extract_range(range.start, range.end)
            .chars()
            .count()
    }

    fn selected_text(&self) -> Option<String> {
        self.doc
            .editor
            .selection
            .selected_text(self.doc.editor.buffer())
    }

    fn action_enabled(&self, action: EditorAction) -> bool {
        match action {
            EditorAction::Sidebar => self.client_bounds.w >= 360,
            EditorAction::Copy => self.has_selection(),
            EditorAction::Cut => self.has_selection() && !self.doc.editor.read_only,
            EditorAction::Undo => self.doc.editor.can_step(false),
            EditorAction::Redo => self.doc.editor.can_step(true),
            EditorAction::Paste | EditorAction::Replace => !self.doc.editor.read_only,
            EditorAction::ReplaceCurrent => {
                !self.doc.editor.read_only && self.find.current_match.is_some()
            }
            EditorAction::ReplaceAll => {
                !self.doc.editor.read_only && !self.find.query.value().is_empty()
            }
            EditorAction::FindNext | EditorAction::FindPrev => !self.find.query.value().is_empty(),
            _ => true,
        }
    }

    fn dispatch_action(&mut self, action: EditorAction) -> bool {
        if !self.action_enabled(action) {
            return false;
        }
        self.close_menu();
        match action {
            EditorAction::CloseTab => {
                self.close_tab(self.active);
                true
            }
            EditorAction::Sidebar => {
                self.sidebar = Some(self.layout.sidebar.w == 0);
                self.invalidate_structure();
                true
            }
            EditorAction::Schemes => {
                self.open_menu(chrome::SCHEMES_MENU);
                true
            }
            EditorAction::Languages => {
                self.open_menu(chrome::LANG_MENU);
                true
            }
            EditorAction::Highlight => {
                self.prefs.disabled = !self.prefs.disabled;
                self.save_preferences();
                true
            }
            EditorAction::Defaults => {
                self.prefs = Preferences::default();
                self.choose_language(0);
                self.save_preferences();
                true
            }
            EditorAction::Appearance => {
                self.light = !self.light;
                true
            }
            EditorAction::Undo | EditorAction::Redo => {
                if self.doc.editor.step(action == EditorAction::Redo) {
                    self.note_document_changed();
                    self.ensure_cursor_visible();
                }
                true
            }
            EditorAction::New => {
                self.append();
                self.create_temp_document();
                self.find.visible = false;
                self.invalidate_structure();
                self.close_menu();
                self.set_status_message("New document");
                true
            }
            EditorAction::Open => {
                self.close_menu();
                self.open_with_dialog();
                true
            }
            EditorAction::Save => {
                self.close_menu();
                self.save();
                true
            }
            EditorAction::SaveAs => {
                self.close_menu();
                let _ = self.save_as();
                true
            }
            EditorAction::Find => {
                self.close_menu();
                self.show_find(false);
                true
            }
            EditorAction::Replace => {
                self.close_menu();
                self.show_find(true);
                true
            }
            EditorAction::FindNext => self.find_next(false),
            EditorAction::FindPrev => self.find_next(true),
            EditorAction::ReplaceCurrent => self.replace_current_match(),
            EditorAction::ReplaceAll => self.replace_all_matches(),
            EditorAction::SelectAll => {
                self.close_menu();
                self.run_shared_editor_command(TextCommand::SelectAll)
            }
            EditorAction::Cut => {
                self.close_menu();
                self.run_shared_editor_command(TextCommand::Cut)
            }
            EditorAction::Copy => {
                self.close_menu();
                self.run_shared_editor_command(TextCommand::Copy)
            }
            EditorAction::Paste => {
                self.close_menu();
                self.run_shared_editor_command(TextCommand::Paste)
            }
            EditorAction::About => {
                self.close_menu();
                self.set_status_message(&alloc::format!(
                    "Sunlight Edit   |   {} chars   {} words   {} lines",
                    self.doc.editor.buffer().char_count(),
                    self.doc.editor.buffer().word_count(),
                    self.doc.editor.buffer().line_count()
                ));
                true
            }
        }
    }

    fn handle_key_press(&mut self, keycode: u8, pressed: bool, shift: bool, ctrl: bool) -> bool {
        if self.active_dialog != ActiveDialog::None {
            return self.handle_dialog_key(keycode, pressed);
        }
        if !pressed {
            return false;
        }
        if self.menu_key(keycode) {
            return true;
        }
        if keycode == 0x44 {
            self.first_menu();
            return true;
        }
        if keycode == KEY_ESC {
            if self.doc.editor.selection.context_menu_open() {
                self.doc.editor.selection.close_context_menu();
                return true;
            }
            if self.find.visible {
                self.hide_find();
                return true;
            }
            self.quitting = true;
            self.try_close();
            return true;
        }
        if self.focus == FocusTarget::Find || self.focus == FocusTarget::Replace {
            if self.handle_find_keypress(keycode, shift, ctrl) {
                return true;
            }
        }
        if self.focus == FocusTarget::Editor
            && self.update_shared_editor(Event::KeyPress {
                keycode,
                pressed: true,
                shift,
                ctrl,
                alt: false,
                super_key: false,
                extended: false,
            })
        {
            return true;
        }
        if ctrl {
            let action = match keycode {
                KEY_O => Some(EditorAction::Open),
                KEY_S if shift => Some(EditorAction::SaveAs),
                KEY_S => Some(EditorAction::Save),
                KEY_F => Some(EditorAction::Find),
                KEY_H => Some(EditorAction::Replace),
                KEY_A => Some(EditorAction::SelectAll),
                KEY_C => Some(EditorAction::Copy),
                KEY_X => Some(EditorAction::Cut),
                KEY_V => Some(EditorAction::Paste),
                KEY_Y => Some(EditorAction::Redo),
                KEY_Z => Some(if shift {
                    EditorAction::Redo
                } else {
                    EditorAction::Undo
                }),
                _ => None,
            };
            if let Some(action) = action {
                return self.dispatch_action(action);
            }
        }
        false
    }

    fn handle_find_keypress(&mut self, keycode: u8, shift: bool, ctrl: bool) -> bool {
        if ctrl {
            return self.update_find_inputs(Event::KeyPress {
                keycode,
                pressed: true,
                shift,
                ctrl: true,
                alt: false,
                super_key: false,
                extended: false,
            });
        }
        match keycode {
            KEY_ENTER => {
                if shift {
                    self.find_next(true)
                } else {
                    self.find_next(false)
                }
            }
            KEY_ESC => {
                self.hide_find();
                true
            }
            KEY_UP | KEY_DOWN => {
                self.focus = if self.focus == FocusTarget::Find && self.find.replace_visible {
                    FocusTarget::Replace
                } else {
                    FocusTarget::Find
                };
                self.find.focus = self.focus;
                self.layout_find_panel();
                true
            }
            _ => {
                let event = Event::KeyPress {
                    keycode,
                    pressed: true,
                    shift,
                    ctrl: false,
                    alt: false,
                    super_key: false,
                    extended: false,
                };
                let changed = if self.focus == FocusTarget::Find {
                    self.find.query.update(event)
                } else {
                    self.find.replace.update(event)
                };
                if changed {
                    if self.focus == FocusTarget::Find {
                        self.find.doc_revision = 0;
                    }
                    self.sync_find_matches();
                }
                changed
            }
        }
    }

    fn handle_text_key(&mut self, ch: char) -> bool {
        if self.active_dialog != ActiveDialog::None {
            return false;
        }
        if self.focus == FocusTarget::Find || self.focus == FocusTarget::Replace {
            let changed = if self.focus == FocusTarget::Find {
                self.find.query.update(Event::Key(ch))
            } else {
                self.find.replace.update(Event::Key(ch))
            };
            if changed {
                if self.focus == FocusTarget::Find {
                    self.find.doc_revision = 0;
                    self.sync_find_matches();
                }
                return true;
            }
            return false;
        }
        self.update_shared_editor(Event::Key(ch))
    }

    fn show_find(&mut self, replace: bool) {
        let was_visible = self.find.visible;
        self.find.visible = true;
        self.find.replace_visible = replace;
        if let Some(text) = self.selected_text() {
            if !text.is_empty() && !text.contains('\n') && text.len() < FIND_QUERY_MAX {
                self.find.query.set_text(&text);
                self.find.doc_revision = 0;
            }
        }
        self.focus = FocusTarget::Find;
        self.find.focus = FocusTarget::Find;
        if !was_visible {
            self.invalidate_structure();
        }
        self.layout_find_panel();
        self.sync_find_matches();
    }

    fn hide_find(&mut self) {
        let was_visible = self.find.visible;
        self.find.visible = false;
        self.find.replace_visible = false;
        self.focus = FocusTarget::Editor;
        self.find.focus = FocusTarget::Editor;
        self.find.current_match = None;
        if was_visible {
            self.invalidate_structure();
        }
        self.layout_find_panel();
    }

    fn sync_find_matches(&mut self) {
        if !self.find.visible {
            return;
        }
        let query = self.find.query.value();
        if query.is_empty() {
            self.find.matches.clear();
            self.find.current_match = None;
            return;
        }
        if self.find.doc_revision == self.doc.editor.revision() {
            return;
        }
        self.find.matches = self.doc.editor.buffer().find_all(query);
        self.find.doc_revision = self.doc.editor.revision();
        if self.find.matches.is_empty() {
            self.find.current_match = None;
            self.set_status_message("No matches");
        } else {
            self.find.current_match = Some(0);
            let range = self.find.matches[0];
            self.doc.editor.select_range(range.start, range.end);
            self.ensure_cursor_visible();
            self.refresh_status_bars();
        }
    }

    fn find_next(&mut self, previous: bool) -> bool {
        if !self.find.visible {
            self.show_find(false);
        }
        let query = self.find.query.value();
        if query.is_empty() {
            self.set_status_message("Find query is empty");
            return false;
        }
        self.sync_find_matches();
        if self.find.matches.is_empty() {
            return false;
        }
        let len = self.find.matches.len();
        let current = self.find.current_match.unwrap_or(0);
        let next = if previous {
            if current == 0 {
                len - 1
            } else {
                current - 1
            }
        } else {
            (current + 1) % len
        };
        self.find.current_match = Some(next);
        let range = self.find.matches[next];
        self.doc.editor.select_range(range.start, range.end);
        self.ensure_cursor_visible();
        self.refresh_status_bars();
        true
    }

    fn replace_current_match(&mut self) -> bool {
        self.sync_find_matches();
        let Some(index) = self.find.current_match else {
            self.set_status_message("No match selected");
            return false;
        };
        if index >= self.find.matches.len() {
            return false;
        }
        let replacement = String::from(self.find.replace.value());
        let range = self.find.matches[index];
        let changed = self.doc.editor.edit(range, &replacement);
        if changed {
            self.clear_selection();
            self.note_document_changed();
            self.find.doc_revision = 0;
            self.sync_find_matches();
            self.set_status_message("Replaced match");
        }
        changed
    }

    fn replace_all_matches(&mut self) -> bool {
        let query = String::from(self.find.query.value());
        if query.is_empty() {
            self.set_status_message("Find query is empty");
            return false;
        }
        let replacement = String::from(self.find.replace.value());
        if !self
            .doc
            .editor
            .buffer()
            .lines()
            .iter()
            .any(|line| line.contains(&query))
        {
            self.set_status_message("No matches");
            return false;
        }
        let text = self
            .doc
            .editor
            .buffer()
            .to_utf8_string()
            .replace(&query, &replacement);
        let all = self.doc.editor.buffer().select_all_range();
        if !self.doc.editor.edit(all, &text) {
            return false;
        }
        self.doc.editor.set_cursor(all.start);
        self.note_document_changed();
        self.find.doc_revision = 0;
        self.sync_find_matches();
        self.set_status_message("Replaced all");
        true
    }

    fn save_preferences(&mut self) {
        if !self.prefs.save() {
            self.set_status_message("Editor settings not saved");
        }
    }

    fn choose_language(&mut self, index: usize) {
        self.doc.language = index.checked_sub(1).map(|i| LANGUAGES[i].0);
        if !self.doc.save_language() {
            self.set_status_message("Language not saved");
        }
    }

    fn scheme(&self, theme: &Theme) -> EditorScheme {
        let index = self.preview().unwrap_or(self.prefs.scheme);
        if index == 0 {
            EditorScheme::follow(theme)
        } else {
            SCHEMES[index - 1]
        }
    }

    fn prepare_syntax(&mut self, scheme: &EditorScheme) {
        let rows = self
            .doc
            .editor
            .widget(self.editor_rect())
            .with_font(&self.font)
            .visible_line_count();
        let language = if self.prefs.disabled {
            Language::Plain
        } else {
            self.doc.detected()
        };
        self.syntax_pending = self
            .doc
            .syntax
            .update(&mut self.doc.editor, language, scheme, rows);
    }

    fn draw_editor(&mut self, canvas: &mut Canvas, theme: &Theme) {
        let scheme = self.scheme(theme);
        self.prepare_syntax(&scheme);
        let rect = self.editor_rect();
        self.doc.editor.selection.focused = self.focus == FocusTarget::Editor;
        {
            let editor = self
                .doc
                .editor
                .widget(rect)
                .with_font(&self.font)
                .with_scheme(&scheme)
                .with_current_line()
                .with_caret_visible(self.caret_visible && self.focused && self.menu.is_none())
                .with_gutter_width(GUTTER_W)
                .with_menu_bounds(self.layout.root)
                .with_clipboard_source(CLIP_SOURCE_APP);
            editor.draw_surface(canvas, theme);
            if self.find.visible {
                editor.draw_search(canvas, theme, &self.find.matches, self.find.current_match);
            }
        }
    }

    fn draw_editor_context_menu(&mut self, canvas: &mut Canvas, theme: &Theme) {
        let rect = self.editor_rect();
        let editor = self
            .doc
            .editor
            .widget(rect)
            .with_font(&self.font)
            .with_gutter_width(GUTTER_W)
            .with_menu_bounds(self.layout.root)
            .with_clipboard_source(CLIP_SOURCE_APP);
        editor.draw_context_menu(canvas, theme);
    }

    fn draw_find_panel(&self, canvas: &mut Canvas, theme: &Theme) {
        if !self.find.visible {
            return;
        }
        let rect = self.find_panel_rect();
        canvas.fill_rect(rect, theme.panel_alt);
        canvas.hbar(rect.x, rect.bottom() - 1, rect.w, 1, theme.border);
        draw_text_vcenter(
            canvas,
            "Find:",
            PAD,
            self.find.query.rect.y,
            self.find.query.rect.h,
            &TextStyle::new(FontRole::UiSmall, theme.text),
        );
        self.find.query.draw_field(canvas, theme);
        if self.find.replace_visible {
            draw_text_vcenter(
                canvas,
                "Replace:",
                PAD,
                self.find.replace.rect.y,
                self.find.replace.rect.h,
                &TextStyle::new(FontRole::UiSmall, theme.text),
            );
            self.find.replace.draw_field(canvas, theme);
        }
        let mut info = String::new();
        if self.find.query.value().is_empty() {
            info.push_str("Enter text to search");
        } else {
            push_usize(&mut info, self.find.matches.len());
            info.push_str(" matches");
        }
        if rect.w > 610 {
            draw_text_vcenter(
                canvas,
                &info,
                self.find.query.rect.right() + 12,
                self.find.query.rect.y,
                self.find.query.rect.h,
                &TextStyle::new(FontRole::UiSmall, theme.text_dim),
            );
        }
        self.draw_find_action_button(
            canvas,
            theme,
            EditorAction::FindPrev,
            Rect::new(rect.right() - 76, self.find.query.rect.y, 28, 28),
        );
        self.draw_find_action_button(
            canvas,
            theme,
            EditorAction::FindNext,
            Rect::new(rect.right() - 44, self.find.query.rect.y, 28, 28),
        );
        if self.find.replace_visible {
            self.draw_find_action_button(
                canvas,
                theme,
                EditorAction::ReplaceCurrent,
                Rect::new(rect.right() - 116, self.find.replace.rect.y, 52, 28),
            );
            self.draw_find_action_button(
                canvas,
                theme,
                EditorAction::ReplaceAll,
                Rect::new(rect.right() - 60, self.find.replace.rect.y, 52, 28),
            );
        }
    }

    fn draw_find_action_button(
        &self,
        canvas: &mut Canvas,
        theme: &Theme,
        action: EditorAction,
        rect: Rect,
    ) {
        let enabled = self.action_enabled(action);
        canvas.fill_rounded_rect(
            rect,
            6,
            if enabled {
                theme.panel
            } else {
                theme.panel_alt
            },
        );
        canvas.stroke_rounded_rect(rect, 6, 1, theme.border);
        if matches!(action, EditorAction::FindNext | EditorAction::FindPrev) {
            chrome::icon(
                canvas,
                rect,
                if action == EditorAction::FindNext {
                    sunlight_icons::Symbol::Next
                } else {
                    sunlight_icons::Symbol::Previous
                },
                if enabled {
                    theme.text
                } else {
                    theme.icon_disabled
                },
            );
        } else {
            let label = match action {
                EditorAction::ReplaceCurrent => "One",
                EditorAction::ReplaceAll => "All",
                _ => "",
            };
            draw_text_vcenter(
                canvas,
                label,
                rect.x + 4,
                rect.y,
                rect.h,
                &TextStyle::new(
                    FontRole::UiSmall,
                    if enabled { theme.text } else { theme.text_dim },
                ),
            );
        }
    }

    fn draw_startup_error(&self, canvas: &mut Canvas, theme: &Theme) {
        if self.startup_error.len == 0 {
            return;
        }
        let rect = Rect::new(
            self.layout.editor.x + PAD,
            self.layout.editor.y + 4,
            self.layout.editor.w.saturating_sub(16),
            20,
        );
        draw_text(
            canvas,
            self.startup_error.as_str(),
            rect.x,
            rect.y,
            &TextStyle::new(FontRole::UiSmall, theme.danger),
        );
    }

    fn draw_dialog_button(
        &self,
        canvas: &mut Canvas,
        theme: &Theme,
        btn: DialogButton,
        hovered: bool,
    ) {
        let fill = if hovered {
            theme.panel_alt
        } else {
            theme.panel
        };
        canvas.fill_rounded_rect(btn.rect, 5, fill);
        canvas.stroke_rounded_rect(
            btn.rect,
            5,
            1,
            if hovered { theme.accent } else { theme.border },
        );
        draw_text_vcenter(
            canvas,
            btn.label,
            btn.rect.x + 8,
            btn.rect.y,
            btn.rect.h,
            &TextStyle::new(FontRole::UiSmall, theme.text),
        );
    }

    fn draw_active_dialog(&self, canvas: &mut Canvas, theme: &Theme) {
        if self.active_dialog == ActiveDialog::None {
            return;
        }
        canvas.fill_rect(self.layout.root, theme.bg.darken(70));
        let panel = self.dialog_panel_rect();
        canvas.fill_rounded_rect_with_border(panel, 8, theme.panel, theme.border, 1);

        label(
            canvas,
            Rect::new(panel.x + 16, panel.y + 12, panel.w.saturating_sub(32), 26),
            "Save changes before closing?",
            theme.text,
            FontRole::UiMedium,
        );
        self.document_label(
            canvas,
            Rect::new(panel.x + 16, panel.y + 40, panel.w.saturating_sub(32), 24),
            self.doc.label(),
            theme.text_dim,
            FontRole::UiRegular,
        );
        for (i, btn) in self.dialog_buttons[..self.dialog_button_count]
            .iter()
            .enumerate()
        {
            self.draw_dialog_button(canvas, theme, *btn, i == self.dialog_focus);
        }
    }

    fn draw_status(&self, c: &mut Canvas, t: &Theme) {
        let r = self.layout.status;
        c.fill_rect(r, t.panel);
        c.hbar(r.x, r.y, r.w, 1, t.border);
        let role = FontRole::UiSmall;
        let picker = self.language_rect();
        c.vline(picker.x, picker.y + 6, picker.h - 12, t.border);
        label(
            c,
            Rect::new(
                picker.x + 10,
                picker.y,
                picker.w.saturating_sub(10),
                picker.h,
            ),
            self.doc.detected().name(),
            if self.hover == Some(Target::Language) {
                t.accent
            } else {
                t.text
            },
            role,
        );
        let right = self.status_right.as_str();
        let left = self.status_left.as_str();
        let info = alloc::format!("{left}   |   {right}");
        let w = measure_text(&info, role).w + 12;
        let x = picker.x.saturating_sub(w as i32).max(0);
        let msg = self.status_center.as_str();
        if !msg.is_empty() {
            label(
                c,
                Rect::new(
                    10,
                    r.y,
                    if x < 150 {
                        picker.x as u32
                    } else {
                        x as u32 - 16
                    },
                    r.h,
                ),
                msg,
                t.text,
                role,
            );
            if x < 150 {
                return;
            }
        }
        label(
            c,
            Rect::new(x.max(6), r.y, ((picker.x - 6).max(0) as u32).min(w), r.h),
            &info,
            t.text,
            role,
        );
    }

    fn handle_find_panel_click(&mut self, x: i32, y: i32) -> bool {
        if !self.find.visible || !self.find_panel_rect().contains(Point::new(x, y)) {
            return false;
        }
        let prev = Rect::new(
            self.find_panel_rect().right() - 76,
            self.find.query.rect.y,
            28,
            28,
        );
        let next = Rect::new(
            self.find_panel_rect().right() - 44,
            self.find.query.rect.y,
            28,
            28,
        );
        let rep_one = Rect::new(
            self.find_panel_rect().right() - 116,
            self.find.replace.rect.y,
            52,
            28,
        );
        let rep_all = Rect::new(
            self.find_panel_rect().right() - 60,
            self.find.replace.rect.y,
            52,
            28,
        );
        let point = Point::new(x, y);
        if prev.contains(point) {
            return self.dispatch_action(EditorAction::FindPrev);
        }
        if next.contains(point) {
            return self.dispatch_action(EditorAction::FindNext);
        }
        if self.find.replace_visible && rep_one.contains(point) {
            return self.dispatch_action(EditorAction::ReplaceCurrent);
        }
        if self.find.replace_visible && rep_all.contains(point) {
            return self.dispatch_action(EditorAction::ReplaceAll);
        }
        false
    }
}
impl App for EditApp<'_> {
    fn take_window_action(&mut self) -> Option<WindowAction> {
        let action = self.window_action.take();
        if action == Some(WindowAction::MaximizeToggle) {
            self.maximized = !self.maximized
        }
        action
    }
    fn close_requested(&mut self) -> bool {
        if self.active_dialog == ActiveDialog::None {
            self.quitting = true;
            self.try_close();
        }
        true
    }

    fn desktop_shortcut(&mut self, shortcut: sunlight_ui::DesktopShortcut) -> Option<bool> {
        use sunlight_ui::DesktopShortcut::*;
        if self.active_dialog != ActiveDialog::None {
            return Some(false);
        }
        match shortcut {
            NewTab => Some(self.dispatch_action(EditorAction::New)),
            CloseTab => {
                self.close_tab(self.active);
                Some(true)
            }
            NextTab | PreviousTab => {
                self.select(
                    (self.active
                        + if shortcut == NextTab {
                            1
                        } else {
                            self.count() - 1
                        })
                        % self.count(),
                );
                Some(true)
            }
            sunlight_ui::DesktopShortcut::Quit => Some(self.close_requested()),
            sunlight_ui::DesktopShortcut::NewWindow => {
                if self.active_dialog == ActiveDialog::None
                    && libc::sun_exec::launch_new_window(b"sunlight-edit", &[]).is_err()
                {
                    self.set_status_message("Could not open a new Edit window");
                    return Some(true);
                }
                Some(false)
            }
            _ => None,
        }
    }

    fn view(&mut self, canvas: &mut Canvas, theme: &Theme) {
        let light = Theme::sunlight_light();
        let theme = if self.light { &light } else { theme };
        if self.client_bounds.size() != Size::new(canvas.width, canvas.height) {
            let _ = self.set_client_bounds(canvas.width, canvas.height);
        } else {
            let _ = self.ensure_layout();
        }
        self.layout_find_panel();
        canvas.fill_rect(self.layout.root, theme.bg);
        self.draw_chrome(canvas, theme);
        self.draw_find_panel(canvas, theme);
        self.draw_editor(canvas, theme);
        self.draw_startup_error(canvas, theme);
        self.draw_status(canvas, theme);
        self.draw_editor_context_menu(canvas, theme);
        if self.find.visible {
            self.find.query.draw_context_menu(canvas, theme);
            if self.find.replace_visible {
                self.find.replace.draw_context_menu(canvas, theme)
            }
        }
        self.draw_popup_menu(canvas, theme);
        self.draw_active_dialog(canvas, theme);
    }

    fn on_ready(&mut self) -> bool {
        self.prefs = Preferences::load();
        self.initialize_document();
        true
    }

    fn update(&mut self, event: Event) -> bool {
        if matches!(event, Event::Key(_) | Event::KeyPress { pressed: true, .. }) {
            self.caret_visible = true;
            self.caret_ticks = 0;
        }
        if matches!(event, Event::Key('\n'))
            && (self.menu.is_some()
                || self.active_dialog != ActiveDialog::None
                || self.focus != FocusTarget::Editor)
        {
            return self.handle_key_press(KEY_ENTER, true, false, false);
        }
        if let Event::FocusChanged { focused } = event {
            self.focused = focused;
            if !focused {
                self.close_menu();
                self.pressed = None;
                self.last_drag = None;
            }
        }
        if self.menu.is_some() {
            match event {
                Event::Key(_) | Event::MouseDown { .. } => return false,
                Event::MouseMove { x, y } => return self.menu_move(Point::new(x, y), false),
                Event::Click { x, y } => return self.menu_move(Point::new(x, y), true),
                Event::MouseWheel { delta, .. } => {
                    return self.menu_key(if delta > 0 { KEY_DOWN } else { KEY_UP })
                }
                _ => {}
            }
        }

        match event {
            Event::Tick => {
                let mut redraw = self.syntax_pending;
                self.caret_ticks = self.caret_ticks.wrapping_add(1);
                if self.focused
                    && self.focus == FocusTarget::Editor
                    && self.active_dialog == ActiveDialog::None
                    && self.menu.is_none()
                    && !self.doc.editor.read_only
                    && self.caret_ticks % 5 == 0
                {
                    self.caret_visible = !self.caret_visible;
                    redraw = true;
                }
                if self.status_msg_ticks > 0 {
                    self.status_msg_ticks -= 1;
                    if self.status_msg_ticks == 0 {
                        self.status_center.clear();
                        redraw = true;
                    }
                }
                redraw
            }
            Event::Click { x, y } => {
                self.hover = None;
                if self.active_dialog != ActiveDialog::None {
                    if let Some(action) = self.dialog_button_hit(x, y) {
                        return self.dialog_action(action);
                    }
                    return false;
                }
                if self.doc.editor.selection.context_menu_open() {
                    return self.update_shared_editor(Event::Click { x, y });
                }
                if self.find.visible
                    && (self.find.query.context_menu_open()
                        || self.find.replace.context_menu_open())
                {
                    return self.update_find_inputs(Event::Click { x, y });
                }
                let hit = self.hit(Point::new(x, y));
                if let Some(pressed) = self.pressed.take() {
                    if hit == Some(pressed) {
                        self.activate(pressed)
                    }
                    return true;
                }
                if self.handle_find_panel_click(x, y) {
                    return true;
                }
                if self.find.visible {
                    let query_hit = self.find.query.rect.contains(Point::new(x, y));
                    let replace_hit = self.find.replace.rect.contains(Point::new(x, y));
                    self.focus = if query_hit {
                        FocusTarget::Find
                    } else if replace_hit && self.find.replace_visible {
                        FocusTarget::Replace
                    } else {
                        FocusTarget::Editor
                    };
                    self.find.focus = self.focus;
                    self.layout_find_panel();
                    if self.update_find_inputs(Event::Click { x, y }) {
                        return true;
                    }
                }
                if self.update_shared_editor(Event::Click { x, y }) {
                    return true;
                }
                false
            }
            Event::MouseDown { x, y, button } => {
                if self.active_dialog != ActiveDialog::None {
                    return false;
                }
                if button == 0
                    && !self.doc.editor.selection.context_menu_open()
                    && !self.find.query.context_menu_open()
                    && !self.find.replace.context_menu_open()
                    && self.press(Point::new(x, y), monotonic_millis())
                {
                    return true;
                }
                if self.editor_rect().contains(Point::new(x, y)) {
                    self.focus = FocusTarget::Editor;
                    self.find.focus = FocusTarget::Editor;
                }
                if self.find.visible {
                    let point = Point::new(x, y);
                    if self.find.query.rect.contains(point) {
                        self.focus = FocusTarget::Find;
                        self.find.focus = FocusTarget::Find;
                    } else if self.find.replace_visible && self.find.replace.rect.contains(point) {
                        self.focus = FocusTarget::Replace;
                        self.find.focus = FocusTarget::Replace;
                    }
                    if self.update_find_inputs(Event::MouseDown { x, y, button }) {
                        return true;
                    }
                }
                self.update_shared_editor(Event::MouseDown { x, y, button })
            }
            Event::MouseUp { x, y, button } => {
                if self.update_find_inputs(Event::MouseUp { x, y, button }) {
                    return true;
                }
                self.update_shared_editor(Event::MouseUp { x, y, button })
            }
            Event::MouseMove { x, y } => {
                if self.active_dialog != ActiveDialog::None {
                    return false;
                }
                let find_redraw = self.update_find_inputs(Event::MouseMove { x, y });
                if self.update_shared_editor(Event::MouseMove { x, y }) {
                    return true;
                }
                let hover = self.hit(Point::new(x, y));
                if hover != self.hover {
                    self.hover = hover;
                    return true;
                }
                find_redraw
            }
            Event::MouseWheel { x, y, delta } => {
                if self.active_dialog != ActiveDialog::None || self.menu.is_some() {
                    return false;
                }
                let p = Point::new(x, y);
                if self.layout.toolbar.contains(p) || self.layout.sidebar.contains(p) {
                    let i = if delta > 0 {
                        (self.active + 1).min(self.count() - 1)
                    } else {
                        self.active.saturating_sub(1)
                    };
                    self.select(i);
                    return true;
                }
                self.update_shared_editor(event)
            }
            Event::Key(ch) => self.handle_text_key(ch),
            Event::KeyPress {
                keycode,
                pressed,
                shift,
                ctrl,
                ..
            } => self.handle_key_press(keycode, pressed, shift, ctrl),
            Event::FocusChanged { focused: false }
            | Event::PointerOwnership { owned: false, .. } => {
                self.hover = None;
                let find_changed = self.update_find_inputs(event);
                find_changed | self.update_shared_editor(event)
            }
            Event::FocusChanged { focused: true } | Event::PointerOwnership { owned: true, .. } => {
                let find_changed = self.update_find_inputs(event);
                find_changed | self.update_shared_editor(event)
            }
        }
    }

    fn window_event(&mut self, event: WindowEvent) -> bool {
        let WindowEvent::Resized { width, height } = event;
        self.set_client_bounds(width, height)
    }
}

impl<'a> EditApp<'a> {
    fn dialog_initial_dir(&self) -> Option<String> {
        self.doc
            .user_path
            .and_then(path_parent_string)
            .or_else(libc::file_ops::documents)
    }

    fn dialog_suggested_name(&self) -> String {
        if let Some(path) = self.doc.user_path {
            return String::from(path.file_name());
        }
        String::from("untitled.txt")
    }

    fn dialog_default_extension(&self) -> Option<String> {
        let suggested = self.dialog_suggested_name();
        if suggested
            .rsplit('/')
            .next()
            .unwrap_or(&suggested)
            .contains('.')
        {
            None
        } else {
            Some(String::from("txt"))
        }
    }

    fn open_with_dialog(&mut self) {
        let request = DialogRequest::OpenFile(OpenFileRequest {
            title: String::from("Open File"),
            initial_dir: self.dialog_initial_dir(),
            allowed_mime_types: Vec::new(),
            allowed_extensions: Vec::new(),
            allow_multiple: false,
            show_preview: true,
            confirm_button_label: Some(String::from("Open")),
        });
        match show_dialog(&request) {
            Ok(DialogResult::FileSelected(path)) => {
                let Some(path) = PathBuf::from_str(&path) else {
                    self.set_status_message("Selected path is invalid");
                    return;
                };
                self.open_real_file(path);
            }
            Ok(DialogResult::Cancelled | DialogResult::Cancel | DialogResult::Dismissed) => {
                self.set_status_message("Open cancelled");
            }
            Ok(DialogResult::Error(message)) => self.set_status_message(&message),
            Ok(_) => self.set_status_message("Open dialog returned unexpected result"),
            Err(message) => self.set_status_message(message),
        }
    }
}
fn push_usize(out: &mut String, mut n: usize) {
    if n == 0 {
        out.push('0');
        return;
    }
    let mut digits = [0u8; 20];
    let mut len = 0usize;
    while n > 0 {
        digits[len] = b'0' + (n % 10) as u8;
        len += 1;
        n /= 10;
    }
    while len > 0 {
        len -= 1;
        out.push(digits[len] as char);
    }
}

fn push_u64(out: &mut String, mut n: u64) {
    if n == 0 {
        out.push('0');
        return;
    }
    let mut digits = [0u8; 24];
    let mut len = 0usize;
    while n > 0 {
        digits[len] = b'0' + (n % 10) as u8;
        len += 1;
        n /= 10;
    }
    while len > 0 {
        len -= 1;
        out.push(digits[len] as char);
    }
}

fn read_utf8_file(path: &[u8]) -> Result<String, &'static str> {
    let fd = libc::open(path).map_err(|_| "Could not open file")?;
    let mut out = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    loop {
        let n = libc::read(fd, &mut chunk).map_err(|_| {
            let _ = libc::close(fd);
            "Read failed"
        })?;
        if n == 0 {
            break;
        }
        if out.len() + n > MAX_FILE_BYTES {
            let _ = libc::close(fd);
            return Err("File too large");
        }
        out.extend_from_slice(&chunk[..n]);
    }
    let _ = libc::close(fd);
    String::from_utf8(out).map_err(|_| "Invalid UTF-8")
}

fn write_utf8_file(path: &[u8], data: &[u8]) -> Result<(), &'static str> {
    let fd = libc::open_with_flags(path, libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC)
        .map_err(|_| "Could not open for writing")?;
    let result = libc::write_all(fd, data);
    let closed = libc::close(fd);
    result.map_err(|_| "Write failed")?;
    closed.map_err(|_| "Close failed")
}

fn touch_empty_file(path: &[u8]) -> Result<(), &'static str> {
    write_utf8_file(path, &[])
}

fn create_temp_backing_path() -> Result<PathBuf, &'static str> {
    let pid = libc::getpid();
    let ticks = monotonic_millis();
    let mut candidates = [String::new(), String::new()];
    candidates[0].push_str("/tmp/sunedit-");
    push_u64(&mut candidates[0], pid);
    candidates[0].push('-');
    push_u64(&mut candidates[0], ticks);
    candidates[0].push_str(".txt");

    candidates[1].push_str("/root/sunedit-");
    push_u64(&mut candidates[1], pid);
    candidates[1].push('-');
    push_u64(&mut candidates[1], ticks);
    candidates[1].push_str(".txt");

    let _ = libc::mkdir_recursive(b"/tmp");
    for candidate in &candidates {
        let Some(path) = PathBuf::from_str(candidate) else {
            continue;
        };
        if touch_empty_file(path.as_bytes()).is_ok() {
            return Ok(path);
        }
    }
    Err("Could not create temporary file")
}

fn collect_argv(argc: u64, argv: *const *const u8) -> ([String; MAX_ARGC], usize) {
    let mut out = core::array::from_fn(|_| String::new());
    let mut raw = [core::ptr::null::<u8>(); MAX_ARGC];
    let count = unsafe { crt0::collect_raw_args(argc, argv, &mut raw) };
    let mut kept = 0usize;
    for i in 0..count.min(MAX_ARGC) {
        let len = unsafe { crt0::cstr_len(raw[i], PATH_LEN) };
        if len == 0 {
            continue;
        }
        let bytes = unsafe { core::slice::from_raw_parts(raw[i], len) };
        if let Ok(text) = core::str::from_utf8(bytes) {
            out[kept] = String::from(text);
            kept += 1;
        }
    }
    (out, kept)
}

fn path_parent_string(path: PathBuf) -> Option<String> {
    let text = path.as_str();
    let (parent, _) = text.rsplit_once('/')?;
    if parent.is_empty() {
        Some(String::from("/"))
    } else {
        Some(String::from(parent))
    }
}

fn show_dialog(request: &DialogRequest) -> Result<DialogResult, &'static str> {
    let cap = ensure_dialog_service().ok_or("Dialog host unavailable")?;
    let body = encode_request(request);
    let reply = call_dialog(cap, DialogMsg::SHOW_DIALOG, &body).map_err(dialog_error_message)?;
    if reply.label == DialogMsg::ERROR {
        return Err(dialog_error_message(DialogError::from_code(reply.words[0])));
    }
    let bytes = take_dialog_reply_bytes(&reply).map_err(dialog_error_message)?;
    decode_result(&bytes).map_err(dialog_error_message)
}

fn ensure_dialog_service() -> Option<CapabilityToken> {
    if let Some(cap) = nameserver_lookup("dialogd") {
        return Some(cap);
    }
    if let Some(cap) = nameserver_lookup_timeout("dialogd", 50) {
        return Some(cap);
    }
    // SunlightD owns this resident service, including crash recovery.
    // Wait for its registration without starting a competing process.
    for _ in 0..8 {
        if let Some(cap) = nameserver_lookup_timeout("dialogd", 75) {
            return Some(cap);
        }
        process_yield();
    }
    None
}

fn call_dialog(cap: CapabilityToken, label: u64, body: &[u8]) -> Result<IpcMsg, DialogError> {
    if body.len() > SHM_PAGE {
        return Err(DialogError::TooLarge);
    }
    let (ptr, token) = shm_alloc().map_err(|_| DialogError::Internal)?;
    unsafe {
        core::ptr::copy_nonoverlapping(body.as_ptr(), ptr, body.len());
    }
    let reply = ipc_call(
        cap,
        IpcMsg::with_label(label)
            .word(0, body.len() as u64)
            .with_cap(0, token),
    );
    let _ = shm_free(token);
    Ok(reply)
}

fn take_dialog_reply_bytes(reply: &IpcMsg) -> Result<Vec<u8>, DialogError> {
    let len = reply.words[1] as usize;
    let token = reply.caps[0];
    if len == 0 || len > SHM_PAGE || token == CapabilityToken::INVALID {
        return Err(DialogError::Corrupt);
    }
    let ptr = shm_map(token).map_err(|_| DialogError::Corrupt)?;
    let bytes = unsafe { core::slice::from_raw_parts(ptr, len) }.to_vec();
    let _ = shm_free(token);
    Ok(bytes)
}

fn dialog_error_message(err: DialogError) -> &'static str {
    match err {
        DialogError::BadRequest => "Bad dialog request",
        DialogError::TooLarge => "Dialog payload too large",
        DialogError::Unsupported => "Dialog type not implemented",
        DialogError::Busy => "Dialog host is busy",
        DialogError::Internal => "Dialog failed",
        DialogError::HostUnavailable => "Dialog host unavailable",
        DialogError::Corrupt => "Dialog returned invalid data",
    }
}

#[cfg(not(test))]
#[no_mangle]
pub extern "C" fn _start(argc: u64, argv: *const *const u8, envp: *const *const u8) -> ! {
    libc::env::init(envp);
    sunlight_libc::launch_trace::init_from_argv(argc, argv);
    let trace = launch_trace::current().unwrap_or(LaunchTrace::new(0, LaunchSource::Unknown, 0));
    launch_trace::log_phase_now(
        trace,
        "app=sunlight-edit",
        "app_main_started",
        Some(sunlight_ipc::getpid()),
    );

    let (args, count) = collect_argv(argc, argv);
    let search_fonts = EditorFont::default();
    let search = search_fonts.localized();
    let mut app = EditApp::new(Some(&search));
    app.pending_user_paths = args[..count]
        .iter()
        .skip(1)
        .filter(|arg| !is_ignored_launch_arg(arg))
        .filter_map(|arg| PathBuf::from_str(arg))
        .collect();

    let mut window = match Window::connect(WindowConfig {
        width: WIN_W,
        height: WIN_H,
        title: "Sunlight Edit",
        decoration: WindowDecoration::Client,
    }) {
        Some(w) => w,
        None => {
            debug_log("[EDIT] failed to connect window\n");
            loop {
                process_yield();
            }
        }
    };

    app.light = libc::env::getenv(b"SUNLIGHT_THEME") == Some("light");
    window.run(&mut app);
    ProcessExit::exit(0);
}

#[cfg(test)]
mod tests {
    use super::{EditApp, Rect, TextBuffer, WIN_H, WIN_W};
    use sunlight_ui::widgets::TextPosition;

    fn document(line_count: usize) -> TextBuffer {
        let mut text = String::new();
        for line in 0..line_count {
            if line > 0 {
                text.push('\n');
            }
            super::push_usize(&mut text, line);
        }
        TextBuffer::from_utf8(&text)
    }

    #[test]
    fn responsive_root_assigns_fill_width_and_remaining_editor_height() {
        let initial = EditApp::compute_layout(Rect::new(0, 0, WIN_W, WIN_H), false);
        let resized = EditApp::compute_layout(Rect::new(0, 0, 1120, 760), false);
        assert_eq!(initial.header.w, WIN_W);
        assert_eq!(resized.header.w, 1120);
        assert_eq!(resized.toolbar.w, 1120);
        assert_eq!(resized.editor.w, 1120);
        assert_eq!(resized.status.w, 1120);
        assert_eq!(resized.status.bottom(), resized.root.bottom());
        assert_eq!(
            resized.editor.h,
            760 - super::HEADER_H - super::TOOLBAR_H - super::STATUS_H
        );
    }

    #[test]
    fn find_panel_consumes_fixed_space_without_moving_status() {
        let root = Rect::new(0, 0, WIN_W, WIN_H);
        let hidden = EditApp::compute_layout(root, false);
        let shown = EditApp::compute_layout(root, true);
        assert_eq!(hidden.find.h, 0);
        assert_eq!(shown.find.h, super::FIND_PANEL_H);
        assert_eq!(shown.editor.h, hidden.editor.h - super::FIND_PANEL_H);
        assert_eq!(shown.status, hidden.status);
    }

    #[test]
    fn shrink_and_grow_update_live_editor_viewport() {
        let mut app = EditApp::new(None);
        let original = app.editor_rect();
        assert!(app.set_client_bounds(640, 360));
        let small = app.editor_rect();
        assert!(small.w < original.w && small.h < original.h);
        assert!(app.set_client_bounds(1180, 800));
        let large = app.editor_rect();
        assert!(large.w > original.w && large.h > original.h);
    }

    #[test]
    fn resize_clamps_scroll_without_resetting_valid_position() {
        let mut app = EditApp::new(None);
        app.doc.editor.load_text(&document(80).to_utf8_string());
        app.doc
            .editor
            .set_cursor(sunlight_ui::widgets::TextPosition { line: 40, col: 0 });
        app.doc.editor.selection.scroll_line = 35;
        assert!(app.set_client_bounds(700, 300));
        assert!(app.doc.editor.selection.scroll_line > 0);
        let preserved = app.doc.editor.selection.scroll_line;
        assert!(!app.set_client_bounds(700, 300));
        assert_eq!(app.doc.editor.selection.scroll_line, preserved);

        app.doc
            .editor
            .set_cursor(sunlight_ui::widgets::TextPosition { line: 79, col: 0 });
        app.doc.editor.selection.scroll_line = 79;
        assert!(app.set_client_bounds(1200, 900));
        let max_scroll = app
            .doc
            .editor
            .buffer()
            .line_count()
            .saturating_sub(app.visible_line_count());
        assert_eq!(app.doc.editor.selection.scroll_line, max_scroll);
    }

    #[test]
    fn resize_preserves_logical_caret_and_selection() {
        let mut app = EditApp::new(None);
        app.doc.editor.load_text(&document(30).to_utf8_string());
        app.doc
            .editor
            .set_cursor(sunlight_ui::widgets::TextPosition { line: 18, col: 1 });

        app.doc.editor.selection.anchor = Some(TextPosition { line: 2, col: 0 });
        let caret = app.doc.editor.buffer().cursor();
        let anchor = app.doc.editor.selection.anchor;
        app.set_client_bounds(520, 220);
        assert_eq!(app.doc.editor.buffer().cursor(), caret);
        assert_eq!(app.doc.editor.selection.anchor, anchor);
        assert!(app.doc.editor.buffer().cursor_line >= app.doc.editor.selection.scroll_line);
        assert!(
            app.doc.editor.buffer().cursor_line
                < app.doc.editor.selection.scroll_line + app.visible_line_count()
        );
    }

    #[test]
    fn zero_and_tiny_roots_produce_zero_content_viewports_safely() {
        for bounds in [Rect::new(0, 0, 0, 0), Rect::new(0, 0, 1, 1)] {
            let layout = EditApp::compute_layout(bounds, true);
            assert_eq!(layout.root, bounds);
            assert_eq!(layout.editor.w, bounds.w);
            assert_eq!(layout.editor.h, 0);
        }
    }

    #[test]
    fn grow_shrink_grow_layout_is_deterministic() {
        let large = Rect::new(0, 0, 1100, 760);
        let first = EditApp::compute_layout(large, false);
        let _ = EditApp::compute_layout(Rect::new(0, 0, 430, 180), false);
        assert_eq!(first, EditApp::compute_layout(large, false));
    }
}

#[cfg(test)]
mod regression {
    use super::*;
    use sunlight_ui::DesktopShortcut::*;

    fn type_text(app: &mut EditApp, text: &str) {
        for ch in text.chars() {
            assert!(app.update(Event::Key(ch)));
        }
    }

    #[test]
    fn tab_order_selection_history_and_saved_revision() {
        let mut a = EditApp::new(None);
        type_text(&mut a, "سلام");
        a.doc.editor.mark_saved();
        a.doc.editor.selection.anchor =
            Some(sunlight_edit::text_buffer::TextPosition { line: 0, col: 0 });
        type_text(&mut a, "x");
        a.append();
        type_text(&mut a, "B");
        a.append();
        type_text(&mut a, "C");
        a.desktop_shortcut(NextTab);
        assert!(a.dispatch_action(EditorAction::Undo));
        assert_eq!(a.selected_text().as_deref(), Some("سلام"));
        assert!(!a.doc.editor.dirty());
        a.desktop_shortcut(PreviousTab);
        assert_eq!(a.doc.editor.encoded(), "C");
        a.select(1);
        assert_eq!(a.doc.editor.encoded(), "B");
        a.select(0);
        assert!(a.dispatch_action(EditorAction::Redo));
        assert_eq!(a.doc.editor.encoded(), "x");
        assert!(a.doc.editor.dirty());
        a.close_tab(1);
        a.dialog_action(DialogAction::Cancel);
        assert_eq!(a.count(), 3);
        a.close_tab(1);
        a.dialog_action(DialogAction::Discard);
        assert_eq!(a.count(), 2);
        assert_eq!(a.at(0).editor.encoded(), "x");
        assert_eq!(a.at(1).editor.encoded(), "C");
        a.close_requested();
        a.dialog_action(DialogAction::Discard);
        assert!(a.active_dialog != ActiveDialog::None);
        a.dialog_action(DialogAction::Cancel);
        assert_eq!(a.doc.editor.encoded(), "x");
    }

    #[test]
    fn read_only_unicode_and_crlf() {
        let mut a = EditApp::new(None);
        let text = "درود 🌞\r\nHello\r\n";
        a.doc
            .load(text, PathBuf::from_str("/tmp/یادداشت.txt").unwrap(), true);
        assert_eq!(a.doc.label(), "یادداشت.txt");
        a.update(Event::Key('A'));
        a.handle_key_press(KEY_DELETE, true, false, false);
        assert!(!a.dispatch_action(EditorAction::Replace));
        assert_eq!(a.doc.editor.encoded(), text);
        a.run_shared_editor_command(TextCommand::SelectAll);
        assert!(a.has_selection());
        assert!(!a.doc.editor.dirty());
    }

    #[test]
    fn menu_and_csd_regions_are_exclusive() {
        let mut a = EditApp::new(None);
        let p = Point::new(54, 16);
        assert!(a.press(p, 100));
        assert_eq!(a.take_window_action(), None);
        a.update(Event::click(p.x, p.y));
        assert!(a.menu.is_some());
        a.menu_key(KEY_RIGHT);
        a.menu_key(KEY_RIGHT);
        a.menu_key(KEY_DOWN);
        a.menu_key(KEY_ENTER);
        assert!(a.light);
        assert!(a.menu.is_none());
        let title = Point::new(420, 15);
        a.press(title, 200);
        assert_eq!(a.take_window_action(), Some(WindowAction::Drag));
        a.press(title, 480);
        assert_eq!(a.take_window_action(), Some(WindowAction::MaximizeToggle));
        a.set_client_bounds(390, 260);
        assert_eq!(a.layout.sidebar.w, 0);
        a.first_menu();
        a.menu_key(KEY_UP);
        a.menu_key(KEY_ENTER);
        assert!(a.status_center.as_str().contains("Sunlight"));
        a.first_menu();
        a.update(Event::FocusChanged { focused: false });
        assert!(a.menu.is_none());
    }

    #[test]
    fn search_revisions_replacement_and_undo() {
        let fonts = EditorFont::default();
        let search = fonts.localized();
        let mut a = EditApp::new(Some(&search));
        type_text(&mut a, "ab ac ab");
        a.show_find(true);
        type_text(&mut a, "ab");
        assert_eq!(a.find.matches.len(), 2);
        a.find_next(false);
        assert_eq!(a.doc.editor.buffer().cursor_col, 8);
        a.find.replace.set_text("سلام");
        assert!(a.replace_current_match());
        assert_eq!(a.doc.editor.encoded(), "ab ac سلام");
        assert!(a.replace_all_matches());
        assert_eq!(a.doc.editor.encoded(), "سلام ac سلام");
        a.dispatch_action(EditorAction::Undo);
        assert_eq!(a.doc.editor.encoded(), "ab ac سلام");
    }

    #[test]
    fn large_file_and_bounded_history() {
        let mut a = EditApp::new(None);
        let text = "0123456789abcde\n".repeat(MAX_FILE_BYTES / 16);
        a.doc
            .load(&text, PathBuf::from_str("/tmp/large.txt").unwrap(), false);
        let end = a.doc.editor.buffer().document_end();
        a.doc.editor.set_cursor(end);
        a.ensure_cursor_visible();
        let scroll = a.doc.editor.selection.scroll_line;
        assert!(scroll > 32000);
        type_text(&mut a, "abcdefghi");
        a.append();
        assert_eq!(a.doc.editor.selection.scroll_line, 0);
        a.select(0);
        assert_eq!(a.doc.editor.selection.scroll_line, scroll);
        assert!(a.doc.editor.step(false));
        assert!(a.doc.editor.encoded().ends_with("abcdefgh"));
        for _ in 0..8 {
            assert!(a.doc.editor.step(false));
        }
        assert!(!a.doc.editor.can_step(false));
    }
}

#[cfg(all(test, target_os = "linux"))]
#[test]
#[ignore = "manual hosted release performance sample"]
fn editor_sample() {
    use std::time::Instant;
    fn timed<T>(f: impl FnOnce() -> T) -> (T, u128) {
        let t = Instant::now();
        let value = std::hint::black_box(f());
        (value, t.elapsed().as_nanos())
    }
    fn private() -> usize {
        std::fs::read_to_string("/proc/self/smaps_rollup")
            .unwrap()
            .lines()
            .filter(|s| s.starts_with("Private_"))
            .map(|s| {
                s.split_whitespace()
                    .nth(1)
                    .unwrap()
                    .parse::<usize>()
                    .unwrap()
            })
            .sum()
    }
    for size in [1024, 102400, 1048576, 10485760, 16777216] {
        let text = ("a".repeat(63) + "\n").repeat(size / 64);
        let (mut a, init) = timed(|| EditApp::new(None));
        let (_, load) = timed(|| {
            a.doc
                .load(&text, PathBuf::from_str("/sample").unwrap(), false)
        });
        let memory = private();
        let rect = a.editor_rect();
        let (_, wheel) = timed(|| {
            for _ in 0..100 {
                a.update_shared_editor(Event::MouseWheel {
                    x: rect.x + 10,
                    y: rect.y + 10,
                    delta: 1,
                });
            }
        });
        if size > 1024 {
            assert_eq!(a.doc.editor.selection.scroll_line, 300);
        }
        let mut edits = Vec::new();
        for line in [0, size / 128, size / 64] {
            a.doc
                .editor
                .set_cursor(sunlight_edit::text_buffer::TextPosition { line, col: 0 });
            let (ok, insert) = timed(|| a.update(Event::Key('x')));
            assert!(ok);
            let (_, delete) = timed(|| a.update(Event::Key('\u{8}')));
            let (ok, undo) = timed(|| a.doc.editor.step(false));
            let (redo_ok, redo) = timed(|| a.doc.editor.step(true));
            edits.push([
                insert,
                delete,
                if ok { undo } else { 0 },
                if redo_ok { redo } else { 0 },
            ]);
        }
        println!("SAMPLE [{size},{init},{load},{memory},{wheel},{edits:?}]");
    }
}

#[test]
fn editor_shortcuts_preserve_selection_across_join_and_history() {
    let mut app = EditApp::new(None);
    app.doc.editor.load_text("سلام\nabc");
    assert!(app.handle_key_press(0x4f, true, false, true));
    assert!(app.handle_key_press(KEY_LEFT, true, true, true));
    assert_eq!(app.selected_text().as_deref(), Some("abc"));
    assert!(app.handle_key_press(KEY_DELETE, true, false, false));
    assert!(app.update(Event::Key('\u{8}')));
    assert_eq!(app.doc.editor.encoded(), "سلام");
    for _ in 0..2 {
        assert!(app.handle_key_press(KEY_Z, true, false, true));
    }
    assert_eq!(app.selected_text().as_deref(), Some("abc"));
    assert!(!app.doc.editor.dirty());
    assert!(app.handle_key_press(KEY_Z, true, true, true));
    assert_eq!(app.doc.editor.encoded(), "سلام\n");
    assert!(app.handle_key_press(KEY_Y, true, false, true));
    assert_eq!(app.doc.editor.encoded(), "سلام");
}

#[test]
fn syntax_preview_status_and_history() {
    let mut a = EditApp::new(None);
    a.doc.load(
        "fn f() {}",
        PathBuf::from_str("/tmp/test.rs").unwrap(),
        false,
    );
    assert_eq!(a.doc.detected(), Language::Rust);
    let r = a.language_rect();
    let p = Point::new(r.x + 5, r.y + 4);
    assert!(a.press(p, 80));
    a.update(Event::click(p.x, p.y));
    a.menu_key(KEY_DOWN);
    a.menu_key(KEY_ENTER);
    assert_eq!(a.doc.language, Some(Language::Plain));
    a.append();
    assert_eq!(a.doc.language, None);
    a.select(0);
    assert_eq!(a.doc.language, Some(Language::Plain));
    a.dispatch_action(EditorAction::Defaults);
    assert_eq!(a.doc.detected(), Language::Rust);
    a.update(Event::Key('x'));
    let revision = a.doc.editor.revision();
    let theme = Theme::sunlight_dark();
    a.dispatch_action(EditorAction::Schemes);
    a.menu_key(KEY_DOWN);
    assert_eq!(a.scheme(&theme), SCHEMES[0]);
    a.menu_key(KEY_ESC);
    assert_eq!(a.scheme(&theme), SCHEMES[1]);
    a.dispatch_action(EditorAction::Schemes);
    a.menu_key(KEY_UP);
    a.menu_key(KEY_ENTER);
    assert_eq!(a.scheme(&theme), SCHEMES[11]);
    a.prepare_syntax(&a.scheme(&theme));
    a.dispatch_action(EditorAction::Highlight);
    a.prepare_syntax(&a.scheme(&theme));
    assert_eq!(revision, a.doc.editor.revision());
    assert!(a.doc.editor.step(false));
    assert_eq!(a.doc.editor.encoded(), "fn f() {}");
}

#[cfg(all(test, target_os = "linux"))]
#[test]
#[ignore = "hosted release viewport and typing sample"]
fn syntax_sample() {
    use std::{fs::read_to_string, time::Instant};
    fn cpu() -> u64 {
        read_to_string("/proc/thread-self/schedstat")
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap()
            .parse()
            .unwrap()
    }
    fn private() -> usize {
        read_to_string("/proc/self/smaps_rollup")
            .unwrap()
            .lines()
            .filter(|l| l.starts_with("Private_"))
            .map(|l| {
                l.split_whitespace()
                    .nth(1)
                    .unwrap()
                    .parse::<usize>()
                    .unwrap()
            })
            .sum()
    }
    let mut pixels = vec![0; 900 * 640];
    let mut canvas = Canvas::new(&mut pixels, 900, 900, 640);
    let theme = Theme::sunlight_dark();
    for size in [1024, 102400, 1048576, 10485760, 262144] {
        let text = if size == 262144 {
            "x".repeat(size)
        } else {
            format!(
                "{:<63}\n",
                "fn add(value: u32) -> u32 { value + 42 } // example"
            )
            .repeat(size / 64)
        };
        for enabled in [false, true] {
            let mut a = EditApp::new(None);
            a.prefs.disabled = !enabled;
            a.doc
                .load(&text, PathBuf::from_str("/sample.rs").unwrap(), false);
            let scheme = a.scheme(&theme);
            let t = Instant::now();
            a.prepare_syntax(&scheme);
            let initial = t.elapsed().as_nanos();
            let cache = a.doc.syntax.cache_bytes();
            a.view(&mut canvas, &theme);
            let memory = private();
            let mut edits = Vec::new();
            let mut updates = Vec::new();
            let mut frames = Vec::new();
            let start = cpu();
            for i in 0..100 {
                let t = Instant::now();
                assert!(a.update(Event::Key(if i % 2 == 0 { 'x' } else { '\u{8}' })));
                let e = t.elapsed().as_nanos();
                edits.push(e);
                a.prepare_syntax(&scheme);
                updates.push(t.elapsed().as_nanos() - e);
                a.view(&mut canvas, &theme);
                frames.push(t.elapsed().as_nanos());
            }
            let consumed = cpu() - start;
            edits.sort_unstable();
            updates.sort_unstable();
            frames.sort_unstable();
            assert_eq!(a.doc.editor.encoded(), text);
            println!(
                "SYNTAX [{size},{enabled},{initial},{cache},{memory},{},{},{},{},{consumed}]",
                edits[49], updates[49], frames[49], frames[94]
            );
        }
    }
    println!("TABLE {}", core::mem::size_of_val(&SCHEMES));
}
