mod chat;

slint::include_modules!();

use chat::{CancellationToken, ChatError, TestProvider};
use slint::{ModelRc, SharedString, VecModel};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};
use std::time::Duration;

struct Workspace {
    root: PathBuf,
    open_files: Vec<String>,
    buffers: HashMap<String, String>,
    dirty_files: HashSet<String>,
    expanded_dirs: HashSet<String>,
}

fn file_kind(path: &str) -> &'static str {
    let name = Path::new(path)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    match name.as_str() {
        "cargo.toml" => "toml",
        "cargo.lock" => "lock",
        _ => match Path::new(&name)
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .as_ref()
        {
            "rs" => "rust",
            "slint" => "slint",
            "md" | "markdown" => "markdown",
            "toml" => "toml",
            "json" | "jsonc" => "json",
            "ps1" | "psm1" => "powershell",
            "sh" | "bash" => "shell",
            "lock" => "lock",
            _ => "file",
        },
    }
}

fn refresh_editor_tabs(window: &MainWindow, workspace: &Workspace) {
    let tabs: Vec<EditorTab> = workspace
        .open_files
        .iter()
        .map(|path| EditorTab {
            path: path.clone().into(),
            label: Path::new(path)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
                .into(),
            kind: file_kind(path).into(),
            dirty: workspace.dirty_files.contains(path),
        })
        .collect();
    window.set_open_tabs(ModelRc::new(VecModel::from(tabs)));
}

fn directory_has_entries(path: &Path) -> Result<bool, String> {
    let mut entries = fs::read_dir(path)
        .map_err(|error| format!("Could not inspect folder {}: {error}", path.display()))?;
    match entries.next() {
        Some(Ok(_)) => Ok(true),
        Some(Err(error)) => Err(format!(
            "Could not inspect folder {}: {error}",
            path.display()
        )),
        None => Ok(false),
    }
}

fn collect_directory_entries(
    root: &Path,
    directory: &Path,
    depth: i32,
    expanded_dirs: &HashSet<String>,
    output: &mut Vec<WorkspaceEntry>,
) -> Result<(), String> {
    let mut directories = Vec::new();
    let mut files = Vec::new();
    for entry in fs::read_dir(directory)
        .map_err(|error| format!("Could not list folder {}: {error}", directory.display()))?
    {
        let entry = entry.map_err(|error| {
            format!(
                "Could not read an entry in {}: {error}",
                directory.display()
            )
        })?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        let relative_path = path
            .strip_prefix(root)
            .map_err(|error| format!("Could not resolve workspace path for {name}: {error}"))?
            .to_string_lossy()
            .into_owned();
        let is_directory = entry
            .file_type()
            .map_err(|error| format!("Could not inspect {name}: {error}"))?
            .is_dir();
        if is_directory {
            let has_children = directory_has_entries(&path)?;
            directories.push((
                WorkspaceEntry {
                    name: name.into(),
                    path: relative_path.clone().into(),
                    kind: "directory".into(),
                    depth,
                    has_children,
                    expanded: expanded_dirs.contains(&relative_path),
                },
                path,
                relative_path,
                has_children,
            ));
        } else {
            files.push(WorkspaceEntry {
                name: name.clone().into(),
                path: relative_path.into(),
                kind: file_kind(&name).into(),
                depth,
                has_children: false,
                expanded: false,
            });
        }
    }
    directories.sort_by_key(|(entry, _, _, _)| entry.name.to_lowercase());
    files.sort_by_key(|entry| entry.name.to_lowercase());
    for (entry, path, relative_path, has_children) in directories {
        output.push(entry);
        if has_children && expanded_dirs.contains(&relative_path) {
            collect_directory_entries(root, &path, depth + 1, expanded_dirs, output)?;
        }
    }
    output.extend(files);
    Ok(())
}

