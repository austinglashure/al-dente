//! `/api/v1` handlers: what the UI asks for, in the CLI's JSON envelope.

use std::sync::Arc;

use aldente_acquire::walk::{Limits, read_inside};
use aldente_graph::MAX_NODES;
use aldente_model::{Envelope, ErrorCode, NodeId};
use axum::extract::{RawQuery, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;

use crate::AppState;
use crate::params::Params;

type St = State<Arc<AppState>>;

/// How many modules `/graph` returns unless `top` says otherwise.
const MODULES: usize = 300;
/// How many modules can be open on the map, and how many definitions each shows.
const OPEN: usize = 30;
const EACH: usize = 50;
/// The most definitions `/expand` returns.
const DEFINITIONS: usize = 200;
/// The most matches `/search` returns.
const MATCHES: usize = 500;
/// Lines shown after a definition's first one when Leña did not say where it ends.
const UNKNOWN_END: usize = 10;

/// A JSON success envelope.
///
/// Example: `ok(&state, "graph", payload)` gives `200` with `{"schema": "aldente/graph/v2", …}`.
fn ok<T: Serialize>(state: &AppState, tag: &str, data: T) -> Response {
    let info = state.repository.info.clone();
    json(StatusCode::OK, &Envelope::success(tag, Some(info), data))
}

/// A JSON failure envelope with an HTTP status.
///
/// Example: `err(StatusCode::NOT_FOUND, "show", ErrorCode::NotFound, "no such node")`.
fn err(status: StatusCode, tag: &str, code: ErrorCode, message: &str) -> Response {
    json(status, &Envelope::<()>::failure(tag, code, message))
}

fn json<T: Serialize>(status: StatusCode, envelope: &Envelope<T>) -> Response {
    (
        status,
        [(header::CONTENT_TYPE, "application/json")],
        serde_json::to_string(envelope).unwrap_or_default(),
    )
        .into_response()
}

/// A 404 for anything that is not there.
///
/// Example: `GET /api/v1/nope` gives `404` with a `not-found` error.
pub fn not_found(tag: &str, message: &str) -> Response {
    err(StatusCode::NOT_FOUND, tag, ErrorCode::NotFound, message)
}

/// The node ID in `id`, or the error response.
fn id(p: &Params, tag: &str) -> Result<NodeId, Box<Response>> {
    p.get("id").unwrap_or("").parse().map_err(|_| {
        Box::new(err(
            StatusCode::BAD_REQUEST,
            tag,
            ErrorCode::Usage,
            "id must be a node ID like go:main/run",
        ))
    })
}

/// `GET /graph?top=&open=`: the busiest modules and the calls between them,
/// with each module in `open` replaced by its busiest definitions.
///
/// Example: `?top=50` gives at most 50 modules, `truncated` if there are more.
pub async fn graph(State(s): St, RawQuery(q): RawQuery) -> Response {
    let p = Params::parse(q.as_deref());
    let top = p.get("top").and_then(|t| t.parse().ok()).unwrap_or(MODULES);
    let open: Result<Vec<NodeId>, _> = p.all("open").map(str::parse).collect();
    let Ok(open) = open else {
        return err(
            StatusCode::BAD_REQUEST,
            "graph",
            ErrorCode::Usage,
            "open must be a module ID like go:main",
        );
    };
    if open.len() > OPEN {
        return err(
            StatusCode::BAD_REQUEST,
            "graph",
            ErrorCode::Usage,
            "at most 30 modules can be open in place; close one first",
        );
    }
    ok(&s, "graph", s.repository.graph.unpacked(top, &open, EACH))
}

/// `GET /expand?id=`: a module's busiest definitions and the calls between them,
/// with the module itself if its code outside any definition makes calls.
///
/// Example: `?id=python:shop.cart`.
pub async fn expand(State(s): St, RawQuery(q): RawQuery) -> Response {
    let id = match id(&Params::parse(q.as_deref()), "graph") {
        Ok(id) => id,
        Err(res) => return *res,
    };
    match s.repository.graph.definitions(&id, DEFINITIONS) {
        Some(payload) => ok(&s, "graph", payload),
        None => not_found("graph", "no such module"),
    }
}

/// `GET /node?id=`: a node with its callers and callees.
///
/// Example: `?id=python:shop.cart/checkout`.
pub async fn node(State(s): St, RawQuery(q): RawQuery) -> Response {
    let id = match id(&Params::parse(q.as_deref()), "show") {
        Ok(id) => id,
        Err(res) => return *res,
    };
    match s.repository.graph.show(&id) {
        Some(found) => ok(&s, "show", found),
        None => not_found("show", "no such node"),
    }
}

/// `GET /impact?id=`: what calls a node, directly or through others.
///
/// Example: `?id=python:shop.cart/validate`.
pub async fn impact(State(s): St, RawQuery(q): RawQuery) -> Response {
    let id = match id(&Params::parse(q.as_deref()), "impact") {
        Ok(id) => id,
        Err(res) => return *res,
    };
    match s.repository.graph.impact(&id, MAX_NODES) {
        Some(found) => ok(&s, "impact", found),
        None => not_found("impact", "no such node"),
    }
}

/// `GET /search?q=&limit=`: nodes by name or ID.
///
/// Example: `?q=charge&limit=5`.
pub async fn search(State(s): St, RawQuery(q): RawQuery) -> Response {
    let p = Params::parse(q.as_deref());
    let limit = p.get("limit").and_then(|l| l.parse().ok());
    let limit = limit.unwrap_or(MATCHES).min(MATCHES);
    let text = p.get("q").unwrap_or("");
    ok(&s, "find", s.repository.graph.search(text, limit))
}

/// `GET /source?id=`: a definition's text, or a module's whole file, as plain
/// text; the `x-aldente-first-line` header says which line it starts at. Only
/// indexed files are served, and only while unchanged; IDs are never treated
/// as paths.
///
/// Example: `?id=clojure:shop.core/total` gives line 5 of `src/shop/core.clj`.
pub async fn source(State(s): St, RawQuery(q): RawQuery) -> Response {
    const TAG: &str = "source";
    let id = match id(&Params::parse(q.as_deref()), TAG) {
        Ok(id) => id,
        Err(res) => return *res,
    };
    let repo = &s.repository;
    let Some(loc) = repo.graph.node(&id).and_then(|n| n.loc.as_ref()) else {
        return not_found(TAG, "no source location for this ID");
    };
    let Some(hash) = repo.files.get(&loc.file) else {
        return not_found(TAG, "the file was not indexed");
    };
    let max = Limits::default().max_file_bytes;
    let Ok(bytes) = read_inside(&repo.root, &loc.file, max) else {
        return not_found(TAG, "the file cannot be read");
    };
    if blake3::hash(&bytes).to_hex().as_str() != hash {
        return err(
            StatusCode::CONFLICT,
            TAG,
            ErrorCode::Usage,
            "the file changed since it was indexed; start aldente again",
        );
    }
    let (first, last) = if id.is_module() {
        (1, usize::MAX)
    } else {
        let line = loc.line as usize;
        (
            line,
            loc.end_line.map_or(line + UNKNOWN_END, |l| l as usize),
        )
    };
    let text: String = String::from_utf8_lossy(&bytes)
        .lines()
        .skip(first.saturating_sub(1))
        .take(last.saturating_sub(first).saturating_add(1))
        .map(|l| format!("{l}\n"))
        .collect();
    let first_line = header::HeaderName::from_static("x-aldente-first-line");
    (
        [
            (header::CONTENT_TYPE, "text/plain; charset=utf-8".to_owned()),
            (first_line, first.to_string()),
        ],
        text,
    )
        .into_response()
}
