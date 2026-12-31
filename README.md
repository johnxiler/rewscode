# Rewscode

A lightweight desktop development environment built entirely with Rust and Slint. The project is
designed around a focused coding workspace with an integrated assistant.

> **Project status:** Rust/Slint desktop foundation. Rewscode is a single Rust desktop application.
> It browses the launch directory, edits text files in tabs, warns before unsaved or outside changes
> are lost, searches file names and contents, and chats with a deterministic local test provider.
> Real AI providers, a terminal and other full IDE features are not yet implemented.

Shortcuts: `Ctrl+S` save, `Ctrl+W` close tab, `Ctrl+Q` quit, `Ctrl+B` explorer, `Ctrl+Shift+F`
search, `Ctrl+J` bottom panel, `Enter` send, `Shift+Enter` new line.

## Quick start

Install Rust 1.96 or newer and the platform's native desktop build prerequisites. See
[docs/BUILD.md](docs/BUILD.md), then run from the repository root:

```powershell
cargo run
```

Run the backend tests with:

```powershell
cargo test
```

Documentation: [Build](docs/BUILD.md) · [Architecture](docs/ARCHITECTURE.md) ·
[Phases](docs/PHASES.md) · [Security](docs/SECURITY.md)

## Direction

- **Rust** owns the application, state, provider interfaces, and operating-system integration.
- **Slint** provides the native desktop UI through declarative `.slint` files.
- The initial chat provider is deterministic and offline, allowing streaming, cancellation, and
  error behavior to be exercised without model files or network access.
- Local inference and optional cloud providers will be added behind a common Rust provider API.
- Workspace filesystem operations and external command execution remain explicit and permissioned.

## Planned capabilities

- Workspace selection and settings.
- Multiple conversations and persistent local history.
- Streaming AI responses, cancellation, provider selection, and visible provider errors.
- CPU-first local model inference and user-controlled GGUF model management.
- Optional cloud adapters with clear disclosure and secure credential storage.
- Reviewable, user-approved workspace changes and constrained command execution.

These are roadmap items, not implemented features. See [docs/PHASES.md](docs/PHASES.md).

## Repository layout

```text
src/       Rust application and chat/provider logic
ui/        Slint interface
docs/      Architecture, build, phases and security documentation
scripts/   Rust toolchain checks
```

## Current status

- [x] GPL-3.0 license and initial architecture direction.
- [x] Rust chat provider contract with streaming, cancellation and errors.
- [x] Slint desktop shell and Rust callback wiring.
- [x] Workspace explorer with file-type icons, editable multi-file tabs, and interactive lower-panel tabs.
- [x] Unsaved-change protection and workspace search.
- [x] Windows debug build and backend tests (earlier version).
- [ ] Interactive desktop test on Windows.
- [ ] Workspace picker and settings.
- [ ] Local inference and optional cloud providers.
- [ ] Security, performance and release validation.

## Contributing

Keep changes small and testable. Before submitting implementation changes:

1. Explain the scope and affected modules.
2. Include build and test commands.
3. State platform assumptions and unverified behavior.
4. Do not include API keys, model files, personal data or generated build artifacts.

## License

This project is distributed under the **GNU General Public License v3.0**. See [LICENSE](LICENSE).
Third-party libraries, models, assets and integrations must be reviewed under their own licenses.
