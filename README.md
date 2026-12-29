# Al Dente

Al Dente is a local GUI for exploring a repository's modules, functions and calls, indexed by [Leña](docs/plan/13-lena-integration.md): `aldente PATH` indexes it and opens the browser. It also has an older set of CLI commands with an analyzer of its own for Clojure, described next. Every edge carries a certainty and a reason, and anything the analyzer cannot see through is shown as a blind spot. It runs entirely on your machine, has a CLI (every command supports `--json`) and a local web GUI, and never executes the code it analyzes. Clojure and ClojureScript come first; Bash, Go, Java, JavaScript, PHP, Python, Ruby, Rust and TypeScript are read through Leña's adapters, with calls matched by name.

## Status

Pre-alpha. Phases 0–4 are done. The `aldente` binary has `analyze`, `serve`, `find`, `show`, `graph`, `crater`, `trace`, `lib`, `metrics`, `hotspots`, `cycles`, `communities`, `deadcode`, `coverage`, `churn`, `blindspots`, `units`, `cache`, `doctor` and `schema`. See `PROGRESS.md` for what is done and `docs/plan/roadmap.md` for the plan.

## Run

One-time setup: install Rust with [rustup](https://rustup.rs). The pinned toolchain in `rust-toolchain.toml` is fetched automatically on first build.

```sh
cargo run --release -- PATH|URL  # index with Leña and open the GUI (127.0.0.1)
cargo run -- --version
cargo run -- doctor              # checks git, clj-kondo, Leña's adapters and the cache directory
cargo run -- units PATH|URL      # build units and source roots of a repository (URLs are cloned safely)
cargo run -- analyze PATH|URL    # build (or reuse) the snapshot and print counts
cargo run -- show charge! PATH    # a symbol with its callers and callees
cargo run -- graph --format dot PATH | dot -Tsvg > g.svg
cargo run -- cache ls            # clones and snapshots in the cache
cargo run -- schema envelope     # JSON Schema of the output envelope
```

Command reference: `docs/cli.md`.

The other commands need `git` (2.30+) and `clj-kondo` (2026.10.26+) on `PATH`; `aldente doctor` checks both.

The GUI needs `lena` (0.3.0+) and its adapters on `PATH` or in `~/.lena/bin`; the Clojure one needs `clj-kondo`. Without an adapter, its languages are missing and the rest still works. Use it on repositories you trust. From a Leña checkout:

```sh
mkdir -p ~/.lena/bin
cargo build --release -p lena -p lena-adapter-clojure -p lena-adapter-rust -p lena-adapter-treesitter
cp target/release/lena target/release/lena-adapter-{clojure,rust,treesitter} ~/.lena/bin/
(cd lena-adapter-go && go build -o ~/.lena/bin/lena-adapter-go ./src)   # may download the Go toolchain it asks for
```

## Test

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check        # needs cargo-deny; CI runs it on Linux, macOS and Windows
cargo run --release -p acceptance   # real repositories from acceptance/repos.toml (network)
```

UI (in `ui/`, needs Node 24+; only for changing the UI, since the built UI in `ui/dist` is committed and embedded in the binary):

```sh
cd ui
npm ci                              # once
npm run check && npm test           # type-check, lint, unit tests
npm run build                       # rebuild ui/dist (commit it with the change)
npx playwright install chromium     # once
npm run e2e                         # builds the binary and a stand-in for lena, then browser tests
```

Scale corpora (WP5.1; written under `target/bench/`):

```sh
cargo run --release -p bench -- gen        # test standard: 9 units, 2,100 namespaces, 27,500 symbols, 210,000 edges
cargo run --release -- serve --snapshot target/bench/standard.db
cargo run --release -p bench -- gen --torture  # Phase 9 torture test: 300,000 symbols, 2M edges, in target/bench/torture.db
cargo run --release -p bench -- gen-src    # Clojure source monorepo (200 namespaces, 5,000 functions), its own git repo
cargo run --release -- analyze --timings --no-cache target/bench/src-corpus
```

Both take `--help` for sizes and `--seed`.

Golden files live under `fixtures/<name>/golden/`. After an intended change, review and accept them with `cargo insta review` (needs `cargo-insta`) or `INSTA_UPDATE=always cargo test --workspace`, then read the diff before committing.

## Structure

| Path | What |
|---|---|
| `crates/aldente-cli` | the `aldente` binary |
| `crates/aldente-model` | nodes, edges, certainty, IDs, JSON envelope |
| `crates/aldente-acquire` | hardened git, file walk, units, snapshot keys |
| `crates/aldente-adapter` | the `Adapter` trait and fact types |
| `crates/aldente-clj` | Clojure and ClojureScript adapter |
| `crates/aldente-graph` | graph build, SQLite snapshot, in-memory graph |
| `crates/aldente-lena` | bridge to Leña's graph store (D13): runs its language adapters, maps their facts, keeps the finished graph |
| `crates/aldente-analysis` | crater, measures, coverage, vetting and more |
| `crates/aldente-rules` | loader for detection catalogs in `rules/` |
| `crates/aldente-server` | local HTTP API and embedded UI |
| `ui/` | the GUI (React, Sigma.js); `ui/dist` is the committed build |
| `crates/aldente-testkit` | test support: fixture paths, golden graph harness |
| `crates/acceptance` | runner for `acceptance/repos.toml` (real repositories, needs network) |
| `crates/bench` | synthetic corpora for scale work: a generated snapshot and generated Clojure source |
| `docs/milestones/` | milestone evidence: summaries, screenshots |
| `fixtures/` | crafted repositories and golden graphs (`clj-mini/EXPECTED.md` is the ground truth, `mono-mini` is a three-unit monorepo); `hostile/` safety cases |
| `docs/plan/` | the full design and phase plan |

Most crates are empty until their work package lands.

## License

AGPL-3.0-only. See `LICENSE`.

## Acknowledgements

Al Dente is inspired by Leña, whose idea of thin language adapters feeding one graph shaped this design. No code is shared.
