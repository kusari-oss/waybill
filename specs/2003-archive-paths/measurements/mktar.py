# mktar.py OUT.tar path=content[:mode] ...  (content \n-escaped; mode octal, default 644)
import io, sys, tarfile
with tarfile.open(sys.argv[1], "w", format=tarfile.USTAR_FORMAT) as t:
    for spec in sys.argv[2:]:
        path, rest = spec.split("=", 1)
        mode = 0o644
        if rest.count(":") and rest.rsplit(":", 1)[1].isdigit() and len(rest.rsplit(":", 1)[1]) == 3:
            rest, m = rest.rsplit(":", 1); mode = int(m, 8)
        data = rest.encode().decode("unicode_escape").encode()
        i = tarfile.TarInfo(path); i.size = len(data); i.mode = mode
        t.addfile(i, io.BytesIO(data))
