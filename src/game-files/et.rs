use std::fmt::Write as _;

const MAX_DEPTH: usize = 64;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub(super) enum ParseError {
    #[error("line {line} has a quote that does not close")]
    OpenQuote { line: usize },
    #[error("line {line} has a }} with no {{ before it")]
    ExtraClose { line: usize },
    #[error("a {{ is not closed at the end of the file")]
    NotClosed,
    #[error("line {line} is more than {MAX_DEPTH} blocks deep")]
    TooDeep { line: usize },
    #[error("it does not hold one object, such as `GenericEntity {{ ... }}`")]
    NoObject,
}

#[derive(Debug)]
struct Block {
    header: Vec<String>,
    entries: Vec<Entry>,
}

#[derive(Debug)]
enum Entry {
    Line(Vec<String>),
    Block(Block),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Object,
    List,
}

pub(super) struct Prefab {
    root: Block,
    parent: Option<String>,
}

impl Prefab {
    pub(super) fn parse(text: &str) -> Result<Self, ParseError> {
        let mut entries = parse_entries(text)?;
        let (Some(Entry::Block(mut root)), true) = (entries.pop(), entries.is_empty()) else {
            return Err(ParseError::NoObject);
        };
        let parent = match root.header.as_slice() {
            [kind, colon, parent] if colon == ":" => {
                let parent = parent.trim_matches('"').to_owned();
                root.header = vec![kind.clone()];
                Some(parent)
            }
            _ => None,
        };
        Ok(Self { root, parent })
    }

    pub(super) fn parent(&self) -> Option<&str> {
        self.parent.as_deref()
    }
}

#[derive(Clone, Copy)]
enum Token<'a> {
    Word(&'a str),
    Open,
    Close,
    LineEnd,
}

fn tokens(text: &str) -> Result<Vec<(Token<'_>, usize)>, ParseError> {
    let mut tokens = Vec::new();
    let mut line = 1;
    let mut chars = text.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        match c {
            '\n' => {
                tokens.push((Token::LineEnd, line));
                line += 1;
            }
            '{' => tokens.push((Token::Open, line)),
            '}' => tokens.push((Token::Close, line)),
            c if c.is_whitespace() => {}
            '"' => {
                let first_line = line;
                let mut escaped = false;
                let mut end = None;
                for (at, c) in chars.by_ref() {
                    if c == '\n' {
                        line += 1;
                    }
                    match c {
                        '\\' if !escaped => escaped = true,
                        '"' if !escaped => {
                            end = Some(at + 1);
                            break;
                        }
                        _ => escaped = false,
                    }
                }
                let word = end
                    .and_then(|end| text.get(start..end))
                    .ok_or(ParseError::OpenQuote { line: first_line })?;
                tokens.push((Token::Word(word), first_line));
            }
            _ => {
                let mut end = start + c.len_utf8();
                while let Some(&(at, next)) = chars.peek() {
                    if next.is_whitespace() || matches!(next, '{' | '}' | '"') {
                        break;
                    }
                    end = at + next.len_utf8();
                    chars.next();
                }
                if let Some(word) = text.get(start..end) {
                    tokens.push((Token::Word(word), line));
                }
            }
        }
    }
    Ok(tokens)
}

fn parse_entries(text: &str) -> Result<Vec<Entry>, ParseError> {
    let mut stack: Vec<Block> = vec![Block {
        header: Vec::new(),
        entries: Vec::new(),
    }];
    let mut words: Vec<String> = Vec::new();
    for (token, line) in tokens(text)? {
        match token {
            Token::Word(word) => words.push(word.to_owned()),
            Token::LineEnd => flush(&mut stack, &mut words),
            Token::Open => {
                if stack.len() > MAX_DEPTH {
                    return Err(ParseError::TooDeep { line });
                }
                stack.push(Block {
                    header: std::mem::take(&mut words),
                    entries: Vec::new(),
                });
            }
            Token::Close => {
                flush(&mut stack, &mut words);
                if stack.len() < 2 {
                    return Err(ParseError::ExtraClose { line });
                }
                if let Some(block) = stack.pop()
                    && let Some(outer) = stack.last_mut()
                {
                    outer.entries.push(Entry::Block(block));
                }
            }
        }
    }
    flush(&mut stack, &mut words);
    match (stack.pop(), stack.is_empty()) {
        (Some(file), true) => Ok(file.entries),
        _ => Err(ParseError::NotClosed),
    }
}

