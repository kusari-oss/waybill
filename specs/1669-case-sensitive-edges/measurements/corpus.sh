#!/usr/bin/env bash
# corpus.sh <golden-root> <label>
set -euo pipefail; HERE=$(cd "$(dirname "$0")" && pwd); mkdir -p "$HERE/$2"
python3 -I -B "$HERE/corpus.py" "$1" "$HERE/$2/corpus.tsv"
