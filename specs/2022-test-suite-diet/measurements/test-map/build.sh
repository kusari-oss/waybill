#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/env.sh"
export LLVM_PROFILE_FILE=/dev/null
cargo nextest run -p waybill --test it --no-run 2>&1 | tail -3
cargo nextest list -p waybill --test it --message-format json 2>/dev/null > "$(dirname "$0")/list.json"
echo BUILD_DONE
