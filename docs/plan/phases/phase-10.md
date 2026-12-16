# Phase 10. Python and TypeScript

Goal (M10): Git repositories built on Python and TypeScript produce a graph through Leña's Tree-sitter adapter, at its current fidelity, honestly labeled, and the analyses built so far work on them.

Read first: decisions D13 and D14, `13-lena-integration.md`. D11 is superseded: no Al Dente adapters for these languages. Fidelity improvements are Leña enhancements E1 and E2, done by Austin; when one lands, this phase's golden files are updated and certainty rises.

## WP10.1 Fidelity labels and model review

**Build**
- For Leña's TypeScript, JavaScript and Python output: the list of fidelity gaps as blind-spot entries per language (D14), and their edge certainty per the mapping in `13-lena-integration.md`.
- Review the model and the UIR mapping against what these languages need (classes and methods, decorators, module-level code, re-exports) and against Java and C# (D12): overloaded methods, interfaces with several implementers, nested and partial classes, annotations. Record what cannot be expressed as known gaps in `03-graph-model.md`, and as Leña enhancements where they belong there.
- Language tags `py`, `ts`, `js`.

**Accept**
- No Clojure golden changes. Blind-spot report on a TypeScript and a Python fixture names every gap.

## WP10.2 TypeScript, JavaScript and Python in the graph

**Build**
- Fixtures `fixtures/ts-mini/` and `fixtures/py-mini/` with `EXPECTED.md` that states what Leña finds today and what it does not (pointing at E1, E2).
- Unit discovery for these languages in Al Dente's acquisition (`package.json` workspaces, `pyproject.toml`), read as data, until Leña models packages (E4).

**Accept**
- `EXPECTED.md` satisfied.
- On a stand-in repository for each language (Leña's NestJS and FastAPI fixture excerpts and one full open-source service each), the graph builds, browses, and every file Leña could not parse is a blind spot.

## WP10.4 Analyses on the new languages

**Build**
- `rules/sinks-py.toml`, `rules/sinks-ts.toml`, ingress catalogs (Flask, FastAPI, Django, Express, NestJS, Next.js routes), datastore catalogs (SQLAlchemy, Django ORM, Prisma, TypeORM, Mongoose), test catalogs.
- Dependency parsers for Python lockfiles (`poetry.lock`, `uv.lock`, `Pipfile.lock`, pinned requirements) with PEP 440 ordering.
- State-machine detector D1 patterns for `match`/`switch` on a status field with enum or literal values; XState configs under D4.
- Cross-language linking in mixed repositories: a TypeScript front end calling a Clojure or Python back end links through Phase 6's internal API matching.

**Accept**
- Vet, surface, deps, coverage, hotspots and crater each have one golden test per new language.
- A mixed fixture (ClojureScript or TypeScript front end, Python back end) shows the cross-language HTTP link.

## WP10.5 Python and Node stack traces

**Build**
- Python traceback parser (including chained exceptions and `During handling…`), Node and V8 parser with source maps for TypeScript; noise catalogs.

**Accept**
- Trace corpora per language; fixture traces map every repository frame.

## WP10.6 External adapters and Leña import

Dropped (D13): Leña is the adapter host, so external adapters are Leña adapters, and Phase L replaces the import.

## WP10.7 Milestone M10 acceptance

**Accept**
- Austin points it at one Python and one TypeScript repository of his choosing; the graph is displayed and the crater on three functions is hand-checked against the labeled fidelity: every missing edge is accounted for by a listed blind spot.

## Appendix: specs for Leña enhancements E1 and E2

These were Al Dente work packages under D11. They now describe what the Leña enhancements should do. The certainty principle stays:

Principle from the handoff: types make inference easier, and optional types are **evidence, not fact**. A Python type hint raises an edge from `possible` to `likely`, never to `certain`. TypeScript's declared types can make an edge `certain` only when the target is statically unique (a direct import, a non-overridden method on a final or non-exported class); `any`, unions, interfaces with several implementers and structural matches stay `likely` or `possible`.

### Former WP10.2: TypeScript and JavaScript (E1)


**Build** (`aldente-ts`)
- Units from `package.json` and `tsconfig.json` (paths, baseUrl, project references), workspaces.
- Definitions: functions, classes, methods, arrow functions bound to names, exported consts, interfaces and types (as symbols for navigation).
- Import and export resolution including re-exports, default exports, barrel files, path aliases, `require`.
- Calls: direct (`certain`), method calls on `this` and on receivers with a declared or constructor-inferred class (`likely` or `certain` per the principle), interface and abstract methods to all implementers (`dispatches`, `possible` or `likely`), callbacks as `references`, parameter flow as for Clojure.
- Dynamic: `eval`, `new Function`, dynamic `import()` with non-literal, computed member calls → holes. Dynamic `import('literal')` resolves.
- Frameworks through a keyword-dispatch-style catalog: React components used in JSX are `calls` edges; Redux action types to reducers; Express and NestJS routes for Phase 6 ingress.
- Fixtures `fixtures/ts-mini/` with `EXPECTED.md`, mirroring the Clojure fixture's coverage.

**Accept**
- `EXPECTED.md` satisfied.
- On a stand-in repository (Leña's NestJS fixture excerpt and one full open-source TypeScript service), parse rate above 98 percent and expected facts hold.
- npm library attribution is `certain` from imports.

### Former WP10.3: Python (E2)


**Build** (`aldente-py`)
- Units from `pyproject.toml`, `setup.cfg`, `setup.py` (read as text for a `packages` or `name` literal, never executed), `requirements*.txt`; source roots including `src/` layouts and namespace packages.
- Definitions: modules, functions, classes, methods, module-level assignments of callables.
- Import resolution: absolute, relative, `from … import …`, `__init__` re-exports, `__all__` literals; conditional and try/except imports take all branches.
- Calls: direct names (`certain`), `self.method` within a class and its bases (`likely`; `dispatches` to overrides in subclasses), attribute calls on receivers with a type hint or a constructor assignment in scope (`likely`), otherwise name-matched methods across the repository (`possible`, reason `name-match`, capped fan-out with the overflow recorded as a blind spot).
- Decorators as `calls` to the decorator plus `references` from decorator to function; framework decorators (Flask, FastAPI, Celery, pytest fixtures, Django URL confs) through the catalog.
- Dynamic: `eval`, `exec`, `getattr` with non-literal, `importlib.import_module` with non-literal, `__import__` → holes.
- Tests: pytest and unittest conventions.
- Fixtures `fixtures/py-mini/` with `EXPECTED.md`.

**Accept**
- `EXPECTED.md` satisfied; the type-hint principle is tested (same code with and without hints differs only in certainty).
- On a stand-in repository (Leña's FastAPI fixture excerpt and one full open-source service), parse rate above 98 percent and expected facts hold.
