//! The server over a real loopback socket with raw HTTP/1.1 requests.

use std::io::{Read, Write};
use std::net::TcpStream;

use aldente_model::{Location, Node, NodeId};

use super::*;

/// A handler that always panics, mounted only in tests.
///
/// Example: `GET /api/v1/__panic` gives 500.
pub(crate) async fn panics() -> &'static str {
    panic!("handler panic for tests")
}

/// A handler that computes for two seconds without yielding.
/// Mounted only in tests.
///
/// Example: `GET /api/v1/__busy` answers after 2 s.
pub(crate) async fn busy() -> &'static str {
    std::thread::sleep(std::time::Duration::from_secs(2));
    "done"
}

/// More slow requests than worker threads must not stop a cheap one.
#[test]
fn slow_handlers_do_not_starve_other_requests() {
    let s = start("busy");
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get());
    let port = s.port;
    let headers = s.good();
    let slow: Vec<_> = (0..workers + 4)
        .map(|_| {
            let h = headers.clone();
            std::thread::spawn(move || {
                let refs: Vec<(&str, &str)> =
                    h.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
                get(port, "/api/v1/__busy", &refs)
            })
        })
        .collect();
    std::thread::sleep(std::time::Duration::from_millis(300));
    let t = std::time::Instant::now();
    let (status, _, _) = s.ok_get("/api/v1/graph");
    assert_eq!(status, 200);
    assert!(
        t.elapsed() < std::time::Duration::from_millis(1000),
        "{:?}",
        t.elapsed()
    );
    for h in slow {
        assert_eq!(h.join().unwrap().0, 200);
    }
}

/// A repository with one file and two functions, `f` calling `g`.
///
/// Example: `fixture("source")` holds `src/a.clj` and `secret.txt`.
fn fixture(name: &str) -> Repository {
    let root = std::env::temp_dir().join(format!("aldente-server-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("src")).unwrap();
    let src =
        "(ns a)\n\n(defn f\n  \"<script>alert(1)</script>\"\n  [x]\n  (g x))\n\n(defn g [x] x)\n";
    std::fs::write(root.join("src/a.clj"), src).unwrap();
    std::fs::write(root.join("secret.txt"), "do not serve").unwrap();
    let id = |s: &str| s.parse::<NodeId>().unwrap();
    let node = |s: &str, file: &str, line, end_line| Node {
        loc: Some(Location {
            file: RepoPath::parse(file).unwrap(),
            line,
            end_line: Some(end_line),
        }),
        doc: Some("<script>alert(1)</script>".into()),
        ..Node::new(id(s))
    };
    let nodes = vec![
        node("clojure:a/f", "src/a.clj", 3, 6),
        node("clojure:a/g", "src/a.clj", 8, 8),
        // A store that names a file which was not walked.
        node("clojure:b/secret", "secret.txt", 1, 1),
    ];
    let hash = blake3::hash(src.as_bytes()).to_hex().to_string();
    Repository {
        info: SnapshotInfo {
            key: "b3:00".into(),
            repo: root.display().to_string(),
            rev: None,
            analyzer: "test".into(),
        },
        root: root.canonicalize().unwrap(),
        graph: Graph::new(nodes, [(id("clojure:a/f"), id("clojure:a/g"))]),
        files: [(RepoPath::parse("src/a.clj").unwrap(), hash)].into(),
    }
}

/// A running server: its port and token. The runtime lives on a background thread.
struct Running {
    port: u16,
    token: String,
    root: PathBuf,
}

/// Starts a server for `fixture(name)` on a free port.
///
/// Example: `start("guard")`.
fn start(name: &str) -> Running {
    let repository = fixture(name);
    let root = repository.root.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let state = |port| AppState {
            repository,
            token: "t0k3n".into(),
            port,
            timings: false,
        };
        let _ = run(state, 0, |url| {
            let rest = url.trim_start_matches("http://127.0.0.1:");
            let port: u16 = rest.split('/').next().unwrap().parse().unwrap();
            tx.send(port).unwrap();
        });
    });
    let port = rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap();
    Running {
        port,
        token: "t0k3n".into(),
        root,
    }
}

