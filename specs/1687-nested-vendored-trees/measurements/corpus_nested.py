"""Run the nested-vendored probe over the public corpus, locally (spec 1687, T003).

Usage: python3 -I -B corpus_nested.py <out-dir>

- Source trees: every `<source-id>/<pin>/` under `~/.cache/waybill/corpus/`,
  mounted read-only, one probe root per pin labelled `corpus:<source-id>/<pin>`.
- `image-postgres16`: the harness's pinned image (linux/amd64), exported with `docker export`
  into a Docker volume (never extracted onto the host), probed as root `image-postgres16`.

The probe (`nested_vendored.py`) runs in `debian:bookworm-slim` with binutils:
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
VOLUME = "waybill-spec1687-postgres16"


def run(cmd, **kw):
    print("+", " ".join(cmd), file=sys.stderr)
    return subprocess.run(cmd, check=True, **kw)


def main(out):
    os.makedirs(out, exist_ok=True)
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

    # The probe takes one root: run it over the image, then over the corpus trees.
    for label, mount, src in (("image-postgres16", "/image", VOLUME), ("corpus", "/corpus", CORPUS)):
        probe = (
            "apt-get -qq update >/dev/null && apt-get -qq install -y python3 >/dev/null 2>&1 && "
            f"python3 -I -B /m/nested_vendored.py {mount} /tmp/out.json >&2 && cat /tmp/out.json"
        )
        with open(os.path.join(out, f"{label}.json"), "wb") as f:
            run(["docker", "run", "--rm", "-v", f"{HERE}:/m:ro", "-v", f"{src}:{mount}:ro",
                 "debian:bookworm-slim", "sh", "-c", probe], stdout=f)
    subprocess.run(["docker", "volume", "rm", "-f", VOLUME], capture_output=True)


if __name__ == "__main__":
    main(sys.argv[1])
