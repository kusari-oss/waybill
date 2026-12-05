# Scan time on the largest Go corpus target (SC-007)

Target: `go-opentelemetry` at its pinned commit (29 `go.mod` files, 669 PURLs in the CycloneDX document), from the local corpus cache.

Command, from the repository root, with the host's `go` on `PATH` and the Go module cache warm; one warm-up run discarded, then three:

```sh
/usr/bin/time -p ./target/debug/waybill --offline sbom scan --path <target> --no-deep-hash --format cyclonedx-json --output <file>
```

| Commit | Build | Runs (s) | Min | Median | Max |
|---|---|---|---|---|---|
| `9eddd9d5` (base) | debug | 1.75, 1.75, 1.77 | 1.75 | 1.75 | 1.77 |
| branch (`eca7c929` + docs) | debug | 1.72, 1.72, 1.75 | 1.72 | 1.72 | 1.75 |

(The warm-up run took 2.98 s.)

The branch's warm-up run took 2.18 s.

**SC-007:** the branch median (1.72 s) is 0.03 s below the base range's minimum (1.75 s). It is not slower; three runs each cannot show it is faster. Same machine, same session, same command.

The CycloneDX document of the first timed run on each side, with the serial number, timestamp and tool block removed, is identical (669 PURLs).
