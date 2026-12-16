#!/usr/bin/env bash
set -euo pipefail
output=${1:?usage: bash scripts/mac-notices.sh OUTPUT}
[[ "$output" == /* ]] || output="$PWD/$output"
cd "$(dirname "${BASH_SOURCE[0]}")/.."
exec python3 scripts/mac-notices.py "$output"
