//! Workspace files and editor buffers. No UI types, so the unsaved-work rules are testable.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_HITS: usize = 200;

pub struct Doc {
    pub path: String,
    /// What was on disk when last read or written.
    saved: String,
    pub text: String,
}

impl Doc {
    pub fn dirty(&self) -> bool {
        self.text != self.saved
    }
}

pub struct Node {
    pub name: String,
    pub path: String,
    pub kind: &'static str,
    pub depth: i32,
    pub has_children: bool,
    pub expanded: bool,
}

pub struct Hit {
    pub path: String,
    /// 1-based; 0 means the file name matched.
    pub line: usize,
    /// Byte offset of the matching line in the file.
    pub offset: usize,
    pub preview: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Saved {
    Written,
    /// The file changed or disappeared on disk; nothing was written.
    Conflict,
}

pub struct Workspace {
    pub root: PathBuf,
    pub docs: Vec<Doc>,
    pub active: Option<usize>,
    expanded: HashSet<String>,
}

pub fn file_kind(path: &str) -> &'static str {
    let name = Path::new(path)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    if name == "cargo.lock" {
        return "lock";
    }
    match name.rsplit_once('.').map_or("", |(_, extension)| extension) {
        "rs" => "rust",
        "slint" => "slint",
        "md" | "markdown" => "markdown",
        "toml" => "toml",
        "json" | "jsonc" => "json",
        "ps1" | "psm1" => "powershell",
        "sh" | "bash" => "shell",
        "lock" => "lock",
        _ => "file",
    }
}

fn read_text(path: &Path) -> Result<String, String> {
    let size = fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > MAX_FILE_BYTES {
        return Err("file is larger than 2 MB".into());
    }
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    if bytes.contains(&0) {
        return Err("binary files are not supported".into());
    }
    String::from_utf8(bytes).map_err(|_| "file is not UTF-8 text".into())
}

/// Folders first, then files, each sorted by name. Unreadable entries are skipped.
fn children(directory: &Path) -> std::io::Result<Vec<(String, PathBuf, bool)>> {
    let mut list: Vec<_> = fs::read_dir(directory)?
        .filter_map(Result::ok)
        .map(|entry| {
            let path = entry.path();
            let is_dir = path.is_dir();
            (
                entry.file_name().to_string_lossy().into_owned(),
                path,
                is_dir,
            )
        })
        .collect();
    list.sort_by_key(|(name, _, is_dir)| (!is_dir, name.to_lowercase()));
    Ok(list)
}

