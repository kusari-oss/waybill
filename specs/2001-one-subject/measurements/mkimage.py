# mkimage.py OUT.tar: a docker-save tarball with one Debian layer and no RepoTags.
import io, json, sys, tarfile
def add(t, name, data):
    i = tarfile.TarInfo(name); i.size = len(data); i.mode = 0o644; t.addfile(i, io.BytesIO(data))
layer = io.BytesIO()
with tarfile.open(fileobj=layer, mode="w", format=tarfile.USTAR_FORMAT) as t:
    add(t, "etc/os-release", b'NAME="Debian"\nID=debian\nVERSION_ID="12"\nVERSION_CODENAME=bookworm\n')
    add(t, "var/lib/dpkg/status", b"Package: waybill-fixture-img\nStatus: install ok installed\nVersion: 1.0\nArchitecture: amd64\nMaintainer: Fixture\n\n")
manifest = json.dumps([{"Config": "config.json", "RepoTags": None, "Layers": ["layer0/layer.tar"]}]).encode()
with tarfile.open(sys.argv[1], mode="w", format=tarfile.USTAR_FORMAT) as t:
    add(t, "manifest.json", manifest)
    add(t, "config.json", b'{"architecture":"amd64","os":"linux","rootfs":{"type":"layers","diff_ids":[]}}')
    add(t, "layer0/layer.tar", layer.getvalue())
