# Data model: spec 2001

- `scan_cmd::RootWarningStage { BeforeRepository, AfterRepository }`; `warn_if_root_heuristic_outranked(…, repository, stage)`.
- Pass `pass:repository-root-warning` after `pass:repository-subject`.
- `scan_cmd::image_target_name(repo_tag, reference, manifest_digest)`.
