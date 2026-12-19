# Dump staging's client trust config, then a copy whose signing services
# point at a dead local port. Prints the service URLs of each.
import json, sys, base64, time
from pathlib import Path
from sigstore.models import ClientTrustConfig
out = Path(sys.argv[1])
cfg = json.loads(ClientTrustConfig.staging()._inner.to_json())
(out / "staging.json").write_text(json.dumps(cfg))
sc = cfg["signingConfig"]
for k in ("caUrls", "rekorTlogUrls", "tsaUrls", "oidcUrls"):
    print("staging", k, [u["url"] for u in sc.get(k, [])])
dead = json.loads(json.dumps(cfg))
for k in ("caUrls", "rekorTlogUrls"):
    for u in dead["signingConfig"].get(k, []):
        u["url"] = "http://127.0.0.1:9"
(out / "dead.json").write_text(json.dumps(dead))
for k in ("caUrls", "rekorTlogUrls"):
    print("dead", k, [u["url"] for u in dead["signingConfig"][k]])
# An unsigned token with the claims sigstore parses (it does not verify the signature).
def b64(d): return base64.urlsafe_b64encode(json.dumps(d).encode()).rstrip(b"=").decode()
now = int(time.time())
claims = {"iss": "https://token.actions.githubusercontent.com", "aud": "sigstore",
          "sub": "repo:waybill-fixture/probe:ref:refs/heads/main", "iat": now, "exp": now + 600,
          "job_workflow_ref": "waybill-fixture/probe/.github/workflows/p.yml@refs/heads/main"}
(out / "token").write_text(b64({"alg": "RS256", "typ": "JWT"}) + "." + b64(claims) + ".c2ln")
