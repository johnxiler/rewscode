# Phases

The roadmap tracks the Rust/Slint implementation. Legacy milestones and validation evidence do not
count toward these exits.

| Phase | Scope | Status |
|---|---|---|
| 0 | Rust + Slint toolchain and desktop foundation | In progress |
| 1 | Workspace layout and native desktop behavior | In progress |
| 2 | Chat state, provider abstraction, streaming and cancellation | In progress |
| 3 | Offline inference and model management | Not started |
| 4 | Optional cloud providers and credentials | Not started |
| 5 | Workspace explorer, editor, search and settings | Not started |
| 6 | Security hardening | Not started |
| 7 | Optimization, packaging and releases | Not started |

## Current evidence

- **0:** Root Cargo project and Slint UI exist. Windows build passes; interactive testing remains.
- **1:** The explorer shows an expandable launch-directory tree with file-type icons. Text files can
  be opened, edited, saved, and switched between editor tabs; lower panel tabs switch their views.
  Saving warns before overwriting outside changes, closing warns about unsaved files, and name and
  content search works. Checked in a Linux virtual display; Windows interactive testing and workspace
  selection remain.
- **2:** Rust unit tests cover deterministic streaming, cancellation and provider errors. UI callback
  and native-window behavior still need verification on a desktop target.

## Next

1. Launch the Slint app on Windows and verify folder expand/collapse, icons, tab switching/closing,
   editor, and save behavior.
2. Verify chat send, progressive response updates, cancellation, and visible provider errors.
3. Add a workspace picker.
4. Keep the provider API independent from Slint before adding local inference.
