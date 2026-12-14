# Contract: `sbom scan --plugin <PATH>[@sha256:<HEX>]`

**[unstable]** The plugin system is not stabilized. A plugin is arbitrary code: waybill runs it with the permissions of whoever runs waybill, and it can do anything they can. waybill accepts its output as written. Run only plugins you trust completely and have verified yourself. See `docs/reference/cataloger-documents.md#trust`.

**Form:**
- repeatable, one plugin per occurrence, for `--path` and `--image` scans;
- `--plugin-timeout-secs <N>` (default 300, at least 1) is the budget for every plugin;
- no environment variable.

**How it runs.** Each plugin runs once, in the order named, after the scan root exists and before any cataloger:
- the program is the named file, resolved against the working directory (never `PATH`);
- `argv[1]` is the scan root;
- stdin carries `{"schema":"waybill-plugin-context/v1","root":…,"scan_mode":"path"|"image","offline":…}`, then end of file;
- the environment and working directory are waybill's, and its stderr is waybill's.

Before it runs, stderr says: `running plugin <path> (sha256 <hex>) with your permissions, unsandboxed; its output is accepted as written`.

**Its stdout** is read as one cataloger document and handled exactly as `--import-catalogers` handles a file, with C326 recording the plugin's digest.

| Situation | Behaviour |
|---|---|
| with `--no-package-db` | refused before anything runs, exit 1 |
| `@sha256:` suffix not 64 hex digits | refused before anything runs, exit 1 |
| path missing, or a directory | refused, exit 1, naming it |
| pin mismatch | refused before the plugin runs, exit 1, naming both digests |
| not executable, or cannot be run | exit 1, naming it, with the system's reason |
| non-zero exit | exit 1, naming it and its status |
| past the budget | the plugin is stopped; exit 1, naming it and the budget |
| more than 64 MiB on stdout | the plugin is stopped; exit 1 |
| a document spec 1958 would refuse | exit 1, with spec 1958's message, prefixed `--plugin: <path>:` |
| two plugins, or a plugin and a file, with one cataloger id | exit 1, naming both |

**In every refusal or failure:** no SBOM and no dump directory are written.

**Not applied:** archive members' scans.

**Without the option:** every SBOM is byte-identical to before.

# Change: `--dump-catalogers <DIR>`

The directory is created when the first document is written, at the end of a successful scan. A scan that fails no longer leaves an empty one. A path that exists and is not a directory is still refused before the scan.
