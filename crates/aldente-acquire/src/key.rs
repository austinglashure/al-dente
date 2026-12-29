//! The key of an index: it changes when `lena index` has to run again.

use aldente_model::RepoPath;

/// Domain separator, so these hashes never collide with other blake3 uses.
/// Bump it when every index has to be built again.
const DOMAIN: &str = "aldente index key v1";

/// `b3:` plus the blake3 hex of the programs `(name, content hash)` that
/// build the index and the files `(path, content hash)` it is built from.
/// Every field is length-prefixed so no two different inputs encode the same
/// bytes; both lists are sorted first, so order does not matter.
///
/// Example: `index_key(&[("lena", "9f…")], &[("src/a.clj", "af13…")])` gives
/// `"b3:5c0e…"` (64 hex digits after the prefix).
pub fn index_key(programs: &[(&str, String)], files: &[(RepoPath, String)]) -> String {
    let mut h = Fields(blake3::Hasher::new());
    h.text(DOMAIN);
    h.pairs(programs.iter().map(|(n, v)| (*n, v.as_str())).collect());
    h.pairs(
        files
            .iter()
            .map(|(p, v)| (p.as_str(), v.as_str()))
            .collect(),
    );
    format!("b3:{}", h.0.finalize().to_hex())
}

/// A hasher that writes length-prefixed fields.
struct Fields(blake3::Hasher);

impl Fields {
    /// Writes a number as 8 little-endian bytes.
    ///
    /// Example: `count(2)` writes `02 00 00 00 00 00 00 00`.
    fn count(&mut self, n: usize) {
        self.0.update(&(n as u64).to_le_bytes());
    }

    /// Writes the byte length, then the UTF-8 bytes.
    ///
    /// Example: `text("ab")` writes `02 00 00 00 00 00 00 00 61 62`.
    fn text(&mut self, s: &str) {
        self.count(s.len());
        self.0.update(s.as_bytes());
    }

    /// Writes the number of pairs, then each, sorted.
    fn pairs(&mut self, mut pairs: Vec<(&str, &str)>) {
        pairs.sort_unstable();
        self.count(pairs.len());
        for (a, b) in pairs {
            self.text(a);
            self.text(b);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(programs: &[(&str, &str)], files: &[(&str, &str)]) -> String {
        let programs: Vec<_> = programs.iter().map(|(n, v)| (*n, (*v).into())).collect();
        let files: Vec<_> = files
            .iter()
            .map(|(p, h)| (RepoPath::parse(p).unwrap(), (*h).into()))
            .collect();
        index_key(&programs, &files)
    }

    #[test]
    fn order_does_not_matter() {
        assert_eq!(
            key(&[("x", "1"), ("y", "2")], &[("a", "1"), ("b", "2")]),
            key(&[("y", "2"), ("x", "1")], &[("b", "2"), ("a", "1")])
        );
    }

    #[test]
    fn every_input_changes_the_key() {
        let base = key(&[("lena", "1")], &[("a", "1")]);
        assert!(base.starts_with("b3:") && base.len() == 67, "{base}");
        for other in [
            key(&[("lena", "2")], &[("a", "1")]),
            key(&[], &[("a", "1")]),
            key(&[("lena", "1")], &[("a", "2")]),
            key(&[("lena", "1")], &[("b", "1")]),
            key(&[("lena", "1")], &[]),
        ] {
            assert_ne!(other, base);
        }
    }

    #[test]
    fn field_boundaries_are_unambiguous() {
        assert_ne!(key(&[], &[("ab", "c")]), key(&[], &[("a", "bc")]));
        assert_ne!(key(&[("a", "b")], &[]), key(&[], &[("a", "b")]));
    }
}
