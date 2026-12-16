# Specs for the first Leña PRs

Ready-to-file specs for the upstream items that unblock WPL.5 and WPL.6 and close WPL.4's safety findings, in the order to land them: U9, U10, U8, U7. Each says what is wrong today (with the code), the change, the tests to add in Leña, and how Al Dente checks it. API names are suggestions; Leña's author may prefer others, and Al Dente adapts to whatever lands.

Code references are to `~/lena` at 4b1124a (0.1.11).

## U9. Nothing from the analyzed repository configures or runs anything

**Today**
- `lena_core::config::Config::load(project_root)` merges `<ROOT>/.lena/lena.toml` over `~/.lena/lena.toml` (`lena-core/src/config.rs:216`). That file's `[adapters.registered]` table gives each adapter's `command` and `args`.
- **S1.** `lena-cli/src/index.rs:24` `resolve_binary` builds `~/.lena/bin/<command>` with `PathBuf::join`. An absolute `command` (`/bin/sh`) replaces the whole path, and `args` (`["-c", "…"]`) come from the same file. A cloned repository can run any program when its user runs `lena index`.
- **S2.** The same function first tries `./target/debug/<adapter>` whenever the working directory has a `Cargo.toml`, so a repository can ship its own "adapter" binary.
- Reports go to `<ROOT>/.lena/reports` (`config.rs:59`), writing into the analyzed tree.
- The library path Al Dente would use (`LenaDb::open`, `ingest::ingest_stream`, `query_*`) does not call `Config::load` today. Nothing promises that it stays that way.

**Change**
1. `Config::load` stops reading `<ROOT>/.lena/lena.toml` by default; `lena index --project-config` opts in for the user's own projects. Even when opted in, a project file may not set `adapters.registered` (only `[doc]` and similar presentation settings).
2. `resolve_binary` accepts a bare file name only (no path separators, not absolute). It looks in `~/.lena/bin`, then `PATH`. The `./target/debug` lookup moves behind a developer flag (`--dev-adapters`) or goes away.
3. Reports and caches default to `~/.lena/…` (or a path the caller gives), never inside the project root.
4. A doc comment on `lena_core` (crate level) promises that `db`, `ingest` and `query` read no configuration file and write nothing outside the store path they are given.

**Tests in Leña**
- A project `.lena/lena.toml` registering `command = "/bin/sh"`, `args = ["-c", "touch PWNED"]`: `lena index` in that directory runs nothing and creates no `PWNED` (a control run with `--project-config` and a harmless command proves the test can see an execution).
- `./Cargo.toml` plus `./target/debug/lena-adapter-rust` (a script that creates a marker): not run.
- After `lena index`, nothing new exists under the project root.

**Al Dente checks** (WPL.5): opening a store and ingesting through `lena-core` with a hostile `.lena/lena.toml` and a `target/debug/` binary in the analyzed tree changes nothing and runs nothing.

## U10. Adapters take the file list from the caller

**Today** each adapter walks a directory itself (`lena-adapter-treesitter/src/main.rs:97`, `lena-adapter-rust/src/main.rs:414`, `lena-adapter-go/src/main.go:317`). WPL.4 found:
- Tree-sitter and Rust follow symlinked directories and files out of the root; Go follows symlinked files. Symlink loops are followed until the OS refuses.
- Rust reads every `Cargo.toml` from the file's directory up to `/` (`find_package_name`).
- There is no file size limit: a 50 MB single-line Python file made the Tree-sitter adapter use 10 GB and not finish in 60 seconds.
- Paths are emitted as walked: absolute when the target is absolute, OS separators on Windows. Tree-sitter puts them into Python and TypeScript symbol names (`python:/home/…/repo/x`).

**Change**
- Every adapter accepts `--root <dir>` and `--files0-from <path|->`: NUL-separated paths relative to the root. NUL rather than newline, because file names may contain newlines.
- When given a list, the adapter reads only those files: no walking, no symlink following (open with `O_NOFOLLOW` or check `symlink_metadata`), refuses any path with `..` or an absolute path, and emits paths exactly as given (forward slashes).
- Module and symbol names are built from the relative path, never the absolute one.
- The Rust adapter stops looking for `Cargo.toml` at `--root`.
- Optional `--max-file-bytes N`: a larger file becomes a `@DIAG` and is skipped.
- Directory walking stays for interactive `lena index` use, but gets the same rules: no symlinks followed, loops impossible, size cap on.

