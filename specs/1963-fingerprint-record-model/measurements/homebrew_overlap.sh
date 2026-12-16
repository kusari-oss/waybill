#!/bin/sh
# Spec 1963 T006: Homebrew's Mach-O libraries against the 29 records, on the
# local macOS host, with the census probe pinned at its fixture-repository
# commit (the same script the CI census runs).
#
# Inputs: the formulae below as installed by Homebrew (versions recorded in the
# output's owner fields, from the keg paths).
# Run from the repository root:
#     sh specs/1963-fingerprint-record-model/measurements/homebrew_overlap.sh
# Writes specs/1963-fingerprint-record-model/measurements/homebrew_overlap.json.
set -eu
REV=e1b81a61f6ac1f9b50da1e723f21050546f057e3
RAW=https://raw.githubusercontent.com/kusari-sandbox/waybill-fixture-therock-sdk/$REV/census
M=specs/1963-fingerprint-record-model/measurements
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
curl -fsSL -o "$tmp/fingerprint_records.py" "$RAW/fingerprint_records.py"
curl -fsSL -o "$tmp/defined_symbols.py" "$RAW/defined_symbols.py"
C=$(brew --prefix)/Cellar
set --
for f in openssl@3 gnutls sqlite pcre2; do
  [ -d "$C/$f" ] && set -- "$@" --root "brew-$f=$C/$f"
done
python3 -I -B "$tmp/fingerprint_records.py" --records "$M/records.json" --expect macho "$@" \
  --expect-candidates brew-openssl@3 --out "$M/homebrew_overlap.json"
