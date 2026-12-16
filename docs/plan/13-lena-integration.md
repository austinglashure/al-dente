# Leña integration

Decision D13 (2026-12-15): Leña becomes Al Dente's graph generator and store. This document says what that means, what must change in Leña first, and how Al Dente gets there without losing anything it already does. The work packages are in `phases/phase-lena.md`.

## End state

- **Leña owns generation and storage.** Language adapters (Leña's, and for now Al Dente's Clojure adapter) write facts into a Leña store (`lena-core` on MesoDB). Leña maintains the store when files change: changed or deleted files lose their old facts.
- **Al Dente owns everything above the store:** the in-memory graph, measures, craters, traces, coverage, rankings, the CLI and its JSON contract, the server and the GUI.
- **Clojure is staged.** Al Dente's own Clojure adapter (`aldente-clj`) keeps producing the Clojure facts, written into the Leña store, until Leña's Clojure adapter reaches parity (Austin's upstream PR). Then the Clojure part cuts over as well.
- **Other languages come from Leña's adapters** (Tree-sitter: JavaScript, TypeScript, Python, Ruby, PHP, Java, Bash; Rust; Go), each only after its safety audit.

## How Al Dente uses Leña

- **Linked crates** (Austin, 2026-12-15): `lena-core`, `lena-protocol` and `mesodb-core` are Cargo dependencies. `deny.toml` denies unknown git sources, so they come from crates.io releases or, during development, path dependencies on a local Leña checkout. Switching to git sources would need an explicit `deny.toml` change.
- **Adapters run as separate processes**, launched by Al Dente, never through `sh -c`: fixed argument list, working directory set to an empty directory Al Dente owns, environment cleared except what the adapter needs, timeout, output size cap. Their stdout feeds `lena-core`'s ingest.
- **Al Dente's Clojure adapter writes in-process.** Its `FactBatch` is turned into Leña facts and handed to `lena-core` directly.
- **Leña's configuration is never read from the analyzed repository.** Today `lena_core::config::Config::load` merges `<ROOT>/.lena/lena.toml`, and that file decides which adapter binaries run. Loading it would let a hostile repository choose what Al Dente executes. Al Dente builds Leña's configuration itself (see upstream item U9).
- **Nothing is written into the analyzed repository.** The Leña store and any reports live in Al Dente's cache directory, keyed as the snapshot cache is today.
- **Determinism stays Al Dente's job.** Whatever order Leña returns facts in, Al Dente sorts before it builds output.

## Model mapping

Al Dente's model (`03-graph-model.md`) is richer than Leña's UIR. The mapping uses UIR attributes where they exist and an `:aldente/*` extension namespace for the rest (upstream item U8 makes the validator accept it).

| Al Dente | Leña today | Plan |
|---|---|---|
| `Node.id` (stable, from the qualified name) | 63-bit `DefaultHasher` of the FQSN, unstable across Rust versions | U1: a specified hash. Al Dente keeps its own IDs and keys on FQSN until then. |
| `NodeKind`, `SymbolSubkind` | `:entity/type`, `:symbol/kind`; every Clojure var is a function | Map where possible; `:aldente/subkind` for the rest. |
| `unit` | none | `:aldente/unit` |
| `langs` (a `.cljc` node has two) | one `:entity/language` | `:aldente/langs`, until Leña's Clojure adapter handles `.cljc` (C3) |
| `flags`, `members` | none | `:aldente/*` |
| `loc`, `doc`, `signature` | `:location/*`, `:doc/text`, `:code/signature` | Direct. Paths must be repo-relative with forward slashes (U4). |
| `Edge` with `kind`, `certainty`, `reason`, `sites` | call-site entities with caller and callee; `:call/status` exists but is never set | Each Leña call site becomes one Al Dente site; sites group into edges by (from, to, kind). Certainty and reason come from U2. Edge kinds other than calls (references, implements, dispatches, depends) go through `:aldente/edge-kind` until UIR has them. |
| Blind spots | `@DIAG:` lines on stderr, not stored | U6 |
| Diagnostics | indexing report | Mapped into Al Dente diagnostics. |
| Literals (routes, state machines, Phase 6 and 8) | none | `:aldente/literal` entities |
| Library attribution | external stubs by namespace | `:aldente/library` on external nodes |

Certainty from Leña adapters, until they set U2's attributes themselves: an edge Leña marks resolved is `likely` with reason `lena-resolved`; anything else is `possible` with reason `name-match`. Never `certain` from a Leña adapter without U2.

## Upstream changes to Leña

Austin brings these to Leña as PRs. Leña changes land first; Al Dente work that depends on one waits for it to be merged and released.

### Needed for the multi-language cutover

- **U1. Stable, specified IDs.** A fixed hash (for example xxh3 or BLAKE3, truncated) of the FQSN, the same in every adapter, with collisions detected and reported.
- **U2. Certainty and reason on every edge**, set by every adapter, on a scale that maps onto `certain`, `likely` and `possible`. Tree-sitter's name matches are `possible`.
- **U3. Call-site identity includes the location.** Today repeated calls from one caller to one callee merge into one.
- **U4. Paths.** `:location/file` repo-relative with forward slashes on every system. No adapter follows a symlink out of the root or reads a file outside it.
- **U5. Replace-by-file indexing.** Re-indexing a changed or deleted file retracts its old facts. This is what makes Leña the maintainer rather than an accumulator.
- **U6. Blind spots as facts**: unparsed files, unresolved calls, dynamic constructs, stored in the database.
- **U7. A library API without string building.** Parameterized queries or a bulk read (all entities with their attributes), so no caller interpolates symbol names into Datalog. Errors are `Result`s; no panics on bad input.
- **U8. Extension namespace.** The validator accepts attributes in a namespace a caller declares (`:aldente/*`) instead of rejecting them.
- **U9. Configuration supplied by the caller.** `lena-core` can run with a configuration object the caller builds, reading neither `<ROOT>/.lena/lena.toml` nor `~/.lena/lena.toml`, and writing nothing (reports, store) inside the project root.

### Needed for the Clojure cutover

- **C1. clj-kondo locked down**: run with a configuration directory Leña owns, the cache off, so the analyzed repository's `.clj-kondo` configuration and hooks are never loaded (hooks are code).
- **C2. Var kinds**: `def`, `defn`, `defmacro`, `defmulti`, `defmethod`, `defprotocol`, `defrecord`, `deftype` told apart.
- **C3. ClojureScript and `.cljc`**: language from clj-kondo's `lang`, not a fixed `clj:` prefix.
- **C4. Usages outside vars** (top-level forms, `defmethod` bodies) kept, not dropped.
- **C5. Everything else `aldente-clj` resolves**: namespace requires, multimethod and protocol dispatch, higher-order flow, interop exits, keyword dispatch, dynamic holes (`04-clojure-analysis.md`). C5 can be met either by building it into Leña's adapter or by contributing `aldente-clj` to Leña as its Clojure adapter.

### Enhancement list (D14; Austin, not blocking)

Leña does these at lower fidelity today. Al Dente integrates the current behavior, labels the gap as a blind spot, and gains fidelity when an item lands. Add to this list whenever integration meets another such gap.

- **E1. TypeScript and JavaScript resolution.** Imports, exports, re-exports, barrels, path aliases, `require`; receivers with declared or constructor-inferred classes; interface dispatch; type evidence raising certainty (D11's principle); dynamic constructs as blind spots. Spec: the former WP10.2 in `phases/phase-10.md`, appendix.
- **E2. Python resolution.** Absolute and relative imports, `__init__` re-exports, `__all__`; `self` methods and overrides; type hints as evidence (never `certain`); decorators; dynamic constructs as blind spots. Spec: the former WP10.3, appendix.
- **E3. Tree-sitter ambiguity.** When a name matches several definitions, emit an edge to each (all `possible`) instead of guessing one.
- **E4. Units for other languages.** If Leña ever models packages (`package.json`, `pyproject.toml`, `go.mod`, `Cargo.toml`), Al Dente reads them; until then Al Dente's own unit discovery covers what it can.
- **E5. Java and C#.** Java: overloads (signatures in IDs), interface and abstract dispatch, annotations. C#: a Tree-sitter query.
- **E6. Rust and Go adapters.** Filled in by the WPL.4 audit.

## Clojure cutover criterion

Leña's Clojure adapter replaces `aldente-clj` when, on clj-mini, clj-rules, hostile, ring, reitit and re-frame:

- no edge `aldente-clj` produces is missing;
- no edge is more certain than `aldente-clj` says;
- every blind spot is still reported;
- the hostile fixture's safety tests pass;
- the remaining differences are written down and Austin accepts them.

## Risks

- **MesoDB at scale.** Unknown on the WP5.1 synthetic corpus (300,000 symbols, 2,000,000 edges). WPL.3 measures it before anything is built on it.
- **Dependency weight.** `mesodb-core` pulls in arrow and datafusion: build time, binary size and `cargo deny` all need checking (WPL.2).
- **Pace.** Al Dente work waits on Leña releases. Order the upstream items so the earliest Al Dente work packages unblock first (U8, U9, U7, then U1–U6).
- **Windows.** MesoDB on Windows is untested. Windows CI is non-blocking (2026-11-20), so this is recorded, not a gate.