fn flush(stack: &mut [Block], words: &mut Vec<String>) {
    if words.is_empty() {
        return;
    }
    if let Some(block) = stack.last_mut() {
        block.entries.push(Entry::Line(std::mem::take(words)));
    }
}

fn guid(header: &[String]) -> Option<&str> {
    header.iter().map(String::as_str).find(|word| {
        word.len() == 20
            && word.starts_with("\"{")
            && word.ends_with("}\"")
            && word
                .get(2..18)
                .is_some_and(|hex| hex.chars().all(|c| c.is_ascii_hexdigit()))
    })
}

const GROUP: &str = "$grp";

#[derive(Clone, Copy)]
enum View<'a> {
    Line(&'a [String]),
    Block {
        header: &'a [String],
        id: Option<&'a str>,
    },
}

impl<'a> View<'a> {
    fn of(entry: &'a Entry) -> Self {
        match entry {
            Entry::Line(words) => Self::Line(words),
            Entry::Block(block) => Self::Block {
                header: &block.header,
                id: block.entries.iter().find_map(|entry| match entry {
                    Entry::Line(words) => id_of(words),
                    Entry::Block(_) => None,
                }),
            },
        }
    }

    fn of_merged(entry: &'a MergedEntry) -> Self {
        match entry {
            MergedEntry::Line { words, .. } => Self::Line(words),
            MergedEntry::Block(block) => Self::Block {
                header: &block.header,
                id: block.entries.iter().find_map(|entry| match entry {
                    MergedEntry::Line { words, .. } => id_of(words),
                    MergedEntry::Block(_) => None,
                }),
            },
        }
    }
}

fn id_of(words: &[String]) -> Option<&str> {
    match words {
        [key, id] if key == "ID" => Some(id),
        _ => None,
    }
}

fn keys<'a>(entries: impl Iterator<Item = View<'a>>, outer: Kind) -> Vec<Option<String>> {
    let mut seen: Vec<&str> = Vec::new();
    entries
        .map(|view| match (view, outer) {
            (View::Line(words), Kind::Object) => words.first().cloned(),
            (View::Line(_), Kind::List) => None,
            (View::Block { header, .. }, Kind::Object) => {
                Some(header.first().cloned().unwrap_or_default())
            }
            (View::Block { header, id }, Kind::List) => Some(list_item_key(header, id, &mut seen)),
        })
        .collect()
}

fn list_item_key<'a>(header: &'a [String], id: Option<&str>, seen: &mut Vec<&'a str>) -> String {
    if let Some(guid) = guid(header) {
        return guid.to_owned();
    }
    if let Some(id) = id {
        return format!("ID {id}");
    }
    if header.first().is_some_and(|word| word == GROUP) {
        return header.join(" ");
    }
    if let Some(name) = header
        .get(1)
        .filter(|name| *name != ":" && !name.starts_with('"'))
    {
        return name.clone();
    }
    let kind = header.first().map_or("", String::as_str);
    let count = seen.iter().filter(|seen| **seen == kind).count();
    seen.push(kind);
    format!("{kind} #{count}")
}

fn kind_inside(header: &[String], outer: Kind) -> Kind {
    let group = header.first().is_some_and(|word| word == GROUP);
    match outer {
        Kind::Object if header.len() <= 1 => Kind::List,
        Kind::List if group => Kind::List,
        _ => Kind::Object,
    }
}

pub(super) struct Merged {
    root: Option<MergedBlock>,
}

struct MergedBlock {
    header: Vec<String>,
    kind: Kind,
    added: usize,
    header_from: usize,
    entries: Vec<MergedEntry>,
}

enum MergedEntry {
    Line { words: Vec<String>, from: usize },
    Block(MergedBlock),
}

