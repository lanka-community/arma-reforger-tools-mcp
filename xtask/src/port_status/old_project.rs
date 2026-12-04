use std::collections::{HashMap, HashSet};
use std::path::Path;

use regex::Regex;
use serde_json::Value;

use super::files::{files_under, names_under, read_text, relative, without_extension};
use super::ledger::{Kind, kind_id};
use super::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feature {
    pub kind: Kind,
    pub name: String,
    pub uri: Option<String>,
}

#[derive(Debug, Default)]
pub struct Count {
    pub calls: usize,
    pub errors: usize,
    pub sessions: HashSet<String>,
    pub last: String,
}

#[derive(Debug, Default)]
pub struct Usage {
    pub counts: HashMap<String, Count>,
    pub sessions: HashSet<String>,
    pub first: String,
    pub last: String,
}

const OLD_SERVER: &str = "enfusion-mcp";
const TOOL_PREFIX: &str = "mcp__enfusion-mcp__";

const TOOL_CALL: &str = r#"registerTool\(\s*"([a-z_]+)""#;
const TOOL_NAME_LINE: &str = r#"(?mR)^\s*name: "([a-z_]+)",?$"#;
const PROMPT_CALL: &str = r#"registerPrompt\(\s*"([a-z-]+)""#;
const RESOURCE_CALL: &str =
    r#"registerResource\(\s*"([a-z-]+)",\s*new ResourceTemplate\("([^"{]+)"#;
const PROMPT_COMMAND: &str = r"<command-name>/?(?:mcp__enfusion-mcp__|enfusion-mcp:)([a-z-]+)";

pub fn inventory(old_repo: &Path) -> Result<Vec<Feature>> {
    let mut features = Vec::new();
    let src = old_repo.join("src");
    let source = files_under(&src, ".ts")?
        .iter()
        .map(|file| read_text(file))
        .collect::<Result<Vec<_>>>()?
        .join("\n");

    let mut tools = first_groups(&source, TOOL_CALL)?;
    tools.extend(first_groups(&source, TOOL_NAME_LINE)?);
    add(&mut features, Kind::Tool, tools);
    add(
        &mut features,
        Kind::Prompt,
        first_groups(&source, PROMPT_CALL)?,
    );
    for found in regex(RESOURCE_CALL)?.captures_iter(&source) {
        if let (Some(name), Some(uri)) = (found.get(1), found.get(2)) {
            features.push(Feature {
                kind: Kind::Resource,
                name: name.as_str().to_owned(),
                uri: Some(uri.as_str().to_owned()),
            });
        }
    }

    let templates = src.join("templates");
    let template_names = files_under(&templates, ".ts")?
        .iter()
        .map(|file| without_extension(&relative(&templates, file)))
        .filter(|name| !name.contains("recipe"))
        .collect();
    let data = old_repo.join("data");
    let recipes = names_under(&data.join("recipes"), ".json")?;
    let patterns = names_under(&data.join("patterns"), ".json")?;
    let knowledge = names_under(&data.join("kb").join("patterns"), ".md")?;
    let animation = if src.join("animation").exists() {
        vec!["animation-graph-code".to_owned()]
    } else {
        Vec::new()
    };
    add(&mut features, Kind::Template, template_names);
    add(&mut features, Kind::Recipe, recipes);
    add(&mut features, Kind::Pattern, patterns);
    add(&mut features, Kind::Knowledge, knowledge);
    add(&mut features, Kind::Animation, animation);
    Ok(features)
}

pub fn read_usage(history_dir: &Path, features: &[Feature]) -> Result<Usage> {
    let mut usage = Usage::default();
    let resources: Vec<(&str, &str)> = features
        .iter()
        .filter_map(|feature| {
            let uri = feature.uri.as_deref().filter(|uri| !uri.is_empty())?;
            Some((feature.name.as_str(), uri))
        })
        .collect();
    let prompt_command = regex(PROMPT_COMMAND)?;
    let mut calls: HashMap<Option<String>, (String, bool)> = HashMap::new();
    let mut seen: HashSet<Option<String>> = HashSet::new();

    for file in files_under(history_dir, ".jsonl")? {
        let file_key = file.to_string_lossy().into_owned();
        for line in read_text(&file)?.split('\n') {
            let names_old_server = line.contains(OLD_SERVER);
            if !names_old_server && !line.contains("\"tool_result\"") {
                continue;
            }
            let Ok(record) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            let session = match record.get("sessionId") {
                None | Some(Value::Null) => file_key.clone(),
                Some(Value::String(id)) => id.clone(),
                Some(other) => other.to_string(),
            };
            let time = record
                .get("timestamp")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if names_old_server {
                usage.sessions.insert(session.clone());
                if !time.is_empty() && (usage.first.is_empty() || *time < *usage.first) {
                    time.clone_into(&mut usage.first);
                }
                if *time > *usage.last {
                    time.clone_into(&mut usage.last);
                }
            }
            let content = record.get("message").and_then(|m| m.get("content"));

            let slash_command_of_an_mcp_prompt =
                content.and_then(Value::as_str).unwrap_or_default();
            if let Some(prompt) = prompt_command
                .captures(slash_command_of_an_mcp_prompt)
                .and_then(|c| c.get(1))
                && seen.insert(id_key(record.get("uuid")))
            {
                count(
                    &mut usage,
                    format!("prompt:{}", prompt.as_str()),
                    &session,
                    time,
                );
            }

            let Some(Value::Array(blocks)) = content else {
                continue;
            };
            for block in blocks {
                let kind = block.get("type").and_then(Value::as_str);
                let id = id_key(block.get("id"));
                if kind == Some("tool_use") && !calls.contains_key(&id) {
                    let Some(key) = call_key(block, &resources) else {
                        continue;
                    };
                    calls.insert(id, (key.clone(), false));
                    count(&mut usage, key, &session, time);
                }
                let is_error = block.get("is_error") == Some(&Value::Bool(true));
                if kind == Some("tool_result") && is_error {
                    let call = calls.get_mut(&id_key(block.get("tool_use_id")));
                    if let Some((key, errors)) = call.filter(|(_, errors)| !*errors) {
                        *errors = true;
                        if let Some(entry) = usage.counts.get_mut(key) {
                            entry.errors += 1;
                        }
                    }
                }
            }
        }
    }
    Ok(usage)
}

