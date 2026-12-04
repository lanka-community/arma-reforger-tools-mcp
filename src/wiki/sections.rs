pub(super) struct Section {
    pub(super) path: Vec<String>,

    pub(super) own: std::ops::Range<usize>,

    pub(super) whole: std::ops::Range<usize>,
}

impl Section {
    pub(super) fn path_text(&self) -> String {
        self.path.join(" > ")
    }

    pub(super) fn own_text<'a>(&self, content: &'a str) -> &'a str {
        content.get(self.own.clone()).unwrap_or_default()
    }

    pub(super) fn whole_text<'a>(&self, content: &'a str) -> &'a str {
        content.get(self.whole.clone()).unwrap_or_default()
    }
}

pub(super) fn sections(content: &str) -> Vec<Section> {
    let headings = headings(content);
    let mut sections = Vec::new();
    let first_heading = headings
        .first()
        .map_or(content.len(), |heading| heading.start);
    if !content
        .get(..first_heading)
        .unwrap_or_default()
        .trim()
        .is_empty()
    {
        sections.push(Section {
            path: Vec::new(),
            own: 0..first_heading,
            whole: 0..first_heading,
        });
    }
    let mut stack: Vec<(usize, String)> = Vec::new();
    for (index, heading) in headings.iter().enumerate() {
        while stack
            .last()
            .is_some_and(|(level, _)| *level >= heading.level)
        {
            stack.pop();
        }
        stack.push((heading.level, heading.name.clone()));
        let own_end = headings
            .get(index + 1)
            .map_or(content.len(), |next| next.start);
        let whole_end = headings
            .iter()
            .skip(index + 1)
            .find(|next| next.level <= heading.level)
            .map_or(content.len(), |next| next.start);
        sections.push(Section {
            path: stack.iter().map(|(_, name)| name.clone()).collect(),
            own: heading.start..own_end,
            whole: heading.start..whole_end,
        });
    }
    sections
}

struct Heading {
    level: usize,
    name: String,

    start: usize,
}

fn headings(content: &str) -> Vec<Heading> {
    let mut headings = Vec::new();
    let mut in_code = false;
    let mut start = 0;
    for line in content.split_inclusive('\n') {
        let text = line.trim_end();
        if text.trim_start().starts_with("```") {
            in_code = !in_code;
        } else if !in_code {
            let level = text.chars().take_while(|c| *c == '#').count();
            if (1..=6).contains(&level)
                && let Some(name) = text.get(level..).and_then(|rest| rest.strip_prefix(' '))
                && !name.trim().is_empty()
            {
                headings.push(Heading {
                    level,
                    name: name.trim().to_owned(),
                    start,
                });
            }
        }
        start += line.len();
    }
    headings
}
