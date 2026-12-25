# The cost of reading the checkout on every checkout scan (D5)

Measured on this branch with `RUST_LOG=info`, from waybill's own `source checkout` log line (`ms`, `files_hashed`), 3 runs each, `--offline --no-deep-hash --root-name <target>`, each run with a fresh `HOME`:

| Target | files hashed | ms, runs 1–3 | median |
|---|---|---|---|
| `python-pytorch` | 21,622 | 1382, 904, 902 | 904 |
| `go-kubernetes` | 31,295 | 1674, 1416, 1422 | 1422 |
| `ruby-rails` | 4,854 | 287, 222, 221 | 222 |

For scale only: in spec 2009's quality run, a single run each, those whole scans took 7 and 5 s (pytorch), 21 and 22 s (kubernetes), 2 and 1 s (rails). Before this spec, only a scan whose subject would be the placeholder paid this.
