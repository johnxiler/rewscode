#!/bin/sh
# Read-only check of the Rust compiler and Cargo versions.
set -eu

if ! command -v rustc >/dev/null 2>&1 || ! command -v cargo >/dev/null 2>&1; then
    echo "[missing] rustc and cargo (install with https://rustup.rs)"
    exit 1
fi

version=$(rustc --version | awk '{print $2}' | cut -d- -f1)
major=$(printf '%s' "$version" | cut -d. -f1)
minor=$(printf '%s' "$version" | cut -d. -f2)
if [ "$major" -gt 1 ] || { [ "$major" -eq 1 ] && [ "$minor" -ge 96 ]; }; then
    echo "[ok]      rust $version"
else
    echo "[missing] rust 1.96+ (found $version)"
    exit 1
fi

echo "[ok]      $(cargo --version)"
echo "Run cargo check to verify target-specific native build prerequisites."
