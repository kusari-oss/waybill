# Spec 2020: a scan never reads outside its root

**Feature branch**: `2020-walker-root-containment` · **Created**: 2026-12-27 · **Issue**: #2212 · **Amends**: spec 1681 FR-003

## The problem, measured

A `--path` scan of an unpacked root filesystem follows the tree's absolute symlinks onto the scanning host. For example, Debian's `var/run -> /run` reaches `/run/current-system/sw` on a nix-darwin Mac. The scan then reports host files as components of the tree.

`measurements/base-head.txt` has the figures:
- **`ruby:3.3-slim`, flattened:** main reports 711 host Go modules and 3 host npm packages.
- **`node:22-slim`:** the same 711.

Neither image contains a Go binary or a `nix/` directory.

Two causes, read from the code:
- **The shared walker** (`walk_registry/walker.rs`) canonicalizes each directory for its loop check, but never checks that the result is under the root. `walk::safe_walk` has that check (#396).
- **File symlinks:** both walkers hand on a file symlink whose target leaves the root. Readers then open it, which reads the host file. Spec 1681 FR-003 kept this for links out of the root as "pre-1681 handling".

`--image` scans are not affected: extraction rewrites an absolute link to a root-anchored one, or skips it if it escapes (#401).

## Clarifications

### Session 2026-12-27 (maintainer)

- Q: Reverse spec 1681 FR-003, so that no file outside the root is ever read? → A: **Yes.**
- Q: What should the shared walker dispatch for an absolute file link whose target, read on the host, leaves the root? → A: **The target, resolved against the root, chroot style.** Every reader then reads the scanned system's file. A file reached through such a link is seen at its target's location.

## Requirements

- **FR-001**: Neither walker descends into a directory, or dispatches a file, whose canonical path leaves the scan root.
- **FR-002**: The shared walker dispatches a file symlink in one of two ways:
  - as itself, when it resolves inside the root;
  - else as its target resolved against the root (`installed_lib::location::resolve_in_root`), when that is a regular file under the root.

  `safe_walk` skips such a link. Its target, being under the root, is walked directly.
- **FR-003**: Both walkers log each skip at debug level. The shared walker, which feeds the repository report's census, also counts each one there as `outside_root`. `safe_walk` keeps no census, so it only logs. Adding a census to it is outside this spec.
- **FR-004**: An `--image` scan, and a tree with no link out of its root, are unchanged.

## Success criteria

- **SC-001**: On both flattened images, the head reports 0 host components. Main reports 714 for `ruby:3.3-slim` and 711 for `node:22-slim`.
- **SC-002**: No committed golden changes. `make verify-local`'s corpus, fixture and quality diffs are all PASS with nothing differing. The corpus scans images with `--image`, and source trees with no out-of-root links.
