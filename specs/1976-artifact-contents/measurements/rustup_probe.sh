#!/usr/bin/env bash
# Spec 1976: when does rustup reach the network for a tree's rust-toolchain.toml?
# rustup's download server is pointed at a closed port, so any network
# attempt fails visibly instead of downloading. Usage: rustup_probe.sh <scratch dir>
set -uo pipefail
P=$1; rm -rf "$P"; mkdir -p "$P"
probe() {
  name=$1; toml=$2; mkdir -p "$P/$name"; printf '%s\n' "$toml" > "$P/$name/rust-toolchain.toml"
  for auto in default 0; do
    if [ "$auto" = default ]; then
      out=$(cd "$P/$name" && RUSTUP_DIST_SERVER=http://127.0.0.1:9 RUSTUP_UPDATE_ROOT=http://127.0.0.1:9 timeout 60 cargo --version 2>&1); rc=$?
    else
      out=$(cd "$P/$name" && RUSTUP_AUTO_INSTALL=0 RUSTUP_DIST_SERVER=http://127.0.0.1:9 RUSTUP_UPDATE_ROOT=http://127.0.0.1:9 timeout 60 cargo --version 2>&1); rc=$?
    fi
    echo "$name RUSTUP_AUTO_INSTALL=$auto rc=$rc: $(echo "$out" | grep -v '^$' | tail -2 | tr '\n' ' ' | cut -c1-200)"
  done
}
rustup --version 2>/dev/null | head -1
probe installed-pin $'[toolchain]\nchannel = "1.95"'
probe missing-toolchain $'[toolchain]\nchannel = "1.94.1"'
probe missing-target $'[toolchain]\nchannel = "1.95"\ntargets = ["thumbv6m-none-eabi"]'
probe missing-component $'[toolchain]\nchannel = "1.95"\ncomponents = ["rust-docs"]'
