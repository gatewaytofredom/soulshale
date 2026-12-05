//! The YAML subset of Bukkit, Spigot, Paper and Multiverse configuration files.

/// A YAML document as Bukkit, Spigot, Paper and Multiverse write it (block style): maps,
/// lists of scalars and scalars. Flow collections other than lists of scalars, block scalars
/// and anchors are read as empty values.
#[derive(Clone, Debug, PartialEq)]
pub enum Yaml {
    /// A scalar, unquoted.
    Scalar(String),
    /// A list of scalars.
    List(Vec<String>),
    /// A map, in the file's order.
    Map(Vec<(String, Yaml)>),
}

/// A line with content: its indentation and its text without the indentation.
struct Line<'a> {
    indent: usize,
    text: &'a str,
}

impl Yaml {
    /// Parses `text`; what the subset does not cover is read as empty values.
    pub fn parse(text: &str) -> Yaml {
        let lines: Vec<Line<'_>> = text
            .lines()
            .filter_map(|raw| {
                let line = raw.trim_end();
                let text = line.trim_start_matches(' ');
                let blank = text.is_empty() || text.starts_with('#');
                let marker = text == "---" || text == "...";
                (!blank && !marker).then(|| Line {
                    indent: line.len() - text.len(),
                    text,
                })
            })
            .collect();
        let mut i = 0;
        match lines.first() {
            Some(first) => Self::block(&lines, &mut i, first.indent),
            None => Yaml::Map(Vec::new()),
        }
    }

    fn is_item(text: &str) -> bool {
        text == "-" || text.starts_with("- ")
    }

    fn skip_deeper(lines: &[Line<'_>], i: &mut usize, indent: usize) {
        while lines.get(*i).is_some_and(|l| l.indent > indent) {
            *i += 1;
        }
    }

    fn block(lines: &[Line<'_>], i: &mut usize, indent: usize) -> Yaml {
        if Self::is_item(lines[*i].text) {
            Self::list(lines, i, indent)
        } else {
            Self::map(lines, i, indent)
        }
    }

    fn list(lines: &[Line<'_>], i: &mut usize, indent: usize) -> Yaml {
        let mut items = Vec::new();
        while let Some(line) = lines.get(*i)
            && line.indent == indent
            && Self::is_item(line.text)
        {
            if let Yaml::Scalar(s) = Self::scalar(line.text[1..].trim()) {
                items.push(s);
            }
            *i += 1;
            Self::skip_deeper(lines, i, indent);
        }
        Yaml::List(items)
    }

    fn map(lines: &[Line<'_>], i: &mut usize, indent: usize) -> Yaml {
        let mut entries = Vec::new();
        while let Some(line) = lines.get(*i) {
            if line.indent < indent {
                break;
            }
            let Some((key, value)) = (line.indent == indent)
                .then(|| Self::split_key(line.text))
                .flatten()
            else {
                *i += 1;
                Self::skip_deeper(lines, i, line.indent);
                continue;
            };
            *i += 1;
            let node = if value.is_empty() {
                match lines.get(*i) {
                    Some(next) if next.indent > indent => Self::block(lines, i, next.indent),
                    Some(next) if next.indent == indent && Self::is_item(next.text) => {
                        Self::list(lines, i, indent)
                    }
                    _ => Yaml::Scalar(String::new()),
                }
            } else {
                // Continuation lines of a long scalar are deeper.
                Self::skip_deeper(lines, i, indent);
                Self::scalar(value)
            };
            entries.push((key, node));
        }
        Yaml::Map(entries)
    }

    /// `key: value` (also a quoted key, or `key:` at the end of the line).
    fn split_key(text: &str) -> Option<(String, &str)> {
        if let Some(quote) = text.chars().next().filter(|c| *c == '"' || *c == '\'') {
            let end = text[1..].find(quote)? + 1;
            let rest = text[end + 1..].strip_prefix(':')?;
            return Some((text[1..end].to_owned(), rest.trim()));
        }
        if let Some(at) = text.find(": ") {
            return Some((text[..at].to_owned(), text[at + 2..].trim()));
        }
        text.strip_suffix(':').map(|k| (k.to_owned(), ""))
    }

    fn scalar(value: &str) -> Yaml {
        let value = value.trim();
        if let Some(rest) = value.strip_prefix('"') {
            let mut out = String::new();
            let mut chars = rest.chars();
            while let Some(c) = chars.next() {
                match c {
                    '"' => break,
                    '\\' => match chars.next() {
                        Some('n') => out.push('\n'),
                        Some('t') => out.push('\t'),
                        Some(other) => out.push(other),
                        None => {}
                    },
                    c => out.push(c),
                }
            }
            return Yaml::Scalar(out);
        }
        if let Some(rest) = value.strip_prefix('\'') {
            let mut out = String::new();
            let mut chars = rest.chars().peekable();
            while let Some(c) = chars.next() {
                if c == '\'' {
                    if chars.peek() == Some(&'\'') {
                        chars.next();
                        out.push('\'');
                    } else {
                        break;
                    }
                } else {
                    out.push(c);
                }
            }
            return Yaml::Scalar(out);
        }
        let value = value.find(" #").map_or(value, |at| value[..at].trim_end());
        if let Some(inner) = value.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
            return Yaml::List(
                inner
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .filter_map(|s| match Self::scalar(s) {
                        Yaml::Scalar(s) => Some(s),
                        _ => None,
                    })
                    .collect(),
            );
        }
        if value.starts_with('{') {
            return Yaml::Map(Vec::new());
        }
        if value.starts_with(['|', '>', '&', '*', '!']) {
            return Yaml::Scalar(String::new());
        }
        Yaml::Scalar(value.to_owned())
    }

    /// The value at `path`.
    pub fn at(&self, path: &[&str]) -> Option<&Yaml> {
        let mut node = self;
        for key in path {
            let Yaml::Map(entries) = node else {
                return None;
            };
            node = &entries.iter().find(|(k, _)| k == key)?.1;
        }
        Some(node)
    }

    /// The scalar's text.
    pub fn text(&self) -> Option<&str> {
        match self {
            Yaml::Scalar(s) => Some(s),
            _ => None,
        }
    }

    /// The scalar as a boolean (`true` or `false`).
    pub fn bool(&self) -> Option<bool> {
        match self.text()? {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        }
    }

    /// The value as the log shows it.
    pub(super) fn describe(&self) -> String {
        match self {
            Yaml::Scalar(s) => s.clone(),
            Yaml::List(items) => format!("[{}]", items.join(", ")),
            Yaml::Map(_) => "{...}".to_owned(),
        }
    }

    /// The dotted paths of every value (lists and empty maps count as one value).
    pub(super) fn leaves(&self, prefix: &str, out: &mut Vec<String>) {
        match self {
            Yaml::Map(entries) if !entries.is_empty() => {
                for (key, value) in entries {
                    let path = if prefix.is_empty() {
                        key.clone()
                    } else {
                        format!("{prefix}.{key}")
                    };
                    value.leaves(&path, out);
                }
            }
            _ if !prefix.is_empty() => out.push(prefix.to_owned()),
            _ => {}
        }
    }
}
