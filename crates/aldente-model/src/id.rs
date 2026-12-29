//! Public node identifiers: readable strings, stable across runs and machines.

use std::borrow::Cow;
use std::fmt;
use std::str::FromStr;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use thiserror::Error;

/// Why a string or a set of parts is not a valid ID.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("not a node ID, bad {part}: {value:?}")]
pub struct IdError {
    part: &'static str,
    value: String,
}

/// `<language>:<module>`, e.g. `clojure:shop.core`, or
/// `<language>:<module>/<name>` for a definition in it, e.g.
/// `python:shop.cart/Cart.add`. The language is Leña's name for it.
///
/// A module contains no `/`, so the first one starts the name, which may
/// contain anything.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId {
    lang: String,
    module: String,
    name: Option<String>,
}

/// Rejects a part that is empty or contains one of `reserved`.
///
/// Example: `plain("module", "a/b", &['/'])` is an error.
fn plain(part: &'static str, value: &str, reserved: &[char]) -> Result<String, IdError> {
    if value.is_empty() || value.contains(reserved) {
        return Err(IdError {
            part,
            value: value.to_owned(),
        });
    }
    Ok(value.to_owned())
}

impl NodeId {
    /// A module's ID.
    ///
    /// Example: `NodeId::module("rust", "till::tax")` is `rust:till::tax`.
    pub fn module(lang: &str, module: &str) -> Result<NodeId, IdError> {
        Ok(NodeId {
            lang: plain("language", lang, &[':', '/'])?,
            module: plain("module", module, &['/'])?,
            name: None,
        })
    }

    /// The ID of a definition in this module.
    ///
    /// Example: `shop.with_name("total")` is `clojure:shop/total`.
    pub fn with_name(&self, name: &str) -> Result<NodeId, IdError> {
        Ok(NodeId {
            name: Some(plain("name", name, &[])?),
            ..self.clone()
        })
    }

    /// The module this is, or is defined in.
    ///
    /// Example: for `clojure:shop/total`, `clojure:shop`.
    pub fn to_module(&self) -> NodeId {
        NodeId {
            name: None,
            ..self.clone()
        }
    }

    /// Whether this names a module.
    pub fn is_module(&self) -> bool {
        self.name.is_none()
    }

    /// The language, as Leña names it.
    pub fn lang(&self) -> &str {
        &self.lang
    }

    /// The module's name.
    pub fn module_name(&self) -> &str {
        &self.module
    }

    /// The definition's name; the module's for a module.
    ///
    /// Example: `add` for `python:cart/add`, `cart` for `python:cart`.
    pub fn name(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.module)
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.lang, self.module)?;
        match &self.name {
            Some(name) => write!(f, "/{name}"),
            None => Ok(()),
        }
    }
}

impl FromStr for NodeId {
    type Err = IdError;

    fn from_str(s: &str) -> Result<NodeId, IdError> {
        let (lang, rest) = s.split_once(':').unwrap_or(("", s));
        match rest.split_once('/') {
            None => NodeId::module(lang, rest),
            Some((module, name)) => NodeId::module(lang, module)?.with_name(name),
        }
    }
}

impl Serialize for NodeId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for NodeId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

impl JsonSchema for NodeId {
    fn schema_name() -> Cow<'static, str> {
        "NodeId".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "description": "`<language>:<module>` or `<language>:<module>/<name>`."
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn ids_have_a_language_a_module_and_maybe_a_name() {
        let id: NodeId = "rust:till::tax/Rate.of".parse().unwrap();
        assert_eq!((id.lang(), id.module_name()), ("rust", "till::tax"));
        assert_eq!(id.name(), "Rate.of");
        assert_eq!(id.to_module().to_string(), "rust:till::tax");
        assert_eq!(id.to_module().name(), "till::tax");
        assert!(!id.is_module() && id.to_module().is_module());
        let divide: NodeId = "clojure:clojure.core//".parse().unwrap();
        assert_eq!(divide.name(), "/");
    }

    #[test]
    fn what_is_not_an_id_is_refused() {
        for s in ["", "a", ":a", "a:", "a:/f", "a:m/", "/etc/passwd", "a/b:c"] {
            assert!(s.parse::<NodeId>().is_err(), "{s:?}");
        }
        assert!(NodeId::module("go", "a/b").is_err());
    }

    proptest! {
        #[test]
        fn ids_round_trip(lang in "[a-z]{1,8}", module in "[^/]{1,12}", name in proptest::option::of("\\PC{1,12}")) {
            let mut id = NodeId::module(&lang, &module).unwrap();
            if let Some(n) = name {
                id = id.with_name(&n).unwrap();
            }
            prop_assert_eq!(id.to_string().parse::<NodeId>().unwrap(), id.clone());
            let json = serde_json::to_string(&id).unwrap();
            prop_assert_eq!(serde_json::from_str::<NodeId>(&json).unwrap(), id);
        }
    }
}
