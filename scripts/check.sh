#!/usr/bin/env bash
# The one check. A change is done when this passes; CI runs this script and nothing else on Windows and Linux,
# and a Mac runs it before each push.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo nextest run --workspace --locked
cargo deny --locked check
