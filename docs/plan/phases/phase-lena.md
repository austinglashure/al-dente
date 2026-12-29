# Phase L. Leña integration

Goal (ML): Leña generates and stores the graph for every language; Al Dente's analyses, CLI and GUI run on top of it with no loss on Clojure. Then the Clojure part moves to Leña's adapter.

Read first: `13-lena-integration.md`, decision D13. Commit messages start with the WP ID, for example `WPL.5: Leña bridge crate`.

Re-planned 2026-12-28 for Leña 0.3.0 (D16).

Upstream items (U1–U12, C1–C5) are Leña PRs Austin brings; they are tracked in `PROGRESS.md`, not built here. A WP that lists an upstream item under **Needs** does not start until that item is merged and released (or available through a path dependency Austin approves).

## Gate: feasibility

### WPL.1 Decision and plan
**Build:** D13 in `decisions.md`, this file, `13-lena-integration.md`, roadmap and `PROGRESS.md` entries, `CLAUDE.md` rules updated.
**Accept:** Austin has read them.

### WPL.2 Dependency check
**Build:** a throwaway branch that adds `lena-core`, `lena-protocol` and `mesodb-core` to the workspace and builds.
**Accept**
- `cargo deny check` result recorded: every license and source in the new tree, and what `deny.toml` would have to allow.
- Clean build time and release binary size, before and after, recorded.
- Windows and macOS build results recorded (Windows non-blocking).
- If `cargo deny` cannot pass without allowing something new, stop and ask Austin.

### WPL.3 Scale check
**Build:** a bench (`crates/bench`) that writes the synthetic corpus (at the test standard, D15) into a Leña store and loads it back into Al Dente's in-memory graph.
**Accept**
- Write time, load time, store size and peak memory, next to the same numbers for the SQLite snapshot.
- If load time misses the `aldente serve` budget in `02-architecture.md`, stop and write the case for Austin.

### WPL.4 Adapter safety audit
**Build:** a written audit in `docs/plan/13-lena-integration.md` (new section) of Leña's Tree-sitter, Rust and Go adapters against `07-safety.md`.
**Accept**
- For each adapter: does it execute, build, install or load anything from the analyzed repository (including `ra_ap_project_model` in the Rust adapter); does it follow symlinks or read outside the root; what paths does it emit; does it touch the network.
- Each adapter is marked allowed, allowed after an upstream fix (named), or not allowed.
- Each adapter run against `fixtures/hostile/` without harm.

## Multi-language cutover

### WPL.4b Upgrade to Leña 0.3.0
**Build:** `lena-core` and `lena-protocol` 0.3.0, `mesodb-core` 0.4.1; the probe keeps its store files inside its own directory; `bench lena-write` and `lena-load` rerun.
**Accept:** all tests and `cargo deny check` pass; WPL.3's table has the new numbers.

### WPL.5 Bridge crate
**Needs:** WPL.4b.
**Build:** `aldente-lena`: opens a Leña store with a configuration Al Dente builds, reads all facts through Leña's bulk or parameterized API, maps them to `aldente-model` per the mapping table, groups call sites into edges. (Built 2026-12-29 on the adapters' output instead of a store they wrote; see `13-lena-integration.md`, "How Al Dente uses Leña".)
**Accept**
- Golden tests on recorded Leña stores for a Go, a Rust and a TypeScript fixture.
- A test proves no `.lena/lena.toml` in the analyzed tree is read (a hostile one that names a fake adapter changes nothing).
- Unmapped facts become diagnostics, not silent drops.

### WPL.6 Clojure facts into the Leña store
**Needs:** WPL.5. The `:aldente/*` attributes are declared in MesoDB directly until U8.
**Build:** `aldente-clj`'s `FactBatch` written into the Leña store with UIR attributes and the `:aldente/*` extension; read back through WPL.5.
**Accept:** round trip on clj-mini, clj-rules and hostile: the graph read back from Leña equals the graph built directly, node for node and edge for edge (certainty, reason, sites, blind spots included).

### WPL.7 Store cutover
**Needs:** WPL.5, WPL.6. Hold lifted by D16 (about 4 GB peak write memory accepted).
**Build:** the Leña store replaces the SQLite snapshot and cache in `aldente-graph` (`snapshot.rs`, `cache.rs`); the in-memory adjacency is built from it. The SQLite path stays behind a flag until WPL.10.
**Accept**
- Every existing golden file, CLI JSON schema test and Playwright test passes unchanged.
- Cache-key behavior unchanged: an unchanged tree reuses the store instantly.

### WPL.8 Indexing through Leña
**Needs:** WPL.7. Full indexing needs nothing from Leña; re-indexing only changed files needs the U5 fix. Until U2 every Leña edge is `possible`; until U6 blind spots come from adapter diagnostics and per-language notes.
**Build:** `aldente analyze` runs the allowed Leña adapters (hardened subprocess per `13-lena-integration.md`) next to `aldente-clj`, ingests through `lena-core`, and on a changed tree re-indexes only changed and deleted files through Leña's replace-by-file indexing. `aldente doctor` reports which Leña adapter binaries it found and their versions.
**Accept**
- Edit, delete and add a file in a fixture: the store afterwards equals a fresh full index.
- A missing Leña adapter is a diagnostic and a blind spot for that language, not a failure.

### WPL.9 Languages in the explorer
**Needs:** WPL.8.
**Build:** fixtures with golden files for Go, Rust, TypeScript, Python and Java (small; Leña's own fixture excerpts where licenses allow). The GUI shows each node's language and which adapter produced it; certainty styling applies unchanged.
**Accept:** a mixed-language fixture graphs and browses; crater and rankings work across languages.

### WPL.10 Remove the SQLite path
**Build:** delete the snapshot flag and `rusqlite` once WPL.7–WPL.9 have held for one milestone.
**Accept:** Austin approves the deletion first. `cargo deny` and all tests pass.

### WPL.11 Milestone ML
Stop and show Austin: his own repository and one multi-language repository, through the CLI and the GUI. Give him the steps to verify by hand.

## Clojure cutover

### WPL.12 Parity harness
**Needs:** C2–C4 at least (C1 deferred, D16).
**Build:** a command (`cargo run -p bench -- clj-parity`) that indexes a repository with both Clojure adapters and reports the difference: missing edges, certainty raised, blind spots lost, nodes typed differently.
**Accept:** runs on clj-mini, clj-rules, hostile, ring, reitit and re-frame; report is deterministic.

### WPL.13 Switch the default
**Needs:** the cutover criterion in `13-lena-integration.md` met.
**Build:** Leña's Clojure adapter becomes the default; `aldente-clj` stays behind a flag.
**Accept:** acceptance repositories pass with the new default; Austin accepts the parity report.

### WPL.14 Retire `aldente-clj`
**Build:** remove the crate after one milestone on the new default.
**Accept:** Austin approves the deletion first.
