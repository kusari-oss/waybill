"""Spec 1970 (T018): build a tree with one synthetic gem or crate in each
location whose reach the catalogers must match, for scanning by main and the
branch. Usage: python3 -I -B reach_tree.py <empty dir>"""
import gzip, io, pathlib, sys, tarfile

root = pathlib.Path(sys.argv[1])
LOCATIONS = {
    "vendor-cache": "vendor/cache",
    "vendor-bundle": "vendor/bundle/ruby/3.3.0/cache",
    "dot-gem": ".gem/ruby/3.3.0/cache",
    "build": "build",
    "dist": "dist",
    "rbenv": ".rbenv/versions/3.3.0/lib/ruby/gems/3.3.0/cache",
    "test-fixtures": "test/fixtures",
    "deep": "/".join(f"d{i}" for i in range(18)),
    "dot-git": ".git/x",
    "dot-venv": ".venv/x",
    "node-modules": "node_modules/x",
    "target": "target/x",
}


def tar(members, mode="w"):
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode=mode) as t:
        for name, data in members:
            info = tarfile.TarInfo(name); info.size = len(data)
            t.addfile(info, io.BytesIO(data))
    return buf.getvalue()


def gem(name):
    meta = (f"--- !ruby/object:Gem::Specification\nname: {name}\nversion: !ruby/object:Gem::Version\n"
            f"  version: 1.0.0\nplatform: ruby\nlicenses:\n- MIT\n").encode()
    inner = tar([(f"{name}.gemspec", f'Gem::Specification.new do |s|\n  s.name = "{name}"\n  s.version = "1.0.0"\nend\n'.encode())])
    return tar([("metadata.gz", gzip.compress(meta)), ("data.tar.gz", gzip.compress(inner))])


def krate(name):
    top = f"{name}-1.0.0"
    return gzip.compress(tar([(f"{top}/Cargo.toml", f'[package]\nname = "{name}"\nversion = "1.0.0"\nlicense = "MIT"\n'.encode()),
                              (f"{top}/Cargo.lock", f'version = 3\n\n[[package]]\nname = "{name}-dev"\nversion = "9.9.9"\n'.encode())]))


for label, rel in LOCATIONS.items():
    d = root / rel; d.mkdir(parents=True, exist_ok=True)
    (d / f"waybill-fixture-{label}-1.0.0.gem").write_bytes(gem(f"waybill-fixture-{label}"))
(root / "waybill-fixture-top-1.0.0.crate").write_bytes(krate("waybill-fixture-top"))
d = root / ".cargo/registry/cache/index"; d.mkdir(parents=True)
(d / "waybill-fixture-dot-cargo-1.0.0.crate").write_bytes(krate("waybill-fixture-dot-cargo"))
print("built", len(LOCATIONS) + 2, "archives")
