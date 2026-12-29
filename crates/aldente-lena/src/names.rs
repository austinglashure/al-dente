//! Names that work in Al Dente's IDs.

use std::collections::{BTreeSet, HashMap};

/// Names for Leña's modules, which are paths: `/` becomes `.`,
/// since in an ID a `/` ends the module. Where that makes two modules equal,
/// the dots a module had itself are written `%2E`.
///
/// Example: `src/a/test` is `src.a.test`; next to it, `src/a.test` is
/// `src.a%2Etest`.
pub fn module_names<'a>(modules: impl Iterator<Item = &'a str>) -> HashMap<&'a str, String> {
    let modules: BTreeSet<&str> = modules.filter(|m| !m.is_empty()).collect();
    let dotted = |m: &str| m.replace('/', ".");
    let mut count: HashMap<String, usize> = HashMap::new();
    for m in &modules {
        *count.entry(dotted(m)).or_default() += 1;
    }
    modules
        .into_iter()
        .map(|m| {
            let name = dotted(m);
            let name = if count.get(&name) > Some(&1) {
                dotted(&m.replace('.', "%2E"))
            } else {
                name
            };
            (m, name)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modules_that_would_share_a_name_stay_apart() {
        let names = module_names(["src/a/test", "src/a.test", "x/y", "b.c"].into_iter());
        assert_eq!(names["src/a/test"], "src.a.test");
        assert_eq!(names["src/a.test"], "src.a%2Etest");
        assert_eq!(names["x/y"], "x.y");
        assert_eq!(names["b.c"], "b.c", "untouched without a clash");
    }
}
