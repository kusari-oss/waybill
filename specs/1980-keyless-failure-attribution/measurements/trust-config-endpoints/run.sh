#!/usr/bin/env bash
# Does sigstore sign against the endpoints a --trust-config names? (spec 1980, A3)
# Usage: run.sh <sigstore-venv> <scratch-dir>
# Expect: arms 1 and 2 get HTTP 400 from fulcio.sigstage.dev (it rejects the
# unsigned test token); arm 3 gets "connection refused" from 127.0.0.1:9.
set -u
venv="$1"; out="$2"
mkdir -p "$out" && echo "waybill-fixture control" > "$out/doc.txt"
"$venv/bin/python" -I "$(dirname "$0")/make.py" "$out" || exit 1
tok="$(cat "$out/token")"
i=0
for arm in "--staging" "--trust-config $out/staging.json" "--trust-config $out/dead.json"; do
  i=$((i + 1))
  # shellcheck disable=SC2086
  "$venv/bin/sigstore" $arm sign --overwrite --identity-token "$tok" "$out/doc.txt" > "$out/arm$i.txt" 2>&1
  echo "arm $i ($arm) exit=$?"
  grep -hoE '[0-9]{3} Client Error[^"]{0,70}|NewConnectionError\([^)]{0,90}' "$out/arm$i.txt"
done
