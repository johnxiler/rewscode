# Architecture

The project is a single Rust desktop application. Slint defines the visual tree; Rust owns
workspace file operations, chat state, provider work, cancellation, and errors.

```text
+-----------------------------+
| ui/app.slint                |
| Slint widgets and callbacks |
+--------------+--------------+
               | generated Rust API
+--------------v--------------+
| src/main.rs, workspace.rs   |
| UI state, files and buffers |
+--------------+--------------+
               | provider interface
+--------------v--------------+
| src/chat.rs                 |
| test provider and cancel    |
+-----------------------------+
```

## Files

| File | Responsibility |
|---|---|
| `Cargo.toml` | Rust application manifest and pinned Slint dependencies |
| `build.rs` | Compile the Slint interface at build time |
| `ui/app.slint` | Desktop shell, file icons, explorer, editor tabs, panels, and chat controls |
| `src/main.rs` | Slint event loop, UI state, confirmations, and provider task |
| `src/workspace.rs` | Editor buffers, file tree, save/conflict rules and search; no UI types |
| `ui/icons/` | SVG folder and file glyphs used by the explorer and editor tabs |
| `src/chat.rs` | Provider contract, deterministic test provider and cancellation |

## UI/backend boundary

Slint callbacks pass user actions to Rust. Rust runs provider work off the UI thread and schedules
incremental UI updates through Slint's event loop. A generation counter prevents stale updates from
an earlier or cancelled request from replacing current state. Workspace browsing starts in the
process's current directory. The explorer renders a flattened tree and expands or collapses
directories on demand. File reads and saves are limited to canonical paths inside that workspace.
Open editor tabs keep the text and the last known disk contents. A tab is dirty when they differ;
closing or quitting then asks first, and saving asks before overwriting a file that changed on disk. External command
execution and workspace selection are not implemented yet. The provider interface does not depend
on Slint, so inference implementations can be tested independently.

The current `TestProvider` emits fixed response chunks, reports `test_failure` for the prompt
`fail`, and checks a cancellation token between chunks. It performs no file access or network
requests. It is scaffolding, not an AI model.

## Removed architecture

The former language-specific UI package and separate stdin/stdout IPC service have been removed.
Running the UI and backend in one Rust process avoids serialization and process-lifecycle code for
the current capabilities. A separate inference process may be reconsidered if measured resource
or reliability needs justify it.

## Planned

Persistent conversations, local inference, cloud adapters and scoped workspace capabilities remain
future work. See [PHASES.md](PHASES.md).
