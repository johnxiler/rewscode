# Security

Early development. **Do not use this with sensitive data.** The current app contains a local test
provider only; real model inference and cloud integrations are not implemented. It reads and writes
files in the folder it is started in.

## Current attack surface

| Item | Status |
|---|---|
| Network access at runtime | None in application code. Cargo uses the network during dependency resolution/build. |
| Filesystem | Reads and searches files under the launch directory; writes only on an explicit save. Paths resolving outside it are refused. |
| Shell commands | None are launched by the app. |
| Secrets | None are stored or read. |
| Chat provider | Fixed local test output; `fail` produces a controlled error. |
| UI/backend | In-process Rust calls; no IPC endpoint or child service. |

## Rules for later phases

- Cloud requests must be explicitly initiated and clearly identified; never silently fall back from
  local to cloud inference.
- Store credentials in the operating-system credential store, not plaintext configuration files.
- Scope filesystem operations to user-selected workspaces and permitted operations.
- Require approval for destructive file changes and command execution.
- Treat model files and downloads as untrusted input; never download or execute them without user
  action.
- Review dependencies, licenses, and platform-specific security behavior before release.

## Reporting

Report security problems privately to the repository owner. A contact method still needs to be
added here.
