#!/usr/bin/env bash
# The one check. A change is done when this passes; a Mac runs it before each commit. CI, switched off while
# development comes first, runs this script and nothing else on Windows and Linux.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo nextest run --workspace --locked
cargo deny --locked check
