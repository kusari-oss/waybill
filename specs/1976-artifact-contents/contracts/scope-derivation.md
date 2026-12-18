# Contract: per-document cargo scope (R5, R6)

**Input:**
- the starting points (roots);
- the document's components and relationships (typed per R4, with `provenance.source`);
- the proc-macro marks;
- the applied configurations' sets.

**Output:** for each reached `pkg:cargo` component, a scope (Runtime | Build | Development), plus the `proc-macro` and `outside-configuration` sets.

**Edges** are any `is_dependency()` relationship. The walk drops the `cross-ecosystem-bridge*` and `nix-build-graph` data types, as `is_declared_edge` does.

**The edge's kind:**
- `DependsOn` and `OptionalDependsOn` are normal;
- `BuildDependsOn` is build;
- `DevDependsOn` and `TestDependsOn` are development;
- an edge into a proc-macro crate is build, whatever its type.

**Lockfile context** (R6):
- **Entering** through an edge whose `provenance.source` is a lockfile sets the context to it.
- **Leaving** a node requires the edge to have no lockfile, or the context's lockfile.
- **A main module** resets the context to its own lockfile (`LockScopes::of`).
- **A root** starts with its own lockfile, or with none (follow everything).

**Order:**
1. **Runtime:** reached from a root through normal edges alone.
2. **Build:** reached through a build edge (or a proc-macro), and not Runtime. Proc-macro-only components are listed in `proc_macro`.
3. **Development:** reached through a dev edge, and neither of the above.

**A configured root** (configuration applied for that crate) contributes its cargo sets instead of walking its own edges: image, proc-macro, build and dev. The walk does not continue from those sets' members for that root: cargo's sets are already closed. Other roots walk as usual, so a crate another root reaches through its own edges keeps that scope.

**Outside the configuration:** reached by the same walk with no configuration applied, and not reached with them.

**Properties the tests pin:**
- **Determinism:** the result is independent of component and relationship order.
- **Equivalence on today's documents:** whole-document results equal the reader's scopes on every committed fixture, except where T002 predicts a difference (checked by T024) (#2020's three defects, proc-macros).
- **No configuration means no change** from the unconfigured walk.
