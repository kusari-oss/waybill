# Data model

All of this is in process, for one scan.

## ClosureOptions

Built once in the scan command, before the scan.

| Field | From |
|---|---|
| `requested: bool` | `--nix-closure` |
| `offline: bool` | the scan's `--offline` |
| `project: PathBuf` | the root as the operator gave it (the closure has always been handed this spelling, not the canonical one) |
| `config: ClosureConfig` | `ClosureConfig::from_flags(--nix-closure-attr, --nix-closure-timeout-secs, IFD policy from --nix-allow-ifd)` |

`ClosureOptions::OFF` has `requested: false` and is used by every context built outside a scan. `ScanRequest::for_member` sets `requested: false`.

## ClosureRead

The closure read's whole result: the internal fact `nix::closure::READ` (`Rule::KeepFirst`, `to_json: None`).

| Field | Meaning (today's local in `scan_cmd`) |
|---|---|
| `result: Option<Result<ClassifiedClosure, Reason>>` | `nix_closure`. `None` means not requested; `Err` carries the C190 reason |
| `policy: Option<NixEvaluationPolicy>` | `closure_policy` (C217) |
| `ifd: Option<IfdPolicyVerified>` | `closure_ifd` |
| `system: Option<String>` | `closure_system` |

## ScanResult.nix_closure

`Option<ClosureRead>`: `None` when the cataloger did not run (the scan ran no package readers, or it is an archive member). The archive merge keeps the parent's and asserts a member's is `None`.
