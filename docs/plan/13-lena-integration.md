# Leña integration

Decision D13 (2026-12-15): Leña becomes Al Dente's graph generator and store. This document says what that means, what must change in Leña first, and how Al Dente gets there without losing anything it already does. The work packages are in `phases/phase-lena.md`.

## End state

- **Leña owns generation and storage.** Language adapters (Leña's, and for now Al Dente's Clojure adapter) write facts into a Leña store (`lena-core` on MesoDB). Leña maintains the store when files change: changed or deleted files lose their old facts.
- **Al Dente owns everything above the store:** the in-memory graph, measures, craters, traces, coverage, rankings, the CLI and its JSON contract, the server and the GUI.
- **Clojure is staged.** Al Dente's own Clojure adapter (`aldente-clj`) keeps producing the Clojure facts, written into the Leña store, until Leña's Clojure adapter reaches parity (Austin's upstream PR). Then the Clojure part cuts over as well.
- **Other languages come from Leña's adapters** (Tree-sitter: JavaScript, TypeScript, Python, Ruby, PHP, Java, Bash; Rust; Go), each only after its safety audit.

## How Al Dente uses Leña

- **Linked crates** (Austin, 2026-12-15): `lena-core`, `lena-protocol` and `mesodb-core` are Cargo dependencies. `deny.toml` denies unknown git sources, so they come from crates.io releases or, during development, path dependencies on a local Leña checkout. Switching to git sources would need an explicit `deny.toml` change.
- **Adapters run as separate processes**, launched by Al Dente, never through `sh -c`: fixed argument list, working directory set to an empty directory Al Dente owns, environment cleared except what the adapter needs, timeout, output size cap. Their stdout is read directly and mapped to Al Dente's model; the finished graph is written to the Leña store once. (Planned through `lena-core`'s ingest; changed 2026-12-29, because a store write costs 45 s and about 4 GB at the test standard, and that way needs two. Revisit when incremental indexing starts, WPL.8.)
- **Al Dente's Clojure adapter writes in-process.** Its `FactBatch` is turned into Leña facts and handed to `lena-core` directly.
- **Leña's configuration is never read from the analyzed repository.** Today `lena_core::config::Config::load` merges `<ROOT>/.lena/lena.toml`, and that file decides which adapter binaries run. Loading it would let a hostile repository choose what Al Dente executes. Al Dente builds Leña's configuration itself (see upstream item U9).
- **Nothing is written into the analyzed repository.** The Leña store and any reports live in Al Dente's cache directory, keyed as the snapshot cache is today.
- **Determinism stays Al Dente's job.** Whatever order Leña returns facts in, Al Dente sorts before it builds output.

## Model mapping

Al Dente's model (`03-graph-model.md`) is richer than Leña's UIR. The mapping uses UIR attributes where they exist and an `:aldente/*` extension namespace for the rest (today MesoDB accepts it untyped through its on-the-fly schema; upstream item U8 makes it declared and checked).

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

Certainty from Leña adapters, until they set U2's attributes themselves: every call is `possible` with reason `name-match`, because the adapters do not say which calls they resolved and which they guessed. Never `certain` from a Leña adapter without U2.

## Upstream changes to Leña

**Status at Leña 0.3.0 (2026-12-28, D16).** The definitions below are the originals. The current order of PRs and what blocks is in `PROGRESS.md`.

| Item | Status |
|---|---|
| U1, U3, U7, U10 | done |
| U4 | done when the caller gives a `--manifest` |
| U5 | built, but re-indexing a file drops the callee of calls to it from unchanged files; **blocks incremental indexing** |
| U2, U6, U8 | not done; not blocking |
| U9 | not done (S1 and S2 reproduce); deferred. The library reads no configuration |
| U11 (new) | the Rust adapter looks for `Cargo.toml` above the root; deferred |
| U12 (new) | `lena index` and the adapters' own walks follow symlinks, no size cap; deferred. A `--manifest` avoids it |
| C1 | not done; deferred. Confirmed: a project's `:lint-as` changes the output, and `.clj-kondo/.cache` is written into the project |
| C2–C5 | not done |

Austin brings these to Leña as PRs. Ready-to-file specs for U7–U10 are in `14-lena-upstream-specs.md`. Leña changes land first; Al Dente work that depends on one waits for it to be merged and released.

### Needed for the multi-language cutover

