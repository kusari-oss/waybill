# Mode cases (FR-001, FR-002)

**Predictions**, written before the run, in `research.md` R2:
- modes 000, 444 and 111 give an empty, `complete` document;
- mode 555 is normal;
- a readable root with an unreadable subdirectory is a partial loss and unchanged;
- an empty listable directory is not an error.

**Observed** with the base release binary (`waybill-base-1702`). Each root holds a `requirements.txt` naming one package. The probe is what listing the root and examining its first entry return, through Python's `os.listdir` and `os.lstat`, which make the same `readdir` and `lstat` calls as the walkers.

| Root | Listing | First entry | Status | Document | Components | `graph-completeness` | WARN |
|---|---|---|---|---|---|---|---|
| mode 000 | fails (permission denied) | — | 0 | written | 0 | complete | 0 |
| mode 444 | 1 entry | fails (permission denied) | 0 | written | 0 | complete | 0 |
| mode 111 | fails (permission denied) | — | 0 | written | 0 | complete | 0 |
| mode 555 (control) | 1 entry | examined | 0 | written | 1 | complete | 0 |
| readable root, its only subdirectory mode 000 | 2 entries | examined | 0 | written | 1 | complete | 0 |
| symbolic link to a mode-000 directory | fails | — | 0 | written | 0 | complete | 0 |
| empty, readable | 0 entries | n/a | 0 | written | 0 | complete | 0 |
| empty, mode 444 | 0 entries | n/a | 0 | written | 0 | complete | 0 |

**Every prediction matched.**

## What counts as unreadable (FR-002)

A root is unreadable when listing it fails, or when it lists entries and the first one cannot be examined.
- That is exactly the condition under which every case above found nothing it should have found: 000, 111 and the link fail to list, and 444 fails to examine.
- An empty directory lists zero entries; there is nothing to examine and nothing was missed, so it is scanned as before. This is true of the empty mode-444 directory too.
- A readable root with an unreadable subdirectory examines its first entry, so it passes, and stays #1864's partial loss.

**Why not more entries.** Examining one entry is enough to tell "cannot enter this directory" apart from "can". On Unix, entering a directory is one permission for all its entries. Testing more would only find per-entry losses, which are partial.