**Tests in Leña** (one per adapter): a fixture built at test time with a symlinked file and directory pointing outside, a loop, a `Cargo.toml` above the root, and an oversized file. Facts contain nothing from outside, each file once, relative paths only, the oversized file as a diagnostic.

**Al Dente checks** (WPL.8): WPL.4's hostile repository, run through Al Dente's walker and the adapters with `--files0-from`, gives only in-root facts with repo-relative paths, in under a second.

## U8. Declared extension attributes

**Today**
- `lena_core::db::LenaDb::open` (`lena-core/src/db.rs`) uses a fixed schema (`lena-core/src/schema.rs`). MesoDB's default `allow_jit_schema = true` silently creates any unknown attribute, typing it from the first value seen. So `:aldente/*` facts are accepted, but untyped and unchecked: a typo creates a new attribute, and a first value of the wrong type fixes the wrong type forever.
- `FactValidator` (`lena-protocol/src/validate.rs`) requires every entity that is not a call site to have `:symbol/fqsn`, `:symbol/name` and, unless external, `:location/file` and `:symbol/module`; names may not contain `.` or `::`. Al Dente entities that are not symbols (blind spots, units, literals, diagnostics) fail it, and in strict mode the whole transaction is dropped. Symbol names with dots (Clojure interop such as `String.`, `.method`) also fail.

**Change**
- `LenaDb::open_with(path, extensions: &[AttributeDecl])`, where `AttributeDecl { ident, value_type, unique }`, and `ident` must be in a namespace other than Leña's own (`:aldente/…`). The store records the declarations; reopening with conflicting ones is an error.
- `open_with` turns JIT schema off: an undeclared attribute fails the transaction with an error naming it.
- The validator learns "extension entity types": `FactValidator::with_extension_types(&[":aldente/blindspot", ":aldente/unit", …])`. Entities of those types skip the symbol rules. The name rule allows a dot for Clojure names (the adapter's language decides, or the rule moves into each adapter).

**Tests in Leña**
- A declared `:x/count` (Int64) accepts ints and rejects strings.
- An undeclared `:x/typo` is rejected with its name in the error.
- An extension entity without `:symbol/fqsn` passes strict validation.
- Reopening with a conflicting declaration fails.

**Al Dente checks** (WPL.6): `aldente_lena::store` switches from opening MesoDB directly (branch `wpl3-lena-scale`) to `LenaDb::open_with`, and its round-trip test still passes.

## U7. A read API without string-built queries

**Today**
- Lookups interpolate symbol names into Datalog (`lena-core/src/exporter.rs:263, 333, 358`).
- `LenaDb` offers only `query_json` and raw query strings. There is no way to pass a value as a parameter.
- Al Dente's bulk load in WPL.3 used MesoDB's `query_native`, which builds a `HashMap` per row: 6.3 s for 400,000 edges.

**Change**
- **Parameters.** `LenaDb::query_with_params(query, params: &[(&str, Value)])`, binding `?var`s through `:in`. Rewrite `exporter.rs` on it.
- **Bulk read.** `LenaDb::attribute_values(ident) -> Result<impl Iterator<Item = (EntityId, Value)>>`, streaming one attribute's datoms from the current view, built on MesoDB's Arrow batches with no per-row maps. This is what Al Dente's loader needs: one call per attribute, joined in memory.
- **Errors, not panics.** Every public function returns `Result`. Among the panics in reach: `MesoDb::open` calls `path.parent().unwrap()` (`mesodb-core` 0.2.2, `src/db.rs:39`), and `formatter::to_native` unwraps array downcasts.

**Tests in Leña**
- A symbol name containing `"`, `]` and `:find` round-trips through `query_with_params` as a value and changes nothing else.
- `attribute_values` on 1,000,000 datoms runs in a bench, with its time recorded.
- `open("")` returns an error.

**Al Dente checks** (WPL.5): the bridge uses only `query_with_params` and `attribute_values`, and `bench lena-load` is rerun with the new read path; WPL.3's table gets the new load time.
