# Quickstart

```sh
cargo nextest run -p waybill --test unreadable_scan_root --color never
```

To reproduce by hand:

```sh
mkdir -p /tmp/r && echo 'waybill-fixture-x==1.0' > /tmp/r/requirements.txt && chmod 000 /tmp/r
waybill sbom scan --path /tmp/r --output cyclonedx-json=/tmp/o.json; echo "status=$?"
chmod 755 /tmp/r
```

Before the change, the scan exits 0 and its document says `complete`. After it, the scan exits 1 with "--path must be a readable directory: /tmp/r (…)", and `/tmp/o.json` is not written.