fn workspace_entries(
    root: &Path,
    expanded_dirs: &HashSet<String>,
) -> Result<Vec<WorkspaceEntry>, String> {
    let root_name = root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Workspace".to_string());
    let root_has_children = directory_has_entries(root)?;
    let mut entries = vec![WorkspaceEntry {
        name: root_name.into(),
        path: SharedString::default(),
        kind: "directory".into(),
        depth: 0,
        has_children: root_has_children,
        expanded: expanded_dirs.contains(""),
    }];
    if root_has_children && expanded_dirs.contains("") {
        collect_directory_entries(root, root, 1, expanded_dirs, &mut entries)?;
    }
    Ok(entries)
}

fn refresh_entries(window: &MainWindow, workspace: &Workspace) -> Result<(), String> {
    let entries = workspace_entries(&workspace.root, &workspace.expanded_dirs)?;
    window.set_entries(ModelRc::new(VecModel::from(entries)));
    Ok(())
}

fn is_within_workspace(root: &Path, path: &Path) -> bool {
    path.starts_with(root)
}

fn main() -> Result<(), slint::PlatformError> {
    let window = MainWindow::new()?;
    let root = std::env::current_dir()
        .and_then(fs::canonicalize)
        .map_err(|error| {
            eprintln!("Could not determine workspace directory: {error}");
            error.to_string()
        })?;
    let workspace = Arc::new(Mutex::new(Workspace {
        expanded_dirs: HashSet::from([String::new()]),
        root,
        open_files: Vec::new(),
        buffers: HashMap::new(),
        dirty_files: HashSet::new(),
    }));
    match workspace.lock() {
        Ok(workspace) => {
            if let Err(error) = refresh_entries(&window, &workspace) {
                eprintln!("{error}");
                window.set_status(error.into());
            }
        }
        Err(error) => {
            eprintln!("Could not initialize workspace: {error}");
            window.set_status("Workspace unavailable: internal state error".into());
        }
    }
    let request_id = Arc::new(AtomicU64::new(0));
    let active_cancel = Arc::new(Mutex::new(None::<CancellationToken>));

    {
        let window_weak = window.as_weak();
        let workspace = Arc::clone(&workspace);
        window.on_toggle_directory(move |path| {
            let Some(window) = window_weak.upgrade() else {
                return;
            };
            let mut workspace = match workspace.lock() {
                Ok(workspace) => workspace,
                Err(error) => {
                    eprintln!("Could not expand workspace folder: {error}");
                    window.set_status("Could not expand folder: internal state error".into());
                    return;
                }
            };
            let folder_path = workspace.root.join(path.as_str());
            match fs::canonicalize(&folder_path) {
                Ok(path) if is_within_workspace(&workspace.root, &path) && path.is_dir() => {}
                Ok(_) => {
                    window
                        .set_status("Folder is outside the workspace or is not a directory".into());
                    return;
                }
                Err(error) => {
                    eprintln!(
                        "Could not resolve folder {}: {error}",
                        folder_path.display()
                    );
                    window.set_status(format!("Could not expand folder: {error}").into());
                    return;
                }
            }
            let path = path.to_string();
            let is_expanded = if workspace.expanded_dirs.remove(&path) {
                false
            } else {
                workspace.expanded_dirs.insert(path);
                true
            };
            match refresh_entries(&window, &workspace) {
                Ok(()) => window.set_status(if is_expanded {
                    "Folder expanded".into()
                } else {
                    "Folder collapsed".into()
                }),
                Err(error) => {
                    eprintln!("{error}");
                    window.set_status(error.into());
                }
            }
        });
    }

    {
        let window_weak = window.as_weak();
        let workspace = Arc::clone(&workspace);
        window.on_open_entry(move |entry_path| {
            let Some(window) = window_weak.upgrade() else {
                return;
            };
            let mut workspace = match workspace.lock() {
                Ok(workspace) => workspace,
                Err(error) => {
                    eprintln!("Could not open workspace entry: {error}");
                    window.set_status("Could not open entry: internal state error".into());
                    return;
                }
            };
            let selected_path = workspace.root.join(entry_path.as_str());
            let resolved_path = match fs::canonicalize(&selected_path) {
                Ok(path) if is_within_workspace(&workspace.root, &path) => path,
                Ok(_) => {
                    window.set_status("Entry is outside the workspace".into());
                    return;
                }
                Err(error) => {
                    eprintln!("Could not open {}: {error}", selected_path.display());
                    window.set_status(format!("Could not open entry: {error}").into());
                    return;
                }
            };
            if !resolved_path.is_file() {
                window.set_status("Selected entry is not a file".into());
                return;
            }
            let relative_path = match resolved_path.strip_prefix(&workspace.root) {
                Ok(path) => path.to_string_lossy().into_owned(),
                Err(error) => {
                    eprintln!("Could not resolve workspace-relative file path: {error}");
                    window.set_status("Could not open file outside the workspace".into());
                    return;
                }
            };
            let contents = match workspace.buffers.get(&relative_path) {
                Some(contents) => contents.clone(),
                None => match fs::read_to_string(&resolved_path) {
                    Ok(contents) => contents,
                    Err(error) => {
                        eprintln!("Could not read {}: {error}", resolved_path.display());
                        window.set_status(format!("Could not read file: {error}").into());
                        return;
                    }
                },
            };
            workspace
                .buffers
                .insert(relative_path.clone(), contents.clone());
            if !workspace.open_files.contains(&relative_path) {
                workspace.open_files.push(relative_path.clone());
            }
            window.set_active_file(relative_path.into());
            window.set_editor_text(contents.into());
            refresh_editor_tabs(&window, &workspace);
            window.set_status("File opened".into());
        });
    }

    {
        let window_weak = window.as_weak();
        let workspace = Arc::clone(&workspace);
        window.on_activate_tab(move |path| {
            let Some(window) = window_weak.upgrade() else {
                return;
            };
            let workspace = match workspace.lock() {
                Ok(workspace) => workspace,
                Err(error) => {
                    eprintln!("Could not switch editor tab: {error}");
                    window.set_status("Could not switch tab: internal state error".into());
                    return;
                }
            };
            if let Some(contents) = workspace.buffers.get(path.as_str()) {
                window.set_active_file(path.clone());
                window.set_editor_text(contents.clone().into());
                window.set_status(format!("Editing {}", path).into());
            } else {
                window.set_status("Could not switch tab: file buffer not found".into());
            }
        });
    }

    {
        let window_weak = window.as_weak();
        let workspace = Arc::clone(&workspace);
        window.on_editor_changed(move |path, contents| {
            let Some(window) = window_weak.upgrade() else {
                return;
            };
            let mut workspace = match workspace.lock() {
                Ok(workspace) => workspace,
                Err(error) => {
                    eprintln!("Could not update editor buffer: {error}");
                    window.set_status("Could not update editor: internal state error".into());
                    return;
                }
            };
            let path = path.to_string();
            if !workspace.open_files.contains(&path) {
                return;
            }
            workspace.buffers.insert(path.clone(), contents.to_string());
            workspace.dirty_files.insert(path);
            refresh_editor_tabs(&window, &workspace);
        });
    }

    {
        let window_weak = window.as_weak();
        let workspace = Arc::clone(&workspace);
        window.on_close_tab(move |path| {
            let Some(window) = window_weak.upgrade() else {
                return;
            };
            let mut workspace = match workspace.lock() {
                Ok(workspace) => workspace,
                Err(error) => {
                    eprintln!("Could not close editor tab: {error}");
                    window.set_status("Could not close tab: internal state error".into());
                    return;
                }
            };
            if workspace.dirty_files.contains(path.as_str()) {
                window.set_status("Save this file before closing its tab".into());
                return;
            }
            workspace
                .open_files
                .retain(|open_path| open_path != path.as_str());
            workspace.buffers.remove(path.as_str());
            let active_file = window.get_active_file();
            if active_file == path {
                if let Some(next_path) = workspace.open_files.last() {
                    if let Some(contents) = workspace.buffers.get(next_path) {
                        window.set_active_file(next_path.clone().into());
                        window.set_editor_text(contents.clone().into());
                    }
                } else {
                    window.set_active_file(SharedString::default());
                    window.set_editor_text(SharedString::default());
                }
            }
            refresh_editor_tabs(&window, &workspace);
            window.set_status("Tab closed".into());
        });
    }

    {
        let window_weak = window.as_weak();
        let workspace = Arc::clone(&workspace);
        window.on_save_file(move |active_file, contents| {
            let Some(window) = window_weak.upgrade() else {
                return;
            };
            let mut workspace = match workspace.lock() {
                Ok(workspace) => workspace,
                Err(error) => {
                    eprintln!("Could not save workspace file: {error}");
                    window.set_status("Could not save file: internal state error".into());
                    return;
                }
            };
            let requested_path = workspace.root.join(active_file.as_str());
            match fs::canonicalize(&requested_path) {
                Ok(path) if is_within_workspace(&workspace.root, &path) && path.is_file() => {
                    match fs::write(&path, contents.as_bytes()) {
                        Ok(()) => {
                            workspace
                                .buffers
                                .insert(active_file.to_string(), contents.to_string());
                            workspace.dirty_files.remove(active_file.as_str());
                            refresh_editor_tabs(&window, &workspace);
                            window.set_status("File saved".into());
                        }
                        Err(error) => {
                            eprintln!("Could not save {}: {error}", path.display());
                            window.set_status(format!("Could not save file: {error}").into());
                        }
                    }
                }
                Ok(_) => {
                    window.set_status("Save path is outside the workspace or not a file".into())
                }
                Err(error) => {
                    eprintln!("Could not resolve {}: {error}", requested_path.display());
                    window.set_status(format!("Could not save file: {error}").into());
                }
            }
        });
    }

    {
        let window_weak = window.as_weak();
        let request_id = Arc::clone(&request_id);
        let active_cancel = Arc::clone(&active_cancel);
        window.on_send_message(move |prompt| {
            let prompt = prompt.to_string();
            if prompt.trim().is_empty() {
                return;
            }
            let transcript = if let Some(window) = window_weak.upgrade() {
                if window.get_busy() {
                    return;
                }
                let transcript = format!(
                    "{}You: {}\n\nAssistant: ",
                    window.get_transcript(),
                    prompt.trim()
                );
                window.set_transcript(transcript.clone().into());
                window.set_prompt(SharedString::default());
                window.set_response(SharedString::default());
                window.set_busy(true);
                window.set_status("Generating...".into());
                transcript
            } else {
                return;
            };

            let current_id = request_id.fetch_add(1, Ordering::SeqCst) + 1;
            let cancellation = CancellationToken::default();
            match active_cancel.lock() {
                Ok(mut active) => *active = Some(cancellation.clone()),
                Err(error) => {
                    eprintln!("Could not store active chat cancellation token: {error}");
                    request_id.fetch_add(1, Ordering::SeqCst);
                    if let Some(window) = window_weak.upgrade() {
                        window.set_busy(false);
                        window.set_transcript(
                            format!("{transcript}[Error: internal state]\n\n").into(),
                        );
                        window.set_status("Chat unavailable: internal state error".into());
                    }
                    return;
                }
            }

            let request_id = Arc::clone(&request_id);
            let active_cancel = Arc::clone(&active_cancel);
            let window_weak = window_weak.clone();
            std::thread::spawn(move || {
                let mut response = String::new();
                let result = TestProvider::new(Duration::from_millis(55)).stream(
                    &prompt,
                    &cancellation,
                    |chunk| {
                        response.push_str(chunk);
                        let response_update = SharedString::from(response.as_str());
                        let request_id = Arc::clone(&request_id);
                        let window_weak = window_weak.clone();
                        if let Err(error) = slint::invoke_from_event_loop(move || {
                            if request_id.load(Ordering::SeqCst) == current_id {
                                if let Some(window) = window_weak.upgrade() {
                                    window.set_response(response_update);
                                }
                            }
                        }) {
                            eprintln!("Could not update chat response: {error}");
                        }
                    },
                );

                let request_id = Arc::clone(&request_id);
                let active_cancel = Arc::clone(&active_cancel);
                let window_weak = window_weak.clone();
                let transcript = transcript.clone();
                let final_response = response;
                if let Err(error) = slint::invoke_from_event_loop(move || {
                    if request_id.load(Ordering::SeqCst) != current_id {
                        return;
                    }
                    if let Some(window) = window_weak.upgrade() {
                        match result {
                            Ok(()) => {
                                window.set_transcript(
                                    format!("{transcript}{final_response}\n\n").into(),
                                );
                                window.set_status("Ready".into());
                            }
                            Err(ChatError::Cancelled) => {
                                window
                                    .set_transcript(format!("{transcript}[Cancelled]\n\n").into());
                                window.set_status("Cancelled".into());
                            }
                            Err(ChatError::TestFailure) => {
                                window.set_transcript(
                                    format!("{transcript}[Error: test_failure]\n\n").into(),
                                );
                                window.set_status("Error: test_failure".into());
                            }
                        }
                        window.set_response(SharedString::default());
                        window.set_busy(false);
                    }
                    match active_cancel.lock() {
                        Ok(mut active) => *active = None,
                        Err(error) => {
                            eprintln!("Could not clear active chat cancellation token: {error}");
                            if let Some(window) = window_weak.upgrade() {
                                window.set_status("Chat state cleanup failed".into());
                            }
                        }
                    }
                }) {
                    eprintln!("Could not finish chat response: {error}");
                }
            });
        });
    }

    {
        let request_id = Arc::clone(&request_id);
        let active_cancel = Arc::clone(&active_cancel);
        let window_weak = window.as_weak();
        window.on_cancel_message(move || match active_cancel.lock() {
            Ok(mut active) => {
                if let Some(token) = active.take() {
                    token.cancel();
                }
                request_id.fetch_add(1, Ordering::SeqCst);
                if let Some(window) = window_weak.upgrade() {
                    window.set_transcript(
                        format!("{}[Cancelled]\n\n", window.get_transcript()).into(),
                    );
                    window.set_busy(false);
                    window.set_response(SharedString::default());
                    window.set_status("Cancelled".into());
                }
            }
            Err(error) => {
                eprintln!("Could not cancel active chat request: {error}");
                if let Some(window) = window_weak.upgrade() {
                    window.set_status("Cancellation failed: internal state error".into());
                }
            }
        });
    }

    window.run()
}

