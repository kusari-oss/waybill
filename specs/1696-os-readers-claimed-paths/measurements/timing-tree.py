"""Writes a dpkg-shaped tree: N packages, each owning F files.

Usage: python3 -I -B timing-tree.py <dir> [packages] [files-per-package]
"""
import os
import sys

root = sys.argv[1]
packages = int(sys.argv[2]) if len(sys.argv) > 2 else 5000
files = int(sys.argv[3]) if len(sys.argv) > 3 else 20
os.makedirs(os.path.join(root, "etc"), exist_ok=True)
os.makedirs(os.path.join(root, "var/lib/dpkg/info"), exist_ok=True)
with open(os.path.join(root, "etc/os-release"), "w") as f:
    f.write("ID=debian\nVERSION_ID=12\n")
status = []
for i in range(packages):
    name = f"waybill-fixture-deb-{i:05d}"
    status.append(
        f"Package: {name}\nStatus: install ok installed\nVersion: 1.0-{i}\nArchitecture: amd64\n"
        f"Maintainer: Waybill Fixture <fixture@example.invalid>\nDescription: waybill fixture\n"
    )
    d = os.path.join(root, "usr/share", name)
    os.makedirs(d, exist_ok=True)
    listing = []
    for j in range(files):
        rel = f"usr/share/{name}/file-{j:02d}.txt"
        with open(os.path.join(root, rel), "w") as f:
            f.write(f"{name} {j}\n")
        listing.append("/" + rel)
    with open(os.path.join(root, f"var/lib/dpkg/info/{name}.list"), "w") as f:
        f.write("\n".join(listing) + "\n")
with open(os.path.join(root, "var/lib/dpkg/status"), "w") as f:
    f.write("\n".join(status))
