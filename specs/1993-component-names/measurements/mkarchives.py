# Spec 1993 (specify time): write the archive trees under OUT. They are built
# here rather than committed, since each is a binary archive.
# Usage: python3 -I mkarchives.py OUT
import gzip, io, os, sys, tarfile

OUT = sys.argv[1]
GEMFILE = b"source 'https://rubygems.org'\ngem 'waybill-fixture-dep'\n"

def tar_bytes(files, gz):
    # gzip.compress with mtime=0: tarfile's own 'w:gz' stamps the time
    # into the gzip header, so the archives' hashes would vary by run.
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode='w', format=tarfile.USTAR_FORMAT) as t:
        for name, data in files:
            info = tarfile.TarInfo(name)
            info.size = len(data)
            info.mtime = 0
            t.addfile(info, io.BytesIO(data))
    raw = buf.getvalue()
    return gzip.compress(raw, mtime=0) if gz else raw

def write(rel, data):
    target = os.path.join(OUT, rel)
    os.makedirs(os.path.dirname(target), exist_ok=True)
    with open(target, 'wb') as f:
        f.write(data)

data = tar_bytes([('Gemfile', GEMFILE)], True)
meta = gzip.compress(b"--- !ruby/object:Gem::Specification\nname: waybill-fixture-app\n"
                     b"version: !ruby/object:Gem::Version\n  version: 1.2.3\n", mtime=0)
# #1829's reproduction: a .gem holding a Gemfile, with no gemspec and no metadata.gz.
write('archive-gem-bare/pkg/waybill-fixture-app.gem', tar_bytes([('data.tar.gz', data)], False))
# Control: the same with a metadata.gz naming the gem.
write('archive-gem-meta/pkg/waybill-fixture-app.gem', tar_bytes([('metadata.gz', meta), ('data.tar.gz', data)], False))
# Two source tarballs, each with a Gemfile at its root; then a third that sorts first.
for tree in ('archive-two', 'archive-three'):
    write(f'{tree}/waybill-fixture-a-1.0.0.tar.gz', tar_bytes([('Gemfile', GEMFILE)], True))
    write(f'{tree}/waybill-fixture-b-2.0.0.tar.gz', tar_bytes([('Gemfile', GEMFILE)], True))
write('archive-three/waybill-fixture-0-0.1.0.tar.gz', tar_bytes([('Gemfile', GEMFILE)], True))
# Controls: other readers' manifests at an archive's root.
write('archive-requirements/waybill-fixture-py-1.0.0.tar.gz',
      tar_bytes([('requirements.txt', b'waybill-fixture-dep==1.0.0\n')], True))
write('archive-npm-noname/waybill-fixture-js-1.0.0.tar.gz',
      tar_bytes([('package.json', b'{"dependencies":{"waybill-fixture-dep":"1.0.0"}}\n')], True))
