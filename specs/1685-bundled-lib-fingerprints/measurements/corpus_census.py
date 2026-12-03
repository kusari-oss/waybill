"""Run the probe over the public corpus, locally (spec 1685, T005).

Usage: python3 -I -B corpus_census.py <out.json>

- Source trees: every `<source-id>/<pin>/` under `~/.cache/waybill/corpus/`,
  mounted read-only, one probe root per pin labelled `corpus:<source-id>/<pin>`.
- `image-postgres16`: the harness's pinned image (linux/amd64), exported with `docker export`
  into a Docker volume (never extracted onto the host), probed as root `image-postgres16`.

The probe (`fingerprints.py`) runs in `debian:bookworm-slim` with binutils:
macOS has no `readelf`. Output is the probe's JSON, unchanged.
"""

import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
CORPUS = os.path.expanduser("~/.cache/waybill/corpus")
# The harness pin (waybill-cli/tests/corpus_harness_195/manifest.rs, image-postgres16):
# the linux/amd64 manifest digest of docker.io/library/postgres:16.
IMAGE = "docker.io/library/postgres@sha256:4c9405bdf36a7a96c5637acec4b39545681f0d2154a7b1e622890607aad6bf56"
VOLUME = "waybill-spec1685-postgres16"


def run(cmd, **kw):
    print("+", " ".join(cmd), file=sys.stderr)
    return subprocess.run(cmd, check=True, **kw)


def main(out):
    roots = []
    for sid in sorted(os.listdir(CORPUS)):
        for pin in sorted(os.listdir(os.path.join(CORPUS, sid))):
            if os.path.isdir(os.path.join(CORPUS, sid, pin)):
                roots += ["--root", f"corpus:{sid}/{pin}=/corpus/{sid}/{pin}"]

    run(["docker", "pull", "-q", "--platform", "linux/amd64", IMAGE], stdout=subprocess.DEVNULL)
    subprocess.run(["docker", "volume", "rm", "-f", VOLUME], capture_output=True)
    run(["docker", "volume", "create", VOLUME], stdout=subprocess.DEVNULL)
    cid = run(["docker", "create", "--platform", "linux/amd64", IMAGE], capture_output=True, text=True).stdout.strip()
    try:
        export = subprocess.Popen(["docker", "export", cid], stdout=subprocess.PIPE)
        run(["docker", "run", "--rm", "-i", "-v", f"{VOLUME}:/r", "debian:bookworm-slim",
             "tar", "-x", "-C", "/r"], stdin=export.stdout)
        export.stdout.close()
        if export.wait() != 0:
            raise SystemExit("docker export failed")
    finally:
        subprocess.run(["docker", "rm", "-f", cid], capture_output=True)

    probe = (
        "apt-get -qq update >/dev/null && apt-get -qq install -y binutils python3 >/dev/null 2>&1 && "
        "python3 -I -B /m/fingerprints.py --api /m/api --existing /m/existing7.json "
        f"{' '.join(roots)} --root image-postgres16=/image --out /tmp/corpus.json --jobs 8 >&2 && "
        "cat /tmp/corpus.json"
    )
    with open(out, "wb") as f:
        run(["docker", "run", "--rm", "-v", f"{HERE}:/m:ro", "-v", f"{CORPUS}:/corpus:ro",
             "-v", f"{VOLUME}:/image:ro", "debian:bookworm-slim", "sh", "-c", probe], stdout=f)
    subprocess.run(["docker", "volume", "rm", "-f", VOLUME], capture_output=True)


if __name__ == "__main__":
    main(sys.argv[1])
