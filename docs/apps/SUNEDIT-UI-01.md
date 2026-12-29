# SUNEDIT-UI-01

## Audit at f470798b3

* sunlight-edit/src/main.rs owns a single document, an optional launch path, temporary backing, UTF-8 validation (512 KiB open limit), VFS writes, native Open and Save As dialogs with overwrite confirmation, and Save/Discard/Cancel on close. New and Open replace the current document after confirmation.
* The toolbar and hamburger dispatch New, Open, Save, Save As, Find, Replace, Select All, Cut, Copy, Paste and Editor Info. Find supports previous/next and replacing one or all. Ctrl+N launches a separate process. Escape dismisses transient UI or requests close.
* sunlight-edit/src/text_buffer.rs re-exports Sunlight UI's line-oriented TextBuffer. It normalizes CRLF to LF and uses Unicode scalar columns. TextEditor and TextEditorState own editing, navigation, pointer selection, context menu, clipboard and vertical scrolling. Undo and redo are unavailable. The app supplies line numbers, search overlays, position, selection and counts. The 2 MiB bump allocator never reclaims allocations.
* Normal Display decoration surrounds a second document header and a six-button toolbar. The app builds Material glyph TGAs locally. Window::run selects the dark theme. Sun Font supplies Inter UI roles and Fira Code MonoRegular.
* rappid-rabbit/src/chrome.rs uses WindowDecoration::Client, horizon::layout_controls, HorizonPalette and draw_control. App::take_window_action passes drag, minimize, maximize toggle and close to Window::run_with. Display owns outer geometry, resize, stacking, rounded floating frames and shadows. The client owns interactive exclusion regions. The browser has its own tab and navigation targets.
