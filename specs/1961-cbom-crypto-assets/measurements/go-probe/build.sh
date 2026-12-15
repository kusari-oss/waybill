#!/bin/sh
# Spec 1961 R3: build the probe programs for three platforms, stripped and not,
# plus a SHA-256 program with Go 1.16, 1.18 and 1.20 (GOTOOLCHAIN downloads).
# Run from this directory; outputs go to bin/ (ignored).
set -e
mkdir -p bin
for p in none blank sha tls; do
  for t in linux/amd64 darwin/arm64 windows/amd64; do
    os=${t%/*}; ar=${t#*/}; ext=; [ "$os" = windows ] && ext=.exe
    GOOS=$os GOARCH=$ar CGO_ENABLED=0 go build -trimpath -o "bin/$p-$os$ext" "./$p"
    GOOS=$os GOARCH=$ar CGO_ENABLED=0 go build -trimpath -ldflags="-s -w" -o "bin/$p-$os-stripped$ext" "./$p"
  done
done
cd old
for v in 1.16.15 1.18.10 1.20.14; do
  GOTOOLCHAIN=go$v GOFLAGS=-mod=mod GOOS=linux GOARCH=amd64 CGO_ENABLED=0 go build -trimpath -ldflags="-s -w" -o "../bin/old-sha-go$v" ./sha
done
