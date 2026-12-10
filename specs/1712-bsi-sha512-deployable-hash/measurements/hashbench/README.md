# SHA-256 vs SHA-512 probe (spec 1712)

A standalone crate, not part of the workspace, pinned to waybill's `sha2` (0.10.9). It reads the given files into memory and hashes them three ways (SHA-256, SHA-512, both in one pass), three rounds each.

Kept as `.txt` so no scan or tool mistakes it for a project in this repository. To run it, copy it outside the repository:

```
d=$(mktemp -d); mkdir "$d/src"
cp Cargo.toml.txt "$d/Cargo.toml"; cp main.rs.txt "$d/src/main.rs"
cargo build --release --offline --manifest-path "$d/Cargo.toml"
"$d/target/release/hashbench" <files…>
```

Measured 2026-12-09 on aarch64 (Apple M5 Max), over the 10 ROCm SDK libraries in `files.txt` (paths relative to the SDK root, 1,346,838,608 bytes):

```
round 0 sha256 2.413 s  532 MiB/s
round 0 sha512 1.475 s  871 MiB/s
round 0 both   3.735 s  344 MiB/s
round 1 sha256 2.304 s  558 MiB/s
round 1 sha512 1.458 s  881 MiB/s
round 1 both   3.709 s  346 MiB/s
round 2 sha256 2.288 s  561 MiB/s
round 2 sha512 1.433 s  896 MiB/s
round 2 both   3.749 s  343 MiB/s
```

Medians: SHA-256 558 MiB/s, SHA-512 881 MiB/s, both 344 MiB/s.
