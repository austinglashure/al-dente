# Al Dente

Al Dente is a local GUI for exploring a repository's modules, functions and calls. [Leña](docs/plan/13-lena-integration.md) does the analysis: `aldente PATH` runs `lena index` and opens the result in the browser. It shows the languages Leña reads: Bash, Clojure and ClojureScript, Go, Java, JavaScript, PHP, Python, Ruby, Rust and TypeScript.

It runs entirely on your machine. Leña matches most calls by name, so some are wrong or missing. Use it on repositories you trust.

## Run

```sh
cargo run --release -- PATH      # a local directory, or a git URL
```

The first launch on a repository indexes it; after that, only when its files change.

One-time setup: install Rust with [rustup](https://rustup.rs), then Leña (0.3.0+) and its adapters, on `PATH` or in `~/.lena/bin`. Without an adapter, its languages are missing and the rest still works. From a Leña checkout:

```sh
mkdir -p ~/.lena/bin
cargo build --release -p lena -p lena-adapter-clojure -p lena-adapter-rust -p lena-adapter-treesitter
cp target/release/lena target/release/lena-adapter-{clojure,rust,treesitter} ~/.lena/bin/
(cd lena-adapter-go && go build -o ~/.lena/bin/lena-adapter-go ./src)   # may download the Go toolchain it asks for
```

The Clojure adapter needs `clj-kondo` (2026.10.26+) on `PATH`; git URLs need `git` (2.30+). `cargo run -- doctor` checks all of these. Other commands: `docs/cli.md`.

## Test

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace   # needs no Leña: a stand-in replays recorded facts
cargo deny check         # needs cargo-deny
```

UI (in `ui/`, needs Node 24+; only for changing the UI, since the built UI in `ui/dist` is committed and embedded in the binary):

```sh
cd ui
npm ci                              # once
npm run check && npm test           # type-check, lint, unit tests
npm run build                       # rebuild ui/dist (commit it with the change)
npx playwright install chromium     # once
npm run e2e                         # builds the binary and the stand-in, then browser tests
```

## Structure

| Path | What |
|---|---|
| `crates/aldente-cli` | the `aldente` binary |
| `crates/aldente-lena` | runs `lena index` and reads its store |
| `crates/aldente-graph` | modules, definitions and calls in memory, and queries on them |
| `crates/aldente-server` | local HTTP API and embedded UI |
| `crates/aldente-acquire` | hardened git, file walk, external tools, cache directory |
| `crates/aldente-model` | node IDs, JSON shapes and schemas |
| `ui/` | the GUI (React, Sigma.js); `ui/dist` is the committed build |
| `fixtures/poly-mini` | a small repository in ten languages, with Leña's recorded facts |
| `docs/plan/` | design and decisions. Much of it describes the analyzer Al Dente had before D18 |

## License

AGPL-3.0-only. See `LICENSE`.
