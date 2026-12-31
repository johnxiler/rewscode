mod chat;
mod workspace;

slint::include_modules!();

use chat::{CancellationToken, ChatError, TestProvider};
use slint::{CloseRequestResponse, Model, ModelRc, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
use std::time::Duration;
use workspace::{Saved, Workspace, file_kind};

/// The question currently shown in the confirmation bar.
#[derive(Clone, Copy)]
enum Pending {
    Close(usize),
    Overwrite(usize),
    Quit,
}

struct App {
    workspace: RefCell<Workspace>,
    pending: Cell<Option<Pending>>,
    messages: Rc<VecModel<ChatMessage>>,
    log: Rc<VecModel<SharedString>>,
    problems: Rc<VecModel<SharedString>>,
}

impl App {
    fn info(&self, window: &MainWindow, message: &str) {
        window.set_status(message.into());
        self.log.push(message.into());
        if self.log.row_count() > 500 {
            self.log.remove(0);
        }
    }

    fn error(&self, window: &MainWindow, message: &str) {
        self.info(window, message);
        self.problems.push(message.into());
        if self.problems.row_count() > 200 {
            self.problems.remove(0);
        }
        window.set_problem_count(self.problems.row_count() as i32);
    }

    fn refresh_tree(&self, window: &MainWindow) {
        let entries: Vec<WorkspaceEntry> = self
            .workspace
            .borrow()
            .tree()
            .into_iter()
            .map(|node| WorkspaceEntry {
                name: node.name.into(),
                path: node.path.into(),
                kind: node.kind.into(),
                depth: node.depth,
                has_children: node.has_children,
                expanded: node.expanded,
            })
            .collect();
        window.set_entries(ModelRc::new(VecModel::from(entries)));
    }

    fn refresh_tabs(&self, window: &MainWindow) {
        let workspace = self.workspace.borrow();
        let tabs: Vec<EditorTab> = workspace
            .docs
            .iter()
            .map(|doc| EditorTab {
                path: doc.path.as_str().into(),
                label: Path::new(&doc.path)
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .as_ref()
                    .into(),
                kind: file_kind(&doc.path).into(),
                dirty: doc.dirty(),
            })
            .collect();
        window.set_open_tabs(ModelRc::new(VecModel::from(tabs)));
    }

    /// Loads the active buffer into a fresh editor, so undo never crosses files.
    fn show_active(&self, window: &MainWindow, cursor: usize) {
        let (path, text) = self
            .workspace
            .borrow()
            .active_doc()
            .map(|doc| (doc.path.clone(), doc.text.clone()))
            .unwrap_or_default();
        window.set_active_file(path.into());
        window.set_editor_text(text.into());
        window.set_editor_cursor(cursor as i32);
        let epoch = window.get_editor_epoch().row_data(0).unwrap_or(0) + 1;
        window.set_editor_epoch(ModelRc::new(VecModel::from(vec![epoch])));
        self.refresh_tabs(window);
    }

    fn ask(&self, window: &MainWindow, pending: Pending) {
        let workspace = self.workspace.borrow();
        let name = |index: usize| {
            workspace
                .docs
                .get(index)
                .map_or("", |doc| doc.path.as_str())
        };
        let (question, yes, no) = match pending {
            Pending::Close(index) => (
                format!("{} has unsaved changes.", name(index)),
                "Save",
                "Discard",
            ),
            Pending::Overwrite(index) => (
                format!("{} changed or was deleted on disk.", name(index)),
                "Overwrite",
                "Discard my edits",
            ),
            Pending::Quit => (
                "You have unsaved files.".to_string(),
                "Save all and quit",
                "Quit without saving",
            ),
        };
        self.pending.set(Some(pending));
        window.set_confirm_yes(yes.into());
        window.set_confirm_no(no.into());
        window.set_confirm_text(question.into());
    }

    /// Returns true only if the file was written.
    fn save(&self, window: &MainWindow, index: usize, overwrite: bool) -> bool {
        let result = self.workspace.borrow_mut().save(index, overwrite);
        self.refresh_tabs(window);
        match result {
            Ok(Saved::Written) => {
                self.refresh_tree(window);
                let path = self.workspace.borrow().docs[index].path.clone();
                self.info(window, &format!("Saved {path}"));
                true
            }
            Ok(Saved::Conflict) => {
                self.ask(window, Pending::Overwrite(index));
                false
            }
            Err(error) => {
                self.error(window, &format!("Could not save: {error}"));
                false
            }
        }
    }

    fn open(&self, window: &MainWindow, path: &str, cursor: usize) {
        let result = self.workspace.borrow_mut().open(path);
        match result {
            Ok(()) => {
                self.show_active(window, cursor);
                self.info(window, &format!("Editing {path}"));
            }
            Err(error) => self.error(window, &format!("Could not open {path}: {error}")),
        }
    }

    fn close(&self, window: &MainWindow, index: usize) {
        self.workspace.borrow_mut().close(index);
        self.show_active(window, 0);
    }

    /// Returns true when it is safe to quit now.
    fn can_quit(&self, window: &MainWindow) -> bool {
        if !self.workspace.borrow().has_unsaved() {
            return true;
        }
        self.ask(window, Pending::Quit);
        false
    }

    fn answer(&self, window: &MainWindow, choice: i32) {
        window.set_confirm_text(SharedString::default());
        let Some(pending) = self.pending.take() else {
            return;
        };
        match (pending, choice) {
            (Pending::Close(index), 0) => {
                if self.save(window, index, false) {
                    self.close(window, index);
                }
            }
            (Pending::Close(index), 1) => self.close(window, index),
            (Pending::Overwrite(index), 0) => {
                self.save(window, index, true);
            }
            (Pending::Overwrite(index), 1) => {
                let path = self
                    .workspace
                    .borrow()
                    .docs
                    .get(index)
                    .map(|d| d.path.clone());
                self.workspace.borrow_mut().close(index);
                self.show_active(window, 0);
                if let Some(path) = path
                    && self.workspace.borrow().root.join(&path).exists()
                {
                    self.open(window, &path, 0);
                }
            }
            (Pending::Quit, 0) => {
                let count = self.workspace.borrow().docs.len();
                for index in 0..count {
                    let dirty = self.workspace.borrow().docs[index].dirty();
                    if dirty && !self.save(window, index, false) {
                        return;
                    }
                }
                let _ = slint::quit_event_loop();
            }
            (Pending::Quit, 1) => {
                let _ = slint::quit_event_loop();
            }
            _ => {}
        }
    }

    fn set_reply(&self, text: Option<&str>, note: Option<&str>) {
        let last = self.messages.row_count().wrapping_sub(1);
        if let Some(mut message) = self.messages.row_data(last) {
            if let Some(text) = text {
                message.text = text.into();
            }
            if let Some(note) = note {
                message.note = note.into();
            }
            self.messages.set_row_data(last, message);
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::current_dir().and_then(std::fs::canonicalize)?;
    let window = MainWindow::new()?;
    let app = Rc::new(App {
        workspace: RefCell::new(Workspace::new(root)),
        pending: Cell::new(None),
        messages: Rc::default(),
        log: Rc::default(),
        problems: Rc::default(),
    });
    window.set_messages(app.messages.clone().into());
    window.set_output(app.log.clone().into());
    window.set_problems(app.problems.clone().into());
    app.refresh_tree(&window);
    app.info(&window, "Ready");

    macro_rules! on {
        ($setter:ident, |$app:ident, $window:ident $(, $arg:ident)*| $body:block) => {{
            let $app = Rc::clone(&app);
            let weak = window.as_weak();
            window.$setter(move |$($arg),*| {
                if let Some($window) = weak.upgrade() $body
            });
        }};
    }

    on!(on_toggle_directory, |app, window, path| {
        let result = app.workspace.borrow_mut().toggle(&path);
        match result {
            Ok(()) => app.refresh_tree(&window),
            Err(error) => app.error(&window, &format!("Could not open folder: {error}")),
        }
    });
    on!(on_refresh, |app, window| {
        app.refresh_tree(&window);
        app.info(&window, "Explorer refreshed");
    });
    on!(on_open_entry, |app, window, path| {
        app.open(&window, &path, 0);
    });
    on!(on_open_hit, |app, window, path, offset| {
        app.open(&window, &path, offset.max(0) as usize);
    });
    on!(on_search, |app, window, query| {
        let hits: Vec<SearchHit> = app
            .workspace
            .borrow()
            .search(&query)
            .into_iter()
            .map(|hit| SearchHit {
                label: if hit.line == 0 {
                    hit.path.clone().into()
                } else {
                    format!("{}:{}", hit.path, hit.line).into()
                },
                path: hit.path.into(),
                offset: hit.offset as i32,
                preview: hit.preview.into(),
            })
            .collect();
        app.info(&window, &format!("{} search results", hits.len()));
        window.set_hits(ModelRc::new(VecModel::from(hits)));
    });
    on!(on_editor_changed, |app, window, text| {
        let was_dirty = app.workspace.borrow().active_doc().map(|doc| doc.dirty());
        app.workspace.borrow_mut().edit(&text);
        window.set_editor_text(text);
        // Rebuild the tabs only when the unsaved marker changes.
        if was_dirty != app.workspace.borrow().active_doc().map(|doc| doc.dirty()) {
            app.refresh_tabs(&window);
        }
    });
    on!(on_save_file, |app, window| {
        let active = app.workspace.borrow().active;
        if let Some(index) = active {
            app.save(&window, index, false);
        }
    });
    on!(on_close_tab, |app, window, path| {
        // An empty path means "the active tab" (menu and Ctrl+W).
        let found = {
            let workspace = app.workspace.borrow();
            let index = if path.is_empty() {
                workspace.active
            } else {
                workspace
                    .docs
                    .iter()
                    .position(|doc| doc.path == path.as_str())
            };
            index.map(|index| (index, workspace.docs[index].dirty()))
        };
        match found {
            Some((index, true)) => app.ask(&window, Pending::Close(index)),
            Some((index, false)) => app.close(&window, index),
            None => {}
        }
    });
    on!(on_confirm, |app, window, choice| {
        app.answer(&window, choice);
    });
    on!(on_quit, |app, window| {
        if app.can_quit(&window) {
            let _ = slint::quit_event_loop();
        }
    });

    {
        let app = Rc::clone(&app);
        let weak = window.as_weak();
        window
            .window()
            .on_close_requested(move || match weak.upgrade() {
                Some(window) if !app.can_quit(&window) => CloseRequestResponse::KeepWindowShown,
                _ => CloseRequestResponse::HideWindow,
            });
    }

    // Every new, cancelled or cleared request bumps this; stale worker updates are dropped.
    let generation = Arc::new(AtomicU64::new(0));
    let cancel = Rc::new(RefCell::new(None::<CancellationToken>));
    let stop = {
        let generation = Arc::clone(&generation);
        let cancel = Rc::clone(&cancel);
        move || {
            generation.fetch_add(1, Ordering::SeqCst);
            if let Some(token) = cancel.borrow_mut().take() {
                token.cancel();
            }
        }
    };
    {
        let stop = stop.clone();
        on!(on_cancel_message, |app, window| {
            if window.get_busy() {
                stop();
                app.set_reply(None, Some("Cancelled"));
                window.set_busy(false);
                app.info(&window, "Reply cancelled");
            }
        });
    }
    on!(on_new_chat, |app, window| {
        stop();
        app.messages.set_vec(Vec::new());
        window.set_busy(false);
        app.info(&window, "New chat");
    });

    // The worker thread cannot hold the `Rc` app, so it reaches it through a callback.
    on!(on_reply, |app, window, text, note, done| {
        app.set_reply(Some(&text), Some(&note));
        if done {
            window.set_busy(false);
            if note.is_empty() {
                app.info(&window, "Reply complete");
            } else {
                app.error(&window, &note);
            }
        }
    });

    {
        let app = Rc::clone(&app);
        let weak = window.as_weak();
        window.on_send_message(move |prompt| {
            let Some(window) = weak.upgrade() else {
                return;
            };
            let prompt = prompt.trim().to_string();
            if prompt.is_empty() || window.get_busy() {
                return;
            }
            app.messages.push(ChatMessage {
                from_user: true,
                text: prompt.as_str().into(),
                note: SharedString::default(),
            });
            app.messages.push(ChatMessage::default());
            window.set_prompt(SharedString::default());
            window.set_busy(true);
            app.info(&window, "Generating...");

            let current = generation.fetch_add(1, Ordering::SeqCst) + 1;
            let token = CancellationToken::default();
            *cancel.borrow_mut() = Some(token.clone());
            let generation = Arc::clone(&generation);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let send = |text: String, note: &'static str, done: bool| {
                    let generation = Arc::clone(&generation);
                    let result = weak.upgrade_in_event_loop(move |window| {
                        if generation.load(Ordering::SeqCst) == current {
                            window.invoke_reply(text.into(), note.into(), done);
                        }
                    });
                    if let Err(error) = result {
                        eprintln!("Could not update chat response: {error}");
                    }
                };
                let mut response = String::new();
                let result =
                    TestProvider::new(Duration::from_millis(55)).stream(&prompt, &token, |chunk| {
                        response.push_str(chunk);
                        send(response.clone(), "", false);
                    });
                let note = match result {
                    Ok(()) => "",
                    Err(ChatError::Cancelled) => "Cancelled",
                    Err(ChatError::TestFailure) => "Error: test_failure",
                };
                send(response, note, true);
            });
        });
    }

    window.run()?;
    Ok(())
}
