# Phase 9. Scale and incremental analysis

Goal (M9): the performance budgets in `02-architecture.md` are met on a few-million-line corpus, and re-analysis after a small change is fast.

This phase owns the **torture test** (D15): 300,000 symbols and 2,000,000 edges. Earlier phases are checked at the test standard instead (`02-architecture.md`).

- Snapshot: `bench gen --torture`, then `bench sqlite-load target/bench/torture.db`.
- Leña store: `bench lena-write --torture`, then `bench lena-load target/bench/lena-store`. Results so far are in `13-lena-integration.md` (WPL.3, "Full").
- GUI: `ui/e2e/large.spec.ts` with `ALDENTE_E2E_TORTURE=1`.

## WP9.1 Benchmarks and profiling

**Build**
- A benchmark suite (`criterion` for micro, a timed end-to-end runner for macro) over: the largest acceptance repositories; the synthetic source corpus scaled to about 3 million lines across 20 units.
- A report command printing time and peak memory per pipeline stage; results appended to `docs/perf/history.md`.

**Accept**
- Baseline numbers recorded for every row of the budget table at the test standard and on the torture test, with the gap to target.

## WP9.2 Pipeline tuning

**Build**, guided by the profile. Likely candidates:
- clj-kondo: units in parallel with a bounded pool; `:locals` only for files containing functions that call a parameter (two-pass); streaming JSON parse.
- Form index: reuse parsers per thread; avoid re-reading files (single read shared with hashing).
- Graph build: interned strings, integer IDs early, parallel per-unit build then a merge.
- Store: whatever the profile shows in reading the Leña store (after WPL.7 there is no SQLite store); store-side fixes go to Leña.
- Load: read only traversal columns into memory; lazy node details.

**Accept**
- Cold analysis and snapshot load meet budget on the 3-million-line corpus, or the remaining gap and its cause are written up for Austin.
- No golden graph changes.

## WP9.3 Incremental equivalence

Trimmed by D14 (2026-12-15): incremental indexing itself is Leña's (upstream item U5, used from WPL.8). Al Dente keeps the proof that it is right.

**Build**
- A scripted edit series run against the Leña store: edit a body, add a function, rename a namespace, change a macro, delete a file, add a `defmethod` elsewhere. For Clojure while `aldente-clj` is in use, its cross-file rules (dispatch, param-flow, keyword dispatch, attribution) are recomputed after each re-index.

**Accept**
- **Equivalence test:** on the fixtures and on one acceptance repository, the graph after each incremental re-index equals a fresh full index exactly. A difference is a Leña bug report, not an Al Dente workaround.
- Editing one file in the 3-million-line corpus re-indexes in under 15 seconds, or the gap is written up for Austin and Leña.

## WP9.4 Server and GUI under load

**Build**
- API profiling on the large snapshot; caching of aggregate graphs and measure results; cancellation of superseded requests; background computation with progress for first-time measures.

**Accept**
- API 95th percentile under budget across a scripted session; the GUI walkthrough from M5 runs on the torture corpus without a stall over one second.

## WP9.5 Optional: watch mode

**Build**
- `aldente serve --watch`: file watcher (`notify`) triggering a Leña re-index of the changed files; the GUI is told a new snapshot exists and offers to switch, keeping the workspace.

**Accept**
- Editing a file in a served local repository updates the graph within the incremental budget.

## WP9.6 Milestone M9 acceptance

**Accept**
- The budget table in `02-architecture.md` is replaced with measured numbers.
- Austin's largest repository: cold, warm and one-file-changed timings recorded.
