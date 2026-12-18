#!/usr/bin/env python3
"""Spec 1977 (research R5): what tells an Office Open XML or OpenDocument
file apart from other zip containers (NuGet packages, EPUB books, jars).

For each file: whether `[Content_Types].xml` is present, the top-level
directories, the first entry's name and (if it is `mimetype`) its text and
storage method, and whether the facts are visible in the first 1 KiB that
archive detection reads (spec 1683) or only in the central directory.

Usage: python3 -I -B office_probe.py <file> [...]
"""
import sys
import zipfile

for path in sys.argv[1:]:
    with open(path, "rb") as f:
        head = f.read(1024)
    try:
        z = zipfile.ZipFile(path)
    except zipfile.BadZipFile:
        print(f"{path}: not a zip")
        continue
    infos = z.infolist()
    names = [i.filename for i in infos]
    tops = sorted({n.split("/", 1)[0] + ("/" if "/" in n else "") for n in names})
    first = infos[0]
    mime = None
    if first.filename == "mimetype":
        mime = z.read(first).decode("ascii", "replace")
    print(f"{path.rsplit('/', 1)[-1]}: entries={len(names)} content_types={'[Content_Types].xml' in names}"
          f" first={first.filename!r} stored={first.compress_type == zipfile.ZIP_STORED} mimetype={mime!r}")
    print(f"    tops={tops[:12]}")
    print(f"    in first 1KiB: content_types={b'[Content_Types].xml' in head} mimetype_text={bool(mime) and mime.encode() in head}"
          f" central_directory_offset={z.start_dir} size={sum(1 for _ in [0]) and len(open(path,'rb').read())}")