impl Merged {
    pub(super) fn new<'a>(oldest_first: impl IntoIterator<Item = &'a Prefab>) -> Self {
        let mut root: Option<MergedBlock> = None;
        for (level, prefab) in oldest_first.into_iter().enumerate() {
            match &mut root {
                Some(merged) => merge_block(merged, &prefab.root, level),
                None => root = Some(fresh_block(&prefab.root, Kind::Object, level)),
            }
        }
        Self { root }
    }

    pub(super) fn render(&self) -> String {
        let mut text = String::new();
        if let Some(root) = &self.root {
            render_block(&mut text, root, 0);
        }
        text
    }

    pub(super) fn has_inner_parents(&self) -> bool {
        self.root.as_ref().is_some_and(has_inner_parent)
    }
}

fn has_inner_parent(block: &MergedBlock) -> bool {
    block.header.iter().any(|word| word == ":")
        || block.entries.iter().any(|entry| match entry {
            MergedEntry::Block(inner) => has_inner_parent(inner),
            MergedEntry::Line { .. } => false,
        })
}

fn fresh_block(block: &Block, kind: Kind, level: usize) -> MergedBlock {
    MergedBlock {
        header: block.header.clone(),
        kind,
        added: level,
        header_from: level,
        entries: block
            .entries
            .iter()
            .map(|entry| fresh_entry(entry, kind, level))
            .collect(),
    }
}

fn fresh_entry(entry: &Entry, outer: Kind, level: usize) -> MergedEntry {
    match entry {
        Entry::Line(words) => MergedEntry::Line {
            words: words.clone(),
            from: level,
        },
        Entry::Block(block) => {
            MergedEntry::Block(fresh_block(block, kind_inside(&block.header, outer), level))
        }
    }
}

fn merge_block(merged: &mut MergedBlock, child: &Block, level: usize) {
    if merged.kind == Kind::Object {
        if let (Some(old), Some(new)) = (guid(&merged.header), guid(&child.header))
            && old != new
        {
            *merged = fresh_block(child, Kind::Object, level);
            return;
        }
        if merged.header != child.header {
            merged.header.clone_from(&child.header);
            merged.header_from = level;
        }
    }
    let kind = merged.kind;
    let child_keys = keys(child.entries.iter().map(View::of), kind);
    if child_keys.iter().any(Option::is_none) {
        let merged_keys = keys(merged.entries.iter().map(View::of_merged), kind);
        let mut keep = merged_keys.iter().map(Option::is_some);
        merged.entries.retain(|_| keep.next().unwrap_or(true));
    }
    for (entry, wanted) in child.entries.iter().zip(child_keys) {
        let found = wanted.and_then(|wanted| {
            keys(merged.entries.iter().map(View::of_merged), kind)
                .iter()
                .position(|old| old.as_ref() == Some(&wanted))
        });
        match (found.and_then(|at| merged.entries.get_mut(at)), entry) {
            (Some(MergedEntry::Block(old)), Entry::Block(block))
                if old.kind == kind_inside(&block.header, kind) =>
            {
                merge_block(old, block, level);
            }
            (Some(old), _) => *old = fresh_entry(entry, kind, level),
            (None, _) => merged.entries.push(fresh_entry(entry, kind, level)),
        }
    }
}

fn render_block(text: &mut String, block: &MergedBlock, depth: usize) {
    let indent = " ".repeat(depth);
    let header = block.header.join(" ");
    let open = if header.is_empty() {
        "{".to_owned()
    } else {
        format!("{header} {{")
    };
    if block.header_from == block.added {
        let _ = writeln!(text, "{indent}{open}  // [{}]", block.added);
    } else {
        let _ = writeln!(
            text,
            "{indent}{open}  // [{}], this header from [{}]",
            block.added, block.header_from
        );
    }
    for entry in &block.entries {
        match entry {
            MergedEntry::Line { words, from } => {
                let _ = writeln!(text, "{indent} {}  // [{from}]", words.join(" "));
            }
            MergedEntry::Block(inner) => render_block(text, inner, depth + 1),
        }
    }
    let _ = writeln!(text, "{indent}}}");
}

#[cfg(test)]
#[path = "et_tests.rs"]
mod tests;