#[cfg(test)]
mod tests {
    use super::{file_kind, workspace_entries};
    use std::{collections::HashSet, fs, time::SystemTime};

    #[test]
    fn maps_common_workspace_files_to_their_icon_kinds() {
        assert_eq!(file_kind("src/main.rs"), "rust");
        assert_eq!(file_kind("ui/app.slint"), "slint");
        assert_eq!(file_kind("README.md"), "markdown");
        assert_eq!(file_kind("Cargo.toml"), "toml");
        assert_eq!(file_kind("Cargo.lock"), "lock");
        assert_eq!(file_kind("settings.json"), "json");
        assert_eq!(file_kind("doctor.ps1"), "powershell");
        assert_eq!(file_kind("unknown.data"), "file");
    }

    #[test]
    fn workspace_tree_only_shows_children_of_expanded_folders() {
        let unique = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("rewscode-tree-{}-{unique}", std::process::id()));
        fs::create_dir_all(root.join("src/nested")).unwrap();
        fs::write(root.join("Cargo.toml"), "").unwrap();
        fs::write(root.join("src/main.rs"), "").unwrap();
        fs::write(root.join("src/nested/readme.md"), "").unwrap();

        let expanded_root = HashSet::from([String::new()]);
        let collapsed = workspace_entries(&root, &expanded_root).unwrap();
        let collapsed_paths: Vec<_> = collapsed
            .iter()
            .map(|entry| entry.path.to_string())
            .collect();
        assert_eq!(collapsed_paths, ["", "src", "Cargo.toml"]);
        assert!(collapsed[1].has_children);
        assert!(!collapsed[1].expanded);

        let expanded_src = HashSet::from([String::new(), "src".to_string()]);
        let expanded = workspace_entries(&root, &expanded_src).unwrap();
        let nested = expanded
            .iter()
            .find(|entry| entry.name == "nested")
            .unwrap();
        assert_eq!(nested.depth, 2);
        assert!(nested.has_children);
        assert!(!expanded.iter().any(|entry| entry.name == "readme.md"));

        fs::remove_dir_all(root).unwrap();
    }
}
