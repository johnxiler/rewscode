# Build

## Requirements

- Rust 1.96 or newer, with Cargo.
- A supported desktop target and its native system linker/libraries.
- Internet access for the first Cargo build to download the pinned Slint crates.

Slint is pinned to 1.19.1 in the root Cargo manifest and compiled from `ui/app.slint` by `build.rs`.
The build requires no separate language compiler or package manager, native graphics download, or
generated service executable.

## Windows (x86-64)

Install the MSVC Rust target and Visual Studio Build Tools with the C++ desktop workload and a
Windows SDK. LLVM/Clang is not required by this Rust project.

```powershell
rustup show
winget install Microsoft.VisualStudio.2022.BuildTools --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

Open a new PowerShell terminal after installing the build tools. Check Rust with
`.\scripts\doctor.ps1`, then build and run:

```powershell
cargo run
```

## Linux and macOS

Install a current stable Rust toolchain using [rustup](https://rustup.rs), along with the native
windowing and graphics development prerequisites recommended for Slint on your distribution.
Then run:

```sh
sh scripts/doctor.sh
cargo run
```

## Tests

Run the backend unit tests and application checks from the repository root:

```sh
cargo test
cargo check
```

The current tests exercise provider output, cancellation and provider errors. A native window and
its input/accessibility behavior still require platform testing.

## Platform status

The Rust/Slint app has passed `cargo build`, `cargo check` and `cargo test` in the current Windows
environment. It has not yet been launched for interactive testing. Builds on other platforms remain
unverified; earlier implementation checks do not count as verification of Rewscode.
