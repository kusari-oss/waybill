# Spec 1961 R3/R4: crypto packages in Go binaries, measured

Probe: `go-probe/probe.py` (finds Go's function table by its header magic and lists the packages its function names belong to). Programs: `go-probe/{none,blank,sha,tls}` and `go-probe/old/sha`, built by `go-probe/build.sh` with go1.27.3 (darwin/arm64 host), `CGO_ENABLED=0`, `-trimpath`, and `-ldflags="-s -w"` for the stripped builds.

## Stripping and platforms

| Program | Linux ELF | macOS Mach-O | Windows PE | stripped = unstripped |
|---|---|---|---|---|
| none (fmt only) | 0 crypto packages | 0 | 0 | yes |
| blank (`_ "crypto/md5"`) | 19 (2 public) | 19 (2 public) | 19 (2 public) | yes |
| sha (`sha256.Sum256`) | 19 (2 public) | 19 (2 public) | 19 (2 public) | yes |
| tls (`tls.Config{}` only) | 75 (18 public) | 74 (17 public) | 75 (18 public) | yes |

The header is found once in every binary, at the same offset stripped and unstripped. Function names survive `-s -w`.

## Older Go releases (Linux, stripped, the sha program)

| Toolchain | Header magic | Layout | Public crypto packages |
|---|---|---|---|
| go1.16.15 | `0xFFFFFFFA` | no `textStart` field | `crypto/sha256` |
| go1.18.10 | `0xFFFFFFF0` | with `textStart` | `crypto/sha256` |
| go1.20.14 | `0xFFFFFFF1` | with `textStart` | `crypto/cipher`, `crypto/sha256` |

Binaries from Go 1.2–1.15 use another table (`0xFFFFFFFB`) whose names are reached through the function table, not a separate name table; not measured, not read (a counted coverage gap).

## What "linked" includes

- **Go's FIPS module is linked by any crypto use.** `sha256.Sum256` alone links `crypto/internal/fips140/{aes, aes/gcm, drbg, hmac, sha256, sha3, sha512}` and more. Only public packages reflect the program's use; `crypto/internal/*` and other `internal` packages are ignored.
- **A TLS config alone links everything TLS supports:** `crypto/{ecdh, ecdsa, hpke, md5, mlkem, rand, rsa, sha1, sha256, sha3, sha512, tls, x509, x509/pkix}` and `vendor/golang.org/x/crypto/{chacha20poly1305, cryptobyte}`. The code is in the binary, which is what "linked" says, and why it ranks below "used".
- **The standard library's vendored x/crypto** appears as `vendor/golang.org/x/crypto/...`; its provider is the standard library.
- **Generic packages:** `crypto/fips140` (blank, sha) and `crypto/cipher` (go1.20 sha) name no algorithm.

## Test fixtures and corpus (2026-12-15)

- The fixture repository's `go/binaries/{hello,stripped-hello}-linux-amd64` and `hello-darwin-arm64` (go1.26.1, module `example.com/simple`) link TLS: 17–18 public packages each. 5 test files scan them. With `--cbom` opt-in (decided at plan), none of their documents changes.
- Corpus targets with Go source (cached): `go-opentelemetry` imports `crypto/tls` (22 files), `crypto/x509` (16), `crypto/x509/pkix`, `crypto/rand`, `crypto/elliptic`, `crypto/ecdsa` (2 each), production files only, `vendor/` excluded. The other three cached Go trees import none. `image-postgres16`'s `gosu` was not probed (the image is not cached locally).

## Go 1.27 public crypto packages (`go list std`)

`crypto`, `crypto/aes`, `crypto/cipher`, `crypto/des`, `crypto/dsa`, `crypto/ecdh`, `crypto/ecdsa`, `crypto/ed25519`, `crypto/elliptic`, `crypto/fips140`, `crypto/hkdf`, `crypto/hmac`, `crypto/hpke`, `crypto/md5`, `crypto/mldsa`, `crypto/mlkem`, `crypto/mlkem/mlkemtest`, `crypto/pbkdf2`, `crypto/rand`, `crypto/rc4`, `crypto/rsa`, `crypto/sha1`, `crypto/sha256`, `crypto/sha3`, `crypto/sha512`, `crypto/subtle`, `crypto/tls`, `crypto/x509`, `crypto/x509/pkix`.