pub fn suggest(feature: &Feature, usage: &Usage) -> String {
    let sessions = usage.sessions.len();
    let Some(tools) = consumers(feature) else {
        let key = format!("{}:{}", kind_id(feature.kind), feature.name);
        let Some(used) = usage.counts.get(&key) else {
            return format!("never used in {sessions} sessions, suggest: not needed");
        };
        let last: String = used.last.chars().take(10).collect();
        return format!(
            "used {} times in {} of {sessions} sessions, {} errors, last {last}, suggest: port",
            used.calls,
            used.sessions.len(),
            used.errors
        );
    };
    if tools.is_empty() {
        return "no old tool uses it, suggest: not needed".to_owned();
    }
    let used: Vec<(&str, usize)> = tools
        .iter()
        .map(|&tool| {
            let calls = usage
                .counts
                .get(&format!("tool:{tool}"))
                .map_or(0, |c| c.calls);
            (tool, calls)
        })
        .filter(|&(_, calls)| calls > 0)
        .collect();
    if used.is_empty() {
        return format!(
            "its tools ({}) were never used in {sessions} sessions, suggest: not needed",
            tools.join(", ")
        );
    }
    let through: Vec<String> = used
        .iter()
        .map(|(tool, calls)| format!("{tool} ({calls} calls)"))
        .collect();
    let names: Vec<&str> = used.iter().map(|&(tool, _)| tool).collect();
    format!(
        "used through {}, suggest: decide together with {}",
        through.join(", "),
        names.join(", ")
    )
}

fn consumers(feature: &Feature) -> Option<&'static [&'static str]> {
    match feature.kind {
        Kind::Template => match feature.name.as_str() {
            "config" => Some(&["config_create"]),
            "gproj" => Some(&["mod"]),
            "layout" => Some(&["layout_create", "layout_recipe"]),
            "localization" => Some(&[]),
            "prefab" => Some(&["prefab"]),
            "scenario" => Some(&["scenario_create"]),
            "script" => Some(&["script_create", "mod"]),
            "server-config" => Some(&["server_config"]),
            _ => None,
        },
        Kind::Recipe if feature.name.starts_with("gamemode/") => Some(&["gamemode_scaffold"]),
        Kind::Recipe if feature.name.starts_with("ui/") => Some(&["layout_recipe"]),
        Kind::Recipe => Some(&["prefab"]),
        Kind::Pattern => Some(&["mod"]),
        Kind::Knowledge => Some(&["wb_knowledge"]),
        Kind::Animation => Some(&["animation_graph"]),
        Kind::Tool | Kind::Prompt | Kind::Resource => None,
    }
}

fn call_key(block: &Value, resources: &[(&str, &str)]) -> Option<String> {
    let name = block
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let input = block.get("input");
    if let Some(tool) = name.strip_prefix(TOOL_PREFIX) {
        return Some(format!("tool:{tool}"));
    }
    let server = input.and_then(|i| i.get("server")).and_then(Value::as_str);
    if name != "ReadMcpResourceTool" || server != Some(OLD_SERVER) {
        return None;
    }
    let uri = input.and_then(|i| i.get("uri")).and_then(Value::as_str)?;
    let (resource, _) = resources.iter().find(|(_, start)| uri.starts_with(start))?;
    Some(format!("resource:{resource}"))
}

fn id_key(value: Option<&Value>) -> Option<String> {
    value.map(Value::to_string)
}

fn count(usage: &mut Usage, key: String, session: &str, time: &str) {
    let entry = usage.counts.entry(key).or_default();
    entry.calls += 1;
    entry.sessions.insert(session.to_owned());
    if *time > *entry.last {
        time.clone_into(&mut entry.last);
    }
}

fn add(features: &mut Vec<Feature>, kind: Kind, mut names: Vec<String>) {
    names.sort();
    names.dedup();
    features.extend(names.into_iter().map(|name| Feature {
        kind,
        name,
        uri: None,
    }));
}

fn first_groups(text: &str, pattern: &'static str) -> Result<Vec<String>> {
    Ok(regex(pattern)?
        .captures_iter(text)
        .filter_map(|found| found.get(1))
        .map(|group| group.as_str().to_owned())
        .collect())
}

fn regex(pattern: &'static str) -> Result<Regex> {
    Regex::new(pattern).map_err(|source| Error::BadRegex { pattern, source })
}

#[cfg(test)]
#[path = "old_project_tests.rs"]
mod tests;
