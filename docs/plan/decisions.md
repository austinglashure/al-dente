# Decisions

These are settled. Each has the alternatives that were considered. If one proves wrong during implementation, stop and raise it with Austin through `PROGRESS.md`.

## D1. Al Dente is a separate project, not a fork of Leña

**Superseded by D13 (2026-12-15).** Kept for the record.

**Decision.** New repository, new Rust workspace. No dependency on `lena-core` or MesoDB. A Leña fact importer arrives in Phase 10.

**Why.** Leña covers a small part of the need (see `01-lena-assessment.md`). The parts Al Dente needs most (certainty on edges, dispatch, interop, units, caching, a server) all cut against Leña's schema, ID scheme and ingest path. Graph measures and craters need an in-memory graph, not a Datalog store. Building on a young database from a single author would put an unknown on the critical path.

**Alternatives.** Fork Leña and extend it (inherits the schema and storage limits; diverges from the coworker's goals of docs and LLM context). Contribute everything upstream (couples Al Dente's pace to someone else's project).

**Austin can override** this one for non-technical reasons. The cost of switching is lowest before Phase 1 starts.

## D2. Rust for the engine, TypeScript for the GUI

**Why.** One self-contained binary on Linux, macOS and Windows; fast enough for millions of lines; the Clojure front end is an external tool regardless of host language, so nothing pulls toward the JVM. The GUI must be a browser app, so TypeScript.

**Alternatives.** Clojure on the JVM (natural for the domain, but slow start for a CLI used from Emacs, heavier distribution). Go (fine, fewer graph and parsing libraries).

## D3. clj-kondo is the Clojure front end, run as a locked-down subprocess

**Decision.** Require `clj-kondo` on `PATH` (minimum version pinned in Phase 1). Invoke it with an Al Dente-owned config directory, cache off, lint findings ignored, analysis buckets on. Add Al Dente's own Tree-sitter pass for what clj-kondo does not report.

**Why.** Correct symbol resolution in Clojure (aliases, refers, `.cljc` reader conditionals, macros) is years of work that clj-kondo has done. It is static. Its license (EPL) is incompatible with linking into AGPL code, which a subprocess avoids.

**Alternatives.** Write a resolver from scratch on tree-sitter-clojure (large, worse results). Use clojure-lsp (heavier, wraps the same analysis). Use tools.analyzer (evaluates code; violates the static rule).

## D4. In-process adapters behind a trait; an out-of-process protocol later

**Decision.** Language adapters are Rust crates implementing one `Adapter` trait and returning typed facts. A JSON Lines protocol for external adapters is defined in Phase 10.

**Why.** Typed structs are simpler and faster than Leña's stringly EDN, and the first three languages are all written here.

## D5. SQLite snapshot plus in-memory graph

**Superseded by D13 (2026-12-15)** for storage: the Leña store replaces the SQLite snapshot (WPL.7). The in-memory graph stays.

**Decision.** Each analysis produces a snapshot: one SQLite file (`rusqlite`, bundled) in the user cache directory. Commands load it into an in-memory compressed adjacency structure for traversal and measures.

**Why.** Boring, portable, inspectable with standard tools, and trivially handles a few million edges. Measures and craters need memory-resident adjacency.

**Alternatives.** MesoDB (see D1). A graph database server (violates "no required runtime"). Plain JSON files (too slow to load partially at target scale).

## D6. Recompute whole snapshots first; incremental in Phase 9

**Amended by D13 (2026-12-15):** incremental indexing moves to Leña (upstream item U5, WPL.8).

**Decision.** Phases 1 to 8 key the cache on the whole analyzed tree: unchanged tree, instant reuse; any change, full re-analysis. Phase 9 adds a per-file fact cache.

**Why.** It matches the handoff's preference for recomputing, keeps correctness simple while resolution rules are still changing, and the cache key already makes repeated commands instant.

## D7. Three certainty levels and a reason on every edge

**Decision.** `certain`, `likely`, `possible`, each edge also carrying a machine-readable reason. Defined in `03-graph-model.md`.

**Why.** The handoff needs uncertain calls shown differently, filtered on demand and weighted lower in measures. Three levels are enough to act on and few enough to style.

## D8. Hardened `git` CLI for acquisition

**Decision.** Shell out to the user's `git` with a fixed set of protective flags and environment (see `07-safety.md`). Git is a required tool.

**Why.** Auditable, well understood, handles every authentication setup the user already has. **Alternative.** The pure-Rust `gix` crate removes the dependency and cannot run hooks or filters at all; revisit if Windows setup proves painful.

## D9. License: AGPL-3.0-only

Matches Leña's manifest. Add the full license text as `LICENSE`, SPDX headers are not required, `cargo deny` enforces compatible dependencies.

## D10. Sigma.js for graph rendering

**Decision.** Sigma.js v3 on graphology, WebGL. Layered layouts (craters, state machines) use ELK in a web worker.

**Why.** It stays interactive with tens of thousands of nodes; graphology gives a clean in-browser graph model. **Alternative.** Cytoscape.js has built-in compound nodes but slows down an order of magnitude sooner.

## D11. Python and TypeScript adapters are native Rust, no Node or Python runtime

**Superseded by D14 (2026-12-15).** Python and TypeScript come from Leña's Tree-sitter adapter as it is; the resolution design below is now the spec for Leña enhancements E1 and E2 (`13-lena-integration.md`). The no-runtime constraint still holds for any adapter.

**Decision.** Parse with Tree-sitter (or `oxc` for TypeScript if the Phase 10 spike prefers it), resolve imports and scopes in Rust, treat type annotations as evidence that raises certainty.

**Why.** Keeps the single-binary promise and the static rule (the TypeScript compiler and Python tools want the project's dependencies installed). It fits the over-approximate-with-certainty model. Phase 10 opens with a time-boxed spike that can revise the parser choice but not the no-runtime constraint.

## D12. Java and C# are later languages, after Phase 10

**Amended by D14 (2026-12-15):** Java comes in through Leña's Tree-sitter adapter as it is (WPL.9); its resolver becomes Leña enhancement E5. C# has no Leña query yet (E5 too).

**Decision** (Austin, 2026-11-13). Java and C# join the language list as goals after Phase 10. They get no phase or work packages yet. Like D11, they will be native Rust adapters with no JVM or .NET runtime: Tree-sitter plus our own resolver, build files (`pom.xml`, `.csproj`) read as data, Gradle build scripts only on a best-effort, read-as-data basis, and reflection and dependency injection as blind spots or catalog rules.

**Why.** Both are statically typed with directory-shaped packages, so they fit the certainty model well. A Java adapter would also let Clojure's interop exits end at real Java code. Naming them now lets WP10.1's model review check the model against them (overloading needs signatures in IDs; interface dispatch). **Not chosen for now:** Rust, C and C++ (discussed the same day; Rust would let Al Dente analyze itself, but C and C++ need build flags the static rule cannot get).

## D13. Leña generates and stores the graph

**Decision** (Austin, 2026-12-15). Full cutover to Leña as Al Dente's graph generator and store. `lena-core`, `lena-protocol` and `mesodb-core` are linked as crates. Leña's adapters supply the other languages now; Al Dente's Clojure adapter keeps producing Clojure facts, written into the Leña store, until Leña's Clojure adapter reaches parity through Austin's upstream PRs, then the Clojure part cuts over too. Leña changes land first where Al Dente work depends on them. Design in `13-lena-integration.md`, work in `phases/phase-lena.md`.

**Why.** One graph generator shared with Leña instead of two; Leña already has adapters for languages Al Dente does not. The gaps found in `01-lena-assessment.md` are to be closed upstream rather than worked around.

**Alternatives.** Leña as an optional fact source with Al Dente's store as the record (the low-risk option; rejected as not a full cutover). Driving the `lena` CLI as a subprocess (rejected: no parameterized queries, no stable JSON contract, an extra binary).

**Supersedes** D1 and D5 (storage); amends D4 (adapters may be Leña binaries) and D6 (incremental moves to Leña). Rules in `CLAUDE.md` still hold: nothing from the analyzed repository runs or configures Leña, and every Leña adapter passes a safety audit (WPL.4) before Al Dente runs it.

## D14. Lower fidelity in Leña: integrate now, enhance upstream

**Decision** (Austin, 2026-12-15). When Leña does something Al Dente needs, but at lower fidelity than Al Dente's plan, integrate Leña's version anyway and add the gap to the Leña enhancement list in `13-lena-integration.md` (items E1, E2, …). Austin implements those in Leña. Al Dente does not build its own higher-fidelity version.

**Blockers stay blockers.** A Leña gap blocks integration only when it would break a rule in `CLAUDE.md`: safety (execution, configuration from the analyzed repository, paths), stable IDs, deterministic output, or a graph maintained correctly. Those are the U and C items.

**Lower fidelity is labeled, never hidden.** Every known fidelity gap of a Leña adapter appears in the blind-spot report for that language (for example "imports not resolved; calls matched by name", "ambiguous call names resolved to one candidate; other candidates not shown"), and its edges carry the certainty the mapping gives (`possible`, reason `name-match`, unless Leña says otherwise). This is how the over-approximate-and-label rule is kept while Leña catches up.

**First uses.** Phase 10: Python and TypeScript from Leña's Tree-sitter adapter as it is (supersedes D11). Phase 9: incremental analysis is Leña's (U5); WP9.3 shrinks to an equivalence check.

## D15. The test standard is a real repository's size; the torture test is Phase 9's

**Decision** (Austin, 2026-12-23). Performance budgets and scale gates are checked against a graph the size of the repository Al Dente is meant for: 2,149 files, 9 units, 29,702 nodes, 210,442 edges as `aldente analyze` counted it. `bench gen` makes a synthetic one that size by default. The 300,000-symbol, 2,000,000-edge corpus becomes the torture test (`bench gen --torture`) and moves to Phase 9.

**Why.** The large corpus was a planning assumption, not a size anyone needs yet, and it was deciding whether Leña could be used at all.

**Effect.** WPL.3's gate is judged at the standard size. The budget numbers in `02-architecture.md` do not change.

## D16. Trusted repositories for now; Leña's security items are deferred

**Decision** (Austin, 2026-12-28). Until the Leña integration is done, Al Dente is used only on trusted, well-verified repositories. Leña's security gaps (U9, U11, U12, C1 in `13-lena-integration.md`) no longer block any work package; they go on a deferred list. The WPL.7 hold is lifted: about 4 GB peak write memory at the test standard counts as a pass. Certainty (U2) and blind spots (U6) from Leña are fidelity gaps under D14, not blockers.

**What does not change.** Al Dente's own safety rules in `CLAUDE.md` stay as built: its walker, no execution, no configuration read from the repository. Al Dente never runs `lena index` (U9) and always gives adapters a file list (U12), so the one deferred gap it is exposed to before the Clojure cutover is the Rust adapter reading `Cargo.toml` above the root (U11).

**Amends** WPL.4's verdict for the Rust adapter, and D14's list of blockers for as long as this holds.

**Ends** before Al Dente is offered for untrusted repositories: at the latest Phase 6 (vetting) or a public release. The deferred items must be fixed by then.

## D17. Leña is the analyzer; Al Dente is the interface

**Decision** (Austin, 2026-12-29). Leña is the source of truth for analysis, in every language including Clojure. Al Dente is the UI on top of it. Launching Al Dente is one step: it runs `lena index`, then shows the result. Anything in the UI that would expose a gap in Leña's graph is removed for now; the UI is deliberately very basic.

**What follows.**

- `aldente [TARGET]` (and `serve`) runs `lena index` into a store in Al Dente's cache and reads that store. Nothing is written into the repository.
- Leña runs from its store's directory with that directory as its home, so neither the repository nor `~/.lena/lena.toml` configures it. clj-kondo then ignores the repository's `.clj-kondo` too (checked with a hook).
- Changed files mean a full index into a fresh store, until U5 is fixed.
- The UI has a module map, a module's functions, search, callers, callees and source. Certainty, blind spots, craters, rankings, coverage, dead code, traces and build units are gone from it. They come back as Leña can support them. A line in the UI said that calls without a definition are not shown; Austin had it removed the same day.
- Analysis fixes go into Leña, not into Al Dente.

**Amends** D13 (no staged Clojure cutover: the GUI cut over at once), D14 (gaps are not shown as blind spots in the GUI for now) and D16 (Al Dente does run `lena index`, for trusted repositories).

The other CLI commands were left on Al Dente's own analyzer; D18 removed them.

## D18. Al Dente is only a UI

**Decision** (Austin, 2026-12-29): "I don't want al-dente to be an analyzer at all. Just UI."

**What follows.**

- Al Dente's own analyzer is gone, with every command that needed it: `analyze`, `blindspots`, `churn`, `communities`, `coverage`, `crater`, `cycles`, `deadcode`, `find`, `graph`, `hotspots`, `lib`, `metrics`, `show`, `trace` and `units`. So are its store, its rule files and the acceptance and benchmark tools. All of it is in git history before this decision.
- What is left: opening the UI (`aldente [TARGET]`), `doctor`, `cache` and `schema`.
- A node is a module or a definition; an edge is a call. Certainty, reasons, blind spots and build units are not in the model any more. An ID is `<language>:<module>` or `<language>:<module>/<name>`, with Leña's name for the language, so a language added to Leña needs no change to the model.
- Every JSON shape changed, so the schemas are `v2`.
- `lena` is required (`doctor` fails without it). clj-kondo is optional: Leña's Clojure adapter runs it.

**Amends** the whole plan: documents 03, 04, 08, 09, 10, 11 and 12, most of 05, and phases 1 to 4 and 6 to 10 describe the analyzer. They are kept as a record and as ideas for Leña. **Supersedes** D13's staged cutover (WPL.10 and WPL.12 to WPL.14).

## D19. Buttons show their outline only when it matters

**Decision** (Austin, 2026-12-29). In the GUI, a button has no visible outline until the mouse is over it, or it reacts to what it does being triggered some other way (as Undo does when the browser's back button is used).

**What follows.** Every button that does something uses the `.button` class (`ui/src/styles.css`); one that can be triggered elsewhere also shows `.flash`. So do the rows of the list on the left (folders, modules, functions, search results; Austin, same day): a folder flashes when it opens or closes, a module or function when it becomes the selected one. Callers and callees on the right do too, without a flash: clicking one replaces the list it is in. A disabled button is grey and does not react to the mouse.

## D20. highlight.js colours the source

**Decision** (Austin, 2026-12-29). The source view uses highlight.js, through lowlight: about 65 KB more UI. CodeMirror 6 (about 780 KB, a real viewer that stays fast on huge files) and Shiki (about 2.3 MB, VS Code's colours) were the alternatives.

**What follows.** lowlight gives a tree instead of HTML, so repository text still only reaches the page as React text. A function shows all of its text and nothing around it; a module shows its whole file (for a Go package, one of its files). Text over 300,000 characters is shown without colours.
