//! Reading what a Leña adapter prints: one EDN transaction per line on
//! stdout, `;@FILE_DONE:` markers after each file, `@DIAG:` lines on stderr.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use aldente_acquire::edn::{self, Edn};
use lena_protocol::sidecar::{DiagnosticEvent, FileDoneMarker};

/// A module, function, class or external name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Symbol {
    /// Without `:type/`, e.g. `function`; empty on externals.
    pub entity_type: String,
    /// Without `:kind/`, e.g. `method`.
    pub kind: Option<String>,
    pub name: String,
    pub module: String,
    pub container: Option<String>,
    pub external: bool,
    pub private: bool,
    pub signature: Option<String>,
    pub doc: Option<String>,
    pub file: String,
    pub line: u32,
    pub col: u32,
    pub end: Option<(u32, u32)>,
}

/// One call site. The ends are Leña's entity IDs; the callee may name an
/// entity the adapter never defines (see [`crate::map`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Call {
    pub caller: u64,
    pub callee: u64,
    pub file: String,
    pub line: u32,
    pub col: u32,
}

/// Everything one adapter run printed.
#[derive(Debug, Default)]
pub struct Facts {
    pub symbols: HashMap<u64, Symbol>,
    pub calls: Vec<Call>,
    /// Repo-relative paths of the files the adapter finished.
    pub done: BTreeSet<String>,
    pub diagnostics: Vec<DiagnosticEvent>,
    /// Attributes and values this reader has no place for, with a count each.
    pub unknown: BTreeMap<String, usize>,
}

/// Attributes that carry nothing the graph needs.
const IGNORED: &[&str] = &[
    "call/status",
    "code/hash",
    "code/raw",
    "entity/language",
    "parent/entity",
    "symbol/fqsn",
    "symbol/submodule",
];

/// Reads an adapter's output. Lines that are not facts are counted in
/// [`Facts::unknown`], never dropped silently.
///
/// Example: `read("[[:db/add 1 :entity/type :type/module] …]", "")` gives one symbol.
pub fn read(stdout: &str, stderr: &str) -> Facts {
    let mut facts = Facts::default();
    for line in stdout.lines().filter(|l| !l.trim().is_empty()) {
        if let Some(done) = FileDoneMarker::parse_marker_line(line) {
            facts.done.insert(done.rel_path);
        } else if !line.starts_with(';') {
            read_line(&mut facts, line);
        }
    }
    facts.diagnostics = stderr
        .lines()
        .filter_map(DiagnosticEvent::parse_line)
        .collect();
    facts
}

/// Reads one transaction. The adapters put one entity on a line, but nothing
/// here relies on that.
fn read_line(facts: &mut Facts, line: &str) {
    let forms = edn::read_first(line);
    let Ok(Some(Edn::Vector(adds))) = forms else {
        note(facts, "unreadable line");
        return;
    };
    let mut entities: BTreeMap<u64, (Symbol, Call, bool)> = BTreeMap::new();
    for add in &adds {
        let Some((id, attr, value)) = add_parts(add) else {
            note(facts, "unreadable fact");
            continue;
        };
        let (symbol, call, is_call) = entities.entry(id).or_default();
        if attr == "entity/type" && *value == Edn::Keyword("type/call-site".into()) {
            *is_call = true;
        } else if set(symbol, call, attr, value).is_none() && !IGNORED.contains(&attr) {
            note(facts, &format!(":{attr}"));
        }
    }
    for (id, (symbol, call, is_call)) in entities {
        if is_call {
            facts.calls.push(call);
        } else {
            keep_first(&mut facts.symbols, id, symbol);
        }
    }
}

fn note(facts: &mut Facts, what: &str) {
    *facts.unknown.entry(what.to_owned()).or_default() += 1;
}

/// `[:db/add 7 :symbol/name "f"]` as `(7, "symbol/name", Str("f"))`.
fn add_parts(add: &Edn) -> Option<(u64, &str, &Edn)> {
    match add.items()? {
        [Edn::Keyword(op), Edn::Number(id), Edn::Keyword(attr), value] if op == "db/add" => {
            Some((id.parse().ok()?, attr, value))
        }
        _ => None,
    }
}

