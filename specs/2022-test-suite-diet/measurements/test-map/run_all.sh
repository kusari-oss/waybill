#!/bin/bash
D="$(cd "$(dirname "$0")" && pwd)"
start=$(date +%s)
xargs -P 4 -n 1 "$D/run_one.sh" < "$D/files.txt"
echo "ALL_DONE $(( $(date +%s)-start ))s files=$(wc -l < "$D/status.tsv")"