- **U1. Stable, specified IDs.** A fixed hash (for example xxh3 or BLAKE3, truncated) of the FQSN, the same in every adapter, with collisions detected and reported.
- **U2. Certainty and reason on every edge**, set by every adapter, on a scale that maps onto `certain`, `likely` and `possible`. Tree-sitter's name matches are `possible`.
- **U3. Call-site identity includes the location.** Today repeated calls from one caller to one callee merge into one.
- **U4. Paths.** `:location/file` repo-relative with forward slashes on every system. No adapter follows a symlink out of the root or reads a file outside it.
- **U5. Replace-by-file indexing.** Re-indexing a changed or deleted file retracts its old facts. This is what makes Leña the maintainer rather than an accumulator.
- **U6. Blind spots as facts**: unparsed files, unresolved calls, dynamic constructs, stored in the database.
- **U7. A library API without string building.** Parameterized queries or a bulk read (all entities with their attributes), so no caller interpolates symbol names into Datalog. Errors are `Result`s; no panics on bad input.
- **U8. Declared extension attributes.** The caller declares its `:aldente/*` attributes with types; undeclared attributes are rejected instead of created on the fly (MesoDB's default today); the validator lets declared non-symbol entity types (blind spots, units, literals) through. Spec in `14-lena-upstream-specs.md`.
- **U10. File list supplied by the caller.** Adapters accept the list of files to analyze (stdin or an argument file) instead of walking a directory. Al Dente's walker already enforces the safety rules (inside the root, no symlinks, size caps, ignore rules), so this one change closes WPL.4's symlink, loop and huge-file findings for every adapter at once. Emitted paths are then the repo-relative paths given.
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
- **E3. Tree-sitter ambiguity.** When a name matches several definitions, emit an edge to each (all `possible`) instead of guessing one. As of 0.3.0 such a call points at an entity that is never defined, unless one definition is in the same file: 48% of calls in Python's standard library (180,650 of 377,752). Al Dente keeps them on an `(ambiguous)` or `(unresolved)` node with the name read from the source. **The most valuable item on this list.**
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

- **MesoDB at scale.** Measured in WPL.3: at the test standard (D15) only peak memory while writing misses its budget; at the torture sizes load, write and memory all miss (Phase 9).
- **Dependency weight.** `mesodb-core` pulls in arrow and datafusion: build time, binary size and `cargo deny` all need checking (WPL.2).
- **Pace.** Al Dente work waits on Leña releases. Order the upstream items so the earliest Al Dente work packages unblock first (U8, U9, U7, then U1–U6).
- **Windows.** MesoDB on Windows is untested. Windows CI is non-blocking (2026-11-20), so this is recorded, not a gate.

## Results

### WPL.2 dependency check (2026-12-15, branch `wpl2-lena-deps`)

`lena-core` 0.1.11, `lena-protocol` 0.1.11 and `mesodb-core` 0.2.2 come from crates.io, so `deny.toml`'s source rules pass without git sources. A probe (hidden `aldente lena-probe DIR`) writes one fact and reads it back.

| | Before (`lena-cutover-start`) | With Leña linked |
|---|---|---|
| Clean release build of `aldente` | 47 s, 0.7 GB peak | 4 min 28 s, 2.5 GB peak |
| Release binary (stripped, thin LTO) | 15.7 MB | 134 MB |
| Unique packages in `aldente`'s tree | 218 | 490 |
| `cargo deny check` | advisories FAILED (already on `main`, see below), rest ok | advisories FAILED, **licenses FAILED**, bans ok, sources ok |

- **Licenses not in `deny.toml`:** `Apache-2.0 WITH LLVM-exception` (`ar_archive_writer`, a build dependency of `psm`, via `pest` → `mesodb-core`) and `bzip2-1.0.6` (`libbz2-rs-sys`, via datafusion's compression → `mesodb-core`). Both read as permissive and AGPL-compatible, but that is my reading, not legal advice. Allowing them is Austin's call.
- **New advisories from Leña's tree:** `chrono`, `chrono-tz`, `humantime` and `paste` are flagged unmaintained.
- **Already failing on `main`, unrelated to Leña:** three `serde_json` vulnerabilities (one is "parsing Value from untrusted input can overflow stack", which matters for hostile input), one `url` vulnerability, and yanked `serde`, `serde_core`, `serde_derive`, `pin-project-lite`. Likely fixed by `cargo update`; not done here.
- **Not run:** macOS and Windows builds. They need the branch pushed to CI.
- Most of the weight is `mesodb-core`'s arrow, datafusion and parquet.

### WPL.3 scale check (2026-12-15, branch `wpl3-lena-scale`)

`bench lena-write` puts the synthetic corpus into MesoDB (Leña's schema plus `:aldente/*`, Leña's default `Config`, 100,000 facts per transaction, about 7.6 facts per edge and 7 per node); `bench lena-load` reads it back into nodes and edges through `query_native`; `bench gen` and `bench sqlite-load` are the SQLite comparison. A round-trip test proves the graph comes back unchanged.

| Corpus | Store | Write | Load | Store size | Peak memory (write / load) |
|---|---|---|---|---|---|
| 1/10: 30,861 nodes, 200,000 edges | SQLite | 1.9 s | 0.3 s | 36 MB | 0.17 / 0.19 GB |
| | Leña | 2.2 s, then 11.5 s until the store closed | 3.1 s (0.6 s to open) | 2.7 GB | 5.5 / 1.3 GB |
| **Test standard** (D15, run 2026-12-23): 29,650 nodes, 210,000 edges | SQLite | 2.3 s | 0.4 s | 37 MB | 0.17 / 0.19 GB |
| | Leña | 2.6 s, 10.6 s in all until the store closed | 3.5 to 3.8 s over three runs (0.6 s to open) | 2.7 GB | 5.5 / 1.3 GB |
| | Leña 0.3.0 (2026-12-28, two runs) | 31 to 41 s, 43 to 56 s in all | 3.2 s (1.0 s to open) | 3.3 GB | 3.9 to 4.3 / 2.2 GB |
| 1/5: 61,661 nodes, 400,000 edges | SQLite | 7.4 s | 0.7 s | 72 MB | 0.32 / 0.37 GB |
| | Leña | 59.7 s, then 62 s until the store closed | 6.3 s (1.25 s to open) | 7.6 GB | 5.9 / 2.3 GB |
| Full: 308,061 nodes, 2,000,000 edges | SQLite | 24.2 s | 4.1 s | 379 MB | 1.5 / 1.8 GB |
| | Leña | 576 s, then 70 s until the store closed | 35.3 s (7.4 s to open) | 38 GB | 16.9 / 10.4 GB |

- **Gate at the test standard (D15): one miss.** Load (3.8 s against 5 s), write and load memory are within budget. Peak memory while writing is 5.5 GB against 4 GB. That is what to ask Leña's owner about; tuning has not been tried. Load leaves about a second for the rest of `serve` startup, so check the whole start in WPL.7.
- **At the torture sizes (Phase 9) the gate fails.** At full size Leña loads in 35.3 s against the 5-second `serve` budget (SQLite: 4.1 s), peaks at 16.9 GB of memory while writing and 10.4 GB while loading against the 4 GB budget, and takes 10.8 minutes to write, the whole cold-analysis budget before any analysis.
- **Growth:** from 1/5 to full (5 times the data) the store grew 5 times (7.6 to 38 GB), write time 5.3 times, load 5.6 times, write memory 2.9 times. The jump between 1/10 and 1/5 was not representative. Most of the size is `now.idx`.
- **Full size run 2026-12-15** (table above). Disk size is not a constraint (Austin); time and memory are.
- **Not tried:** MesoDB's `Server` profile (bigger memtables, background log sync), fewer facts per edge, Arrow batches instead of `query_native` for loading. The first two are MesoDB and mapping tuning; the read path is what U7 would improve. None plausibly closes a 75-times size gap. That is a guess, not a measurement.

### WPL.4 adapter safety audit (2026-12-15)

Each adapter was built from `~/lena` (commit 4b1124a) into a scratch directory and run against a hostile repository built for the purpose (symlinked file and directory pointing outside the root, a symlink loop, file names with quotes, backslashes, newlines and `$(…)`, a `Cargo.toml` above the root), from an empty working directory, under `strace` for program launches and sockets. Also run on a 50 MB single-line file and a 100,000-deep nested expression.

| Check | Tree-sitter | Rust | Go |
|---|---|---|---|
| Runs a program, or touches the network | no | no | no |
| Loads configuration from the repository | no | no | no |
| Follows a symlinked directory out of the root | **yes** | **yes** | no |
| Follows a symlinked file out of the root | **yes** | **yes** | **yes** |
| Symlink loop | **follows it about 40 levels deep** until the OS refuses; every file repeated | **same** | not followed |
| Reads files above the root | no | **yes**: `Cargo.toml` in every parent directory up to `/`, for the package name | no |
| Paths emitted | **absolute**, and inside Python and TypeScript symbol names too (`python:/home/…/repo/x`), so IDs change with the clone's location | **absolute** | **absolute** |
| Hostile file names in EDN | escaped correctly | escaped correctly | escaped correctly |
| 50 MB single-line file | **did not finish in 60 s, 10 GB memory** | 4.9 s, 2.9 GB | not run |
| 100,000-deep nesting | 0.2 s | not run | not run |

- **Verdicts:**
  - **Tree-sitter:** allowed after U10 (or U4 plus a size cap) and U1 (no absolute paths in IDs).
  - **Rust:** allowed after U10 and a stop at the root when looking for `Cargo.toml`. It declares `ra_ap_hir`, `ra_ap_ide`, `ra_ap_project_model` and others, but the code uses only `ra_ap_syntax`, so nothing loads a Cargo workspace or runs build scripts.
  - **Go:** allowed after U10 or U4. Its IDs are FNV hashes, unlike the Rust adapters' `DefaultHasher` (U1).
- **Go toolchain:** `lena-adapter-go/go.mod` asks for Go 1.26.4. Any `go` command run in that directory makes Go download that toolchain by default (`GOTOOLCHAIN=auto`); it happened during this audit. Al Dente must never build or install Leña adapters (no `go install`, no `cargo install` from `doctor`). `lena adapter install` does both.
- **Committed binary:** `lena-adapter-go/astrolabe-adapter-go` is a Mach-O arm64 executable in Leña's tree. It was not run.
- **Leña's own runner** (`lena-cli`, not used by Al Dente; from reading, not exploited):
  - **S1.** `lena index` takes adapter commands and arguments from `<ROOT>/.lena/lena.toml`, and `resolve_binary` joins the command onto `~/.lena/bin`. An absolute command such as `/bin/sh` replaces the whole path, so a repository's config can run any program with any arguments.
  - **S2.** When the working directory has a `Cargo.toml` and `target/debug/<adapter>`, that binary runs first, so a repository can ship its own "adapter".

  Both are code execution against anyone running `lena index` in a cloned repository. They belong in Austin's U9 PR.
- **MesoDB:** `MesoDb::open(path)` panics on a path with no parent and writes its files (`now.idx`, `parquet/`, …) into the parent directory of the path given, not into a directory of its own.

## Gaps in Leña's Clojure adapter (0.3.0, checked 2026-12-29)

Leña's index of `fixtures/clj-rules` and a small test repository, compared with Al Dente's own analysis.

Wrong graph:

1. Namespaces with the same name in different services become one. The merged node keeps one service's file, and same-named functions collapse.
2. Clojure and ClojureScript share one `clj:` prefix, so `app.ui` in `.clj` and in `.cljs` merge, and a macro and a function of the same name become one.
3. Calls in `.cljc` files are recorded twice, once per language.
4. Every definition except a macro is a function: constants, protocols, records, multimethods.
5. A namespace clj-kondo does not know becomes a made-up `clj-kondo/unknown-namespace`.
6. A file with a syntax error is reported as a success with no diagnostics.

Missing calls:

7. Calls outside a function: top-level code, `comment` blocks, `defmethod` bodies, methods inside `defrecord`, `reify` and `extend-type`, re-frame handlers.
8. Multimethod and protocol calls stop at the multimethod or protocol function; implementations are not nodes.
9. re-frame and Integrant dispatch by keyword.
10. Functions looked up by name (`resolve`, `requiring-resolve`), and functions passed as arguments and called there.
11. Java and JavaScript interop.

Missing facts: which namespace requires which, private functions, tests, entry points, whether a use is a call or a reference (`(map f xs)` counts as a call to `f`).

Safety: run inside a repository, it loads the project's `.clj-kondo` configuration, runs its hooks and writes a cache there (C1). Al Dente avoids this by running Leña elsewhere.

Any language: re-indexing one changed file loses the calls into it from unchanged files (U5). Two stores in one directory mix, because MesoDB writes its index files beside the store. The Rust adapter linked 2 of about 19,000 calls across modules in this repository; one cause is that a crate `a-b` is defined as `a-b::` but called as `a_b::`.