/// A raw GET; returns status, lowercased header block, body.
///
/// Example: `get(port, "/api/v1/graph", &[("Host", "127.0.0.1:1"), …])`.
fn get(port: u16, path: &str, headers: &[(&str, &str)]) -> (u16, String, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let mut req = format!("GET {path} HTTP/1.1\r\nConnection: close\r\n");
    for (k, v) in headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    req.push_str("\r\n");
    stream.write_all(req.as_bytes()).unwrap();
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).unwrap();
    let raw = String::from_utf8_lossy(&raw).into_owned();
    let (head, body) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
    let status = head
        .split_whitespace()
        .nth(1)
        .unwrap_or("0")
        .parse()
        .unwrap();
    (status, head.to_lowercase(), body.to_owned())
}

impl Running {
    /// The headers a legitimate UI request carries.
    fn good(&self) -> Vec<(String, String)> {
        vec![
            ("Host".into(), format!("127.0.0.1:{}", self.port)),
            ("x-aldente-token".into(), self.token.clone()),
        ]
    }

    /// A GET with the legitimate headers.
    fn ok_get(&self, path: &str) -> (u16, String, String) {
        let h = self.good();
        let refs: Vec<(&str, &str)> = h.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        get(self.port, path, &refs)
    }
}

/// Hostile case 9: a wrong `Host`, a missing token and a foreign `Origin`
/// are each rejected; the legitimate request passes.
#[test]
fn hostile_9_host_token_and_origin_are_checked() {
    let s = start("guard");
    let host = format!("127.0.0.1:{}", s.port);
    let (status, head, _) = s.ok_get("/api/v1/graph");
    assert_eq!(status, 200);
    assert!(
        head.contains("content-security-policy: default-src 'self'"),
        "{head}"
    );
    assert!(head.contains("x-content-type-options: nosniff"));
    assert!(
        !head.contains("access-control-allow-origin"),
        "no CORS headers"
    );

    let wrong_host = get(
        s.port,
        "/api/v1/graph",
        &[("Host", "evil.example"), ("x-aldente-token", &s.token)],
    );
    assert_eq!(wrong_host.0, 403);
    let rebinding = get(
        s.port,
        "/",
        &[("Host", &format!("evil.example:{}", s.port))],
    );
    assert_eq!(rebinding.0, 403, "static files check Host too");
    let no_token = get(s.port, "/api/v1/graph", &[("Host", &host)]);
    assert_eq!(no_token.0, 401);
    let bad_token = get(
        s.port,
        "/api/v1/graph",
        &[("Host", &host), ("x-aldente-token", "guess")],
    );
    assert_eq!(bad_token.0, 401);
    let foreign = get(
        s.port,
        "/api/v1/graph",
        &[
            ("Host", &host),
            ("x-aldente-token", &s.token),
            ("Origin", "http://evil.example"),
        ],
    );
    assert_eq!(foreign.0, 403);
    let own_origin = get(
        s.port,
        "/api/v1/graph",
        &[
            ("Host", &host),
            ("x-aldente-token", &s.token),
            ("Origin", &format!("http://{host}")),
        ],
    );
    assert_eq!(own_origin.0, 200);
}