/// Stores one value; `None` when the attribute or the value's type is unknown.
fn set(symbol: &mut Symbol, call: &mut Call, attr: &str, value: &Edn) -> Option<()> {
    let text = || value.as_str().map(str::to_owned);
    let number = || match value {
        Edn::Number(n) => n.parse::<u32>().ok(),
        _ => None,
    };
    let entity = || match value {
        Edn::Number(n) => n.parse::<u64>().ok(),
        _ => None,
    };
    let word = |prefix: &str| match value {
        Edn::Keyword(k) => k.strip_prefix(prefix).map(str::to_owned),
        _ => None,
    };
    match attr {
        "entity/type" => symbol.entity_type = word("type/")?,
        "symbol/kind" => symbol.kind = Some(word("kind/")?),
        "symbol/name" => symbol.name = text()?,
        "symbol/module" => symbol.module = text()?,
        "symbol/container" => symbol.container = Some(text()?),
        "symbol/external" => symbol.external = *value == Edn::Bool(true),
        "symbol/visibility" => symbol.private = word("vis/")? == "private",
        "code/signature" => symbol.signature = Some(text()?),
        "doc/text" => symbol.doc = Some(text()?),
        "location/file" => {
            symbol.file = text()?;
            call.file.clone_from(&symbol.file);
        }
        "location/start-line" => {
            symbol.line = number()?;
            call.line = symbol.line;
        }
        "location/start-col" => {
            symbol.col = number()?;
            call.col = symbol.col;
        }
        "location/end-line" => symbol.end = Some((number()?, symbol.end.map_or(1, |e| e.1))),
        "location/end-col" => {
            let col = number()?;
            symbol.end = Some((symbol.end.map_or(symbol.line, |e| e.0), col));
        }
        "call/caller" => call.caller = entity()?,
        "call/callee" => call.callee = entity()?,
        _ => return None,
    }
    Some(())
}

/// Keeps one definition per entity: a real one over an external stub, else
/// the first by position, so the order files arrive in does not matter.
fn keep_first(symbols: &mut HashMap<u64, Symbol>, id: u64, new: Symbol) {
    let rank = |s: &Symbol| (s.external, s.file.clone(), s.line, s.col);
    match symbols.get(&id) {
        Some(old) if rank(old) <= rank(&new) => {}
        _ => {
            symbols.insert(id, new);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_symbols_calls_markers_and_diagnostics() {
        let out = r#"[[:db/add 1 :entity/type :type/function] [:db/add 1 :symbol/name "a \"q\"\nb"] [:db/add 1 :symbol/module "m"] [:db/add 1 :location/file "m.py"] [:db/add 1 :location/start-line 3] [:db/add 1 :location/start-col 5]]
[[:db/add 9 :entity/type :type/call-site] [:db/add 9 :call/caller 1] [:db/add 9 :call/callee 2] [:db/add 9 :location/file "m.py"] [:db/add 9 :location/start-line 4] [:db/add 9 :location/start-col 7]]
;@FILE_DONE:{"file":"/r/m.py","rel_path":"m.py","bytes":1,"facts":2}
"#;
        let err = "@PROG:{\"v\":2}\n@DIAG:{\"v\":2,\"level\":\"error\",\"file\":\"x.py\",\"message\":\"no\"}\n";
        let f = read(out, err);
        assert_eq!(f.symbols[&1].name, "a \"q\"\nb");
        assert_eq!((f.symbols[&1].line, f.symbols[&1].col), (3, 5));
        assert_eq!(
            (f.calls[0].caller, f.calls[0].callee, f.calls[0].line),
            (1, 2, 4)
        );
        assert!(f.done.contains("m.py"));
        assert_eq!(f.diagnostics[0].message, "no");
        assert!(f.unknown.is_empty(), "{:?}", f.unknown);
    }

    #[test]
    fn what_it_cannot_place_is_counted() {
        let f = read("[[:db/add 1 :new/attr 5] [:db/add x]]\nnoise\n", "");
        let kinds: Vec<&str> = f.unknown.keys().map(String::as_str).collect();
        assert_eq!(kinds, [":new/attr", "unreadable fact", "unreadable line"]);
    }

    #[test]
    fn a_definition_beats_a_stub_and_the_first_definition_wins() {
        let at = |line: u32| {
            format!(
                "[[:db/add 1 :symbol/name \"f\"] [:db/add 1 :location/file \"a\"] [:db/add 1 :location/start-line {line}]]\n"
            )
        };
        let stub = "[[:db/add 1 :symbol/name \"f\"] [:db/add 1 :symbol/external true]]\n";
        for text in [
            format!("{stub}{}{}", at(9), at(2)),
            format!("{}{}{stub}", at(2), at(9)),
        ] {
            let f = read(&text, "");
            assert_eq!((f.symbols[&1].external, f.symbols[&1].line), (false, 2));
        }
    }
}
