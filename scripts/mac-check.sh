#!/usr/bin/env bash
# Run local macOS checks without contacting providers or requesting permission.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$root"

case "$(uname -s)" in
  Darwin) ;;
  *) echo "mac-check.sh must run on macOS." >&2; exit 1 ;;
esac

export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
cargo fmt --check
cargo clippy --release --locked --all-targets -- -D warnings
cargo test --release --locked
cargo test --release --locked --example plot
"$root/scripts/mac-build.sh" --smoke
