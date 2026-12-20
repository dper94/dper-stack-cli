use std::ops::Range;

pub const AGENTS_FILE: &str = "AGENTS.md";
pub const CLAUDE_FILE: &str = "CLAUDE.md";
pub const CLAUDE_IMPORT: &str = "@AGENTS.md\n";

const DESCRIPTION: &str = "## Descripción del proyecto";

pub fn is_own(text: &str) -> bool {
    text.lines()
        .find(|line| !line.trim().is_empty())
        .is_some_and(|line| line.trim_end() == DESCRIPTION)
}

pub fn same_rules(a: &str, b: &str) -> bool {
    without_description(a) == without_description(b)
}

pub fn merge(origin: &str, installed: &str) -> String {
    if !is_own(installed) {
        return origin.to_owned();
    }
    let Some(kept) = description(installed) else {
        return origin.to_owned();
    };
    let replaced = description(origin).unwrap_or(0..0);
    let (before, after) = (&origin[..replaced.start], &origin[replaced.end..]);
    let mut section = installed[kept].to_owned();
    if !after.is_empty() {
        section.truncate(section.trim_end().len());
        section.push_str("\n\n");
    }
    format!("{before}{section}{after}")
}

fn without_description(text: &str) -> (&str, &str) {
    let section = description(text).unwrap_or(0..0);
    (&text[..section.start], &text[section.end..])
}

fn description(text: &str) -> Option<Range<usize>> {
    let mut start = None;
    let mut fence: Option<&str> = None;
    let mut position = 0;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        if let Some(mark) = fence {
            if trimmed.starts_with(mark) {
                fence = None;
            }
        } else if let Some(mark) = ["```", "~~~"].into_iter().find(|m| trimmed.starts_with(m)) {
            fence = Some(mark);
        } else if let Some(start) = start {
            if line.starts_with("# ") || line.starts_with("## ") {
                return Some(start..position);
            }
        } else if line.trim_end() == DESCRIPTION {
            start = Some(position);
        }
        position += line.len();
    }
    start.map(|start| start..text.len())
}