impl Workspace {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            docs: Vec::new(),
            active: None,
            expanded: HashSet::from([String::new()]),
        }
    }

    pub fn active_doc(&self) -> Option<&Doc> {
        self.active.and_then(|index| self.docs.get(index))
    }

    pub fn has_unsaved(&self) -> bool {
        self.docs.iter().any(Doc::dirty)
    }

    fn inside(&self, path: &Path) -> bool {
        fs::canonicalize(path).is_ok_and(|resolved| resolved.starts_with(&self.root))
    }

    fn resolve(&self, relative: &str) -> Result<PathBuf, String> {
        let resolved = fs::canonicalize(self.root.join(relative)).map_err(|e| e.to_string())?;
        if resolved.starts_with(&self.root) {
            Ok(resolved)
        } else {
            Err("path is outside the workspace".into())
        }
    }

    fn relative(&self, path: &Path) -> String {
        path.strip_prefix(&self.root)
            .unwrap_or(path)
            .to_string_lossy()
            .into_owned()
    }

    pub fn toggle(&mut self, relative: &str) -> Result<(), String> {
        if !self.resolve(relative)?.is_dir() {
            return Err("not a folder".into());
        }
        if !self.expanded.remove(relative) {
            self.expanded.insert(relative.to_string());
        }
        Ok(())
    }

    pub fn tree(&self) -> Vec<Node> {
        let mut nodes = vec![Node {
            name: self
                .root
                .file_name()
                .map_or("Workspace".into(), |n| n.to_string_lossy().into_owned()),
            path: String::new(),
            kind: "directory",
            depth: 0,
            has_children: true,
            expanded: self.expanded.contains(""),
        }];
        if self.expanded.contains("") {
            self.list(&self.root, 1, &mut nodes);
        }
        nodes
    }

    fn list(&self, directory: &Path, depth: i32, nodes: &mut Vec<Node>) {
        for (name, path, is_dir) in children(directory).unwrap_or_default() {
            let relative = self.relative(&path);
            let has_children =
                is_dir && fs::read_dir(&path).is_ok_and(|mut entries| entries.next().is_some());
            let expanded = has_children && self.expanded.contains(&relative);
            nodes.push(Node {
                kind: if is_dir {
                    "directory"
                } else {
                    file_kind(&name)
                },
                name,
                path: relative,
                depth,
                has_children,
                expanded,
            });
            if expanded && self.inside(&path) {
                self.list(&path, depth + 1, nodes);
            }
        }
    }

    /// Opens or re-activates a file. A buffer without edits is re-read from disk.
    pub fn open(&mut self, relative: &str) -> Result<(), String> {
        let existing = self.docs.iter().position(|doc| doc.path == relative);
        if let Some(index) = existing {
            if !self.docs[index].dirty() {
                // A deleted file keeps its buffer; saving then reports a conflict.
                if let Ok(path) = self.resolve(relative) {
                    let text = read_text(&path)?;
                    self.docs[index].saved = text.clone();
                    self.docs[index].text = text;
                }
            }
            self.active = Some(index);
            return Ok(());
        }
        let path = self.resolve(relative)?;
        if !path.is_file() {
            return Err("not a file".into());
        }
        let text = read_text(&path)?;
        self.docs.push(Doc {
            path: relative.to_string(),
            saved: text.clone(),
            text,
        });
        self.active = Some(self.docs.len() - 1);
        Ok(())
    }

    pub fn edit(&mut self, text: &str) {
        if let Some(doc) = self.active.and_then(|index| self.docs.get_mut(index)) {
            // The text widget reports LF for typed newlines; keep the file's own style.
            doc.text = if doc.saved.contains("\r\n") {
                text.replace("\r\n", "\n").replace('\n', "\r\n")
            } else {
                text.to_string()
            };
        }
    }

    // shortcut: writes in place, not via temp file + rename; switch if crash safety is needed.
    pub fn save(&mut self, index: usize, overwrite: bool) -> Result<Saved, String> {
        let doc = self.docs.get(index).ok_or("no such tab")?;
        let mut path = self.root.join(&doc.path);
        if fs::symlink_metadata(&path).is_ok() {
            path = self.resolve(&doc.path)?;
            let unchanged =
                read_text(&path).is_ok_and(|disk| disk == doc.saved || disk == doc.text);
            if !unchanged && !overwrite {
                return Ok(Saved::Conflict);
            }
        } else if !overwrite {
            return Ok(Saved::Conflict);
        } else if !path.parent().is_some_and(|parent| self.inside(parent)) {
            return Err("its folder no longer exists in the workspace".into());
        }
        fs::write(&path, doc.text.as_bytes()).map_err(|e| e.to_string())?;
        let doc = &mut self.docs[index];
        doc.saved = doc.text.clone();
        Ok(Saved::Written)
    }

    /// Drops the buffer, edits included. Callers confirm first when it is dirty.
    pub fn close(&mut self, index: usize) {
        if index >= self.docs.len() {
            return;
        }
        self.docs.remove(index);
        self.active = match self.active {
            _ if self.docs.is_empty() => None,
            Some(active) if active > index => Some(active - 1),
            Some(active) => Some(active.min(self.docs.len() - 1)),
            None => None,
        };
    }

    /// Case-insensitive search of names and contents, skipping `.git`, `target` and links.
    // shortcut: runs on the UI thread; move to a worker if large workspaces stall.
    pub fn search(&self, query: &str) -> Vec<Hit> {
        let mut hits = Vec::new();
        let query = query.to_lowercase();
        if !query.trim().is_empty() {
            self.search_in(&self.root, &query, &mut hits);
        }
        hits
    }

    fn search_in(&self, directory: &Path, query: &str, hits: &mut Vec<Hit>) {
        for (name, path, is_dir) in children(directory).unwrap_or_default() {
            if hits.len() >= MAX_HITS {
                return;
            }
            if fs::symlink_metadata(&path).map_or(true, |m| m.is_symlink()) {
                continue;
            }
            if is_dir {
                if name != ".git" && name != "target" {
                    self.search_in(&path, query, hits);
                }
                continue;
            }
            let relative = self.relative(&path);
            if name.to_lowercase().contains(query) {
                hits.push(Hit {
                    path: relative.clone(),
                    line: 0,
                    offset: 0,
                    preview: String::new(),
                });
            }
            let Ok(text) = read_text(&path) else {
                continue;
            };
            let mut offset = 0;
            for (number, line) in text.split_inclusive('\n').enumerate() {
                if hits.len() >= MAX_HITS {
                    return;
                }
                if line.to_lowercase().contains(query) {
                    hits.push(Hit {
                        path: relative.clone(),
                        line: number + 1,
                        offset,
                        preview: line.trim().chars().take(120).collect(),
                    });
                }
                offset += line.len();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn workspace(name: &str) -> (Temp, Workspace) {
        let unique = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("rewscode-{name}-{unique}"));
        fs::create_dir_all(root.join("src/nested")).unwrap();
        fs::write(root.join("a.txt"), "one\ntwo\n").unwrap();
        fs::write(root.join("b.txt"), "b").unwrap();
        fs::write(root.join("src/nested/c.md"), "needle").unwrap();
        let root = fs::canonicalize(root).unwrap();
        (Temp(root.clone()), Workspace::new(root))
    }

    #[test]
    fn maps_common_workspace_files_to_their_icon_kinds() {
        for (path, kind) in [
            ("src/main.rs", "rust"),
            ("ui/app.slint", "slint"),
            ("README.md", "markdown"),
            ("Cargo.toml", "toml"),
            ("Cargo.lock", "lock"),
            ("settings.json", "json"),
            ("doctor.ps1", "powershell"),
            ("unknown.data", "file"),
        ] {
            assert_eq!(file_kind(path), kind, "{path}");
        }
    }

    #[test]
    fn tree_only_shows_children_of_expanded_folders() {
        let (_temp, mut ws) = workspace("tree");
        let paths = |ws: &Workspace| ws.tree().into_iter().map(|n| n.path).collect::<Vec<_>>();
        assert_eq!(paths(&ws), ["", "src", "a.txt", "b.txt"]);
        ws.toggle("src").unwrap();
        assert_eq!(paths(&ws).len(), 5);
        assert!(ws.toggle("..").is_err());
    }

    #[test]
    fn dirty_follows_the_text_and_save_refuses_to_clobber_outside_edits() {
        let (temp, mut ws) = workspace("save");
        ws.open("a.txt").unwrap();
        ws.edit("changed");
        assert!(ws.has_unsaved());
        ws.edit("one\ntwo\n");
        assert!(!ws.has_unsaved());

        ws.edit("mine");
        fs::write(temp.0.join("a.txt"), "theirs").unwrap();
        assert_eq!(ws.save(0, false), Ok(Saved::Conflict));
        assert_eq!(fs::read_to_string(temp.0.join("a.txt")).unwrap(), "theirs");
        assert_eq!(ws.save(0, true), Ok(Saved::Written));
        assert_eq!(fs::read_to_string(temp.0.join("a.txt")).unwrap(), "mine");

        fs::remove_file(temp.0.join("a.txt")).unwrap();
        assert_eq!(ws.save(0, false), Ok(Saved::Conflict));
        assert_eq!(ws.save(0, true), Ok(Saved::Written));
    }

    #[test]
    fn reopening_reloads_clean_buffers_and_keeps_edited_ones() {
        let (temp, mut ws) = workspace("reload");
        ws.open("a.txt").unwrap();
        fs::write(temp.0.join("a.txt"), "new").unwrap();
        ws.open("a.txt").unwrap();
        assert_eq!(ws.active_doc().unwrap().text, "new");
        ws.edit("edited");
        fs::write(temp.0.join("a.txt"), "newer").unwrap();
        ws.open("a.txt").unwrap();
        assert_eq!(ws.active_doc().unwrap().text, "edited");
    }

    #[test]
    fn keeps_crlf_and_rejects_binary_files() {
        let (temp, mut ws) = workspace("crlf");
        fs::write(temp.0.join("w.txt"), "a\r\nb").unwrap();
        ws.open("w.txt").unwrap();
        ws.edit("a\r\nb\nc");
        assert_eq!(ws.active_doc().unwrap().text, "a\r\nb\r\nc");
        fs::write(temp.0.join("bin"), [0u8, 1, 2]).unwrap();
        assert!(ws.open("bin").is_err());
    }

    #[test]
    fn closing_selects_a_neighbour() {
        let (_temp, mut ws) = workspace("close");
        for path in ["a.txt", "b.txt", "src/nested/c.md"] {
            ws.open(path).unwrap();
        }
        ws.open("b.txt").unwrap();
        ws.close(1);
        assert_eq!(ws.active_doc().unwrap().path, "src/nested/c.md");
        ws.close(0);
        assert_eq!(ws.active_doc().unwrap().path, "src/nested/c.md");
        ws.close(0);
        assert!(ws.active.is_none());
    }

    #[test]
    fn search_finds_names_and_lines() {
        let (_temp, ws) = workspace("search");
        let hits = ws.search("TWO");
        assert_eq!((hits[0].line, hits[0].offset), (2, 4));
        assert_eq!(ws.search("needle")[0].line, 1);
        assert_eq!(ws.search("b.txt")[0].line, 0);
        assert!(ws.search("  ").is_empty());
    }
}