#[test]
fn source_is_served_by_id_and_only_from_indexed_files() {
    let s = start("source");
    let (status, head, body) = s.ok_get("/api/v1/source?id=clojure%3Aa%2Ff");
    assert_eq!(status, 200);
    assert!(head.contains("content-type: text/plain"), "{head}");
    assert!(head.contains("x-aldente-first-line: 3"), "{head}");
    assert_eq!(
        body,
        "(defn f\n  \"<script>alert(1)</script>\"\n  [x]\n  (g x))\n"
    );
    // A module is its whole file.
    let (_, head, body) = s.ok_get("/api/v1/source?id=clojure%3Aa");
    assert!(head.contains("x-aldente-first-line: 1"), "{head}");
    assert_eq!(
        body,
        std::fs::read_to_string(s.root.join("src/a.clj")).unwrap()
    );
    for crafted in [
        "src%2Fa.clj",
        "secret.txt",
        "..%2F..%2Fetc%2Fpasswd",
        "clojure%3A..%2F..%2Fsecret.txt",
        "%2Fetc%2Fpasswd",
        "clojure%3Ab%2Fsecret",
    ] {
        let (status, _, body) = s.ok_get(&format!("/api/v1/source?id={crafted}"));
        assert!(status == 404 || status == 400, "{crafted}: {status}");
        assert!(!body.contains("do not serve"), "{crafted}");
    }
    std::fs::write(s.root.join("src/a.clj"), "changed").unwrap();
    assert_eq!(s.ok_get("/api/v1/source?id=clojure%3Aa%2Fg").0, 409);
}

#[test]
fn a_handler_panic_is_a_500_and_the_server_keeps_serving() {
    let s = start("panic");
    assert_eq!(s.ok_get("/api/v1/__panic").0, 500);
    assert_eq!(s.ok_get("/api/v1/graph").0, 200);
}

/// Every answer the UI reads matches its published schema.
#[test]
fn answers_match_the_schemas() {
    let s = start("schemas");
    for (path, name) in [
        ("graph", "graph"),
        ("graph?top=1", "graph"),
        ("graph?open=clojure:a&open=clojure:b", "graph"),
        ("expand?id=clojure:a", "graph"),
        ("node?id=clojure:a/f", "show"),
        ("node?id=clojure:a", "show"),
        ("search?q=F&limit=1", "find"),
        ("impact?id=clojure:a/f", "impact"),
        ("impact?id=clojure:a", "impact"),
    ] {
        let (status, _, body) = s.ok_get(&format!("/api/v1/{path}"));
        assert_eq!(status, 200, "{path}");
        let env: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(env["schema"], format!("aldente/{name}/v2"));
        for (name, value) in [("envelope", &env), (name, &env["data"])] {
            let schema = aldente_model::schema::schema_by_name(name).unwrap();
            let validator = jsonschema::validator_for(&schema).unwrap();
            assert!(validator.is_valid(value), "{path}: {value:#}");
        }
    }
    let too_many = format!("graph?{}", "open=go:a&".repeat(31));
    for (path, status) in [
        ("node?id=clojure:a/nope", 404),
        ("expand?id=clojure:a/f", 404),
        ("node", 400),
        ("impact?id=clojure:a/nope", 404),
        ("graph?open=nonsense", 400),
        (&too_many, 400),
        ("nope", 404),
    ] {
        assert_eq!(s.ok_get(&format!("/api/v1/{path}")).0, status, "{path}");
    }
}

#[test]
fn the_ui_is_served_with_a_strict_policy() {
    let s = start("ui");
    let (status, head, body) = get(s.port, "/", &[("Host", &format!("localhost:{}", s.port))]);
    assert_eq!(status, 200);
    assert!(head.contains("content-type: text/html"));
    assert!(head.contains("frame-ancestors 'none'"));
    assert!(body.contains("<html"));
}

#[test]
fn the_tab_icon_is_served() {
    let s = start("icon");
    let host = format!("127.0.0.1:{}", s.port);
    let (_, _, page) = get(s.port, "/", &[("Host", &host)]);
    assert!(page.contains(r#"rel="icon""#) && page.contains("/logo.svg"));
    let (status, head, body) = get(s.port, "/logo.svg", &[("Host", &host)]);
    assert_eq!(status, 200);
    assert!(head.contains("content-type: image/svg+xml"), "{head}");
    assert!(body.contains("<svg"));
}

#[test]
fn tokens_are_long_and_differ() {
    let a = new_token();
    assert_eq!(a.len(), 32);
    assert_ne!(a, new_token());
}
