use std::collections::HashMap;

use serde::Deserialize;

use super::{Error, Result};

const CLASSES_JSONL: &str = include_str!("classes.jsonl");

pub(super) struct Classes {
    classes: Vec<Class>,

    by_name: HashMap<String, usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Class {
    pub(super) name: String,
    pub(super) source: Source,

    #[serde(default)]
    pub(super) brief: String,

    #[serde(default)]
    pub(super) description: String,

    #[serde(default)]
    pub(super) parents: Vec<String>,

    #[serde(default)]
    pub(super) children: Vec<String>,

    #[serde(default)]
    pub(super) group: String,
    pub(super) source_file: String,

    #[serde(default)]
    pub(super) methods: Vec<Method>,

    #[serde(default)]
    pub(super) protected_methods: Vec<Method>,

    #[serde(default)]
    pub(super) static_methods: Vec<Method>,

    #[serde(default)]
    pub(super) protected_static_methods: Vec<Method>,

    #[serde(default)]
    pub(super) properties: Vec<Property>,

    #[serde(default)]
    pub(super) protected_properties: Vec<Property>,
    pub(super) docs_url: String,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Source {
    Enfusion,
    Arma,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Method {
    pub(super) name: String,
    pub(super) signature: String,

    #[serde(default)]
    pub(super) description: String,
}

#[derive(Deserialize)]
pub(super) struct Property {
    pub(super) name: String,

    #[serde(rename = "type", default)]
    pub(super) kind: String,

    #[serde(default)]
    pub(super) description: String,
}

impl Classes {
    pub(super) fn load() -> Result<Self> {
        let classes = CLASSES_JSONL
            .lines()
            .enumerate()
            .map(|(index, line)| {
                serde_json::from_str(line).map_err(|error| Error::BadClassLine {
                    line: index + 1,
                    error,
                })
            })
            .collect::<Result<Vec<Class>>>()?;
        let mut by_name: HashMap<String, usize> = HashMap::new();
        for (index, class) in classes.iter().enumerate() {
            by_name.entry(class.name.to_lowercase()).or_insert(index);
        }
        Ok(Self { classes, by_name })
    }

    pub(super) fn all(&self) -> &[Class] {
        &self.classes
    }

    pub(super) fn find(&self, name: &str) -> Option<&Class> {
        let index = self.by_name.get(&name.to_lowercase())?;
        self.classes.get(*index)
    }

    pub(super) fn ancestors<'a>(&'a self, class: &'a Class) -> Vec<&'a str> {
        let mut names: Vec<&str> = Vec::new();
        let mut current = class;
        while let Some(parent) = current.parents.first() {
            if parent.eq_ignore_ascii_case(&class.name)
                || names.iter().any(|name| name.eq_ignore_ascii_case(parent))
            {
                break;
            }
            names.push(parent);
            let Some(next) = self.find(parent) else {
                break;
            };
            current = next;
        }
        names
    }
}

impl Class {
    pub(super) fn method_groups(&self) -> [(&'static str, &[Method]); 4] {
        [
            ("Methods", &self.methods),
            ("Protected methods", &self.protected_methods),
            ("Static methods", &self.static_methods),
            ("Protected static methods", &self.protected_static_methods),
        ]
    }

    pub(super) fn property_groups(&self) -> [(&'static str, &[Property]); 2] {
        [
            ("Properties", &self.properties),
            ("Protected properties", &self.protected_properties),
        ]
    }
}

impl Source {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Enfusion => "Enfusion engine",
            Self::Arma => "Arma Reforger",
        }
    }
}
