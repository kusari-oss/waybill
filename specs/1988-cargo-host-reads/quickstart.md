# Quickstart: checking spec 1988

Each check runs the binary on synthetic trees; none needs the network.

## 1. The probe (SC-001, SC-002, SC-003)

```sh
bash specs/1988-cargo-host-reads/measurements/cargo-host-probe.sh target/debug/waybill <out>
```

- **Without the flag**, every row prints `dep: supplier=crates.io authors=-` and `git: licences=- C340=-`.
- **Add `--cargo-host-cache`** to the probe's directory rows (the head's probe has a row for it):
  - `warm-home` and `warm-cargo-home`: `dep: supplier=crates.io authors=Waybill Fixture Author C340={"cache":"cargo-registry-src","fields":["authors"]}`, and `git: licences=MIT C340={"cache":"cargo-git-checkout",…}`;
  - the image row: unchanged from the no-flag image row.

## 2. Whole documents

`check.py --pair A B` on the no-flag documents: empty against warm `HOME`, and empty against warm `CARGO_HOME`, in all three formats: equal. Its positive control: the empty document against the flag's: differs.

## 3. The corpora

- `scripts/corpus-diff-local.sh 32bbb97`: on this machine, `rust-ripgrep` changes only in the cargo suppliers its base run took from this machine's cache, each becoming `crates.io`, and nothing else.
- `rust-zizmor` (quality corpus), scanned without the flag with an empty and a warm `HOME`: equal.

## 4. The formats

On the probe's warm-`HOME` document with the flag (one author, no email; the test fixture's two-author case is T011's):
- **CycloneDX:** `dep.authors == [{"name": "Waybill Fixture Author"}]`, `dep.supplier.name == "crates.io"`;
- **SPDX 2.3:** `originator == "Person: Waybill Fixture Author"`, `supplier == "Organization: crates.io"`;
- **SPDX 3:** `originatedBy` names a `Person` element with that name.

The schema validators in the suite accept all three.
