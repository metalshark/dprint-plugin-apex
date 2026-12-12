//! Lossless ApexDoc views. Ranges include tag delimiters and refer to the original file.
use crate::{Configuration, format_text};
use std::ops::Range;

#[derive(Debug)]
pub struct ApexDoc<'a> {
    pub raw: &'a str,
    pub range: Range<usize>,
    /// Display text. The original markup is available through raw and the byte ranges.
    pub description: String,
    pub tags: Vec<BlockTag<'a>>,
    pub inline: Vec<InlineTag<'a>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    Param,
    Return,
    Throws,
    Group,
    See,
    Example,
    Since,
    Author,
    Version,
    Deprecated,
    Description,
    Custom,
}

impl BlockKind {
    fn from_name(name: &str) -> Self {
        match name.to_ascii_lowercase().as_str() {
            "param" => Self::Param,
            "return" => Self::Return,
            "throws" | "exception" => Self::Throws,
            "group" => Self::Group,
            "see" => Self::See,
            "example" => Self::Example,
            "since" => Self::Since,
            "author" => Self::Author,
            "version" => Self::Version,
            "deprecated" => Self::Deprecated,
            "description" => Self::Description,
            _ => Self::Custom,
        }
    }
}

#[derive(Debug)]
pub struct BlockTag<'a> {
    pub name: &'a str,
    pub kind: BlockKind,
    pub range: Range<usize>,
    pub subject: Option<&'a str>,
    pub subject_range: Option<Range<usize>>,
    pub description: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InlineKind {
    Link,
    Literal,
    Hidden,
    Code,
    Custom,
}
#[derive(Debug)]
pub struct InlineTag<'a> {
    pub name: &'a str,
    pub kind: InlineKind,
    pub range: Range<usize>,
    pub content: String,
    pub closed: bool,
}

fn content(line: &str) -> &str {
    let line = line.trim_start();
    let line = line.strip_prefix('*').unwrap_or(line);
    line.strip_prefix(' ').unwrap_or(line).trim_end()
}

// Borrow each line from the original comment so byte ranges stay exact.
fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split_terminator('\n')
        .flat_map(|line| line.strip_suffix('\r').unwrap_or(line).split('\r'))
}

fn clean(text: &str) -> String {
    if !text.contains(['\r', '\n']) {
        return text.trim().to_owned();
    }
    let mut lines = lines(text);
    let mut out = String::with_capacity(text.len());
    out.push_str(lines.next().unwrap_or_default().trim_end());
    for line in lines {
        out.push('\n');
        out.push_str(content(line));
    }
    out.trim().to_owned()
}

fn tag_name(s: &str) -> &str {
    let end = s
        .bytes()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        .count();
    if end == 0
        || !s.as_bytes()[0].is_ascii_alphabetic()
        || !s[end..].starts_with(['}', ' ', '\n', '\r', '\t']) && end < s.len()
    {
        ""
    } else {
        &s[..end]
    }
}

fn inline_tags(body: &str, origin: usize) -> impl Iterator<Item = InlineTag<'_>> {
    // After the last possible delimiter, recovery can stop at the next
    // block tag without rescanning the rest of a malformed comment.
    let last_close = body.rfind('}');
    let mut pos = 0;
    std::iter::from_fn(move || {
        while let Some(delta) = body[pos..].find("{@") {
            let start = pos + delta;
            pos = start + 2;
            let name = tag_name(&body[pos..]);
            if name.is_empty() {
                continue;
            }
            pos += name.len();
            let kind = match name.to_ascii_lowercase().as_str() {
                "code" => InlineKind::Code,
                "literal" => InlineKind::Literal,
                "link" => InlineKind::Link,
                "hidden" => InlineKind::Hidden,
                _ => InlineKind::Custom,
            };
            let (length, closed) =
                tag_end(&body[pos..], kind, last_close.is_some_and(|end| end >= pos));
            let end = pos + length;
            let content = clean(&body[pos..end]);
            pos = end + usize::from(closed);
            return Some(InlineTag {
                name,
                kind,
                range: origin + start..origin + pos,
                content,
                closed,
            });
        }
        None
    })
}

impl<'a> ApexDoc<'a> {
    pub fn tags_of(&self, kind: BlockKind) -> impl Iterator<Item = &BlockTag<'a>> {
        self.tags.iter().filter(move |t| t.kind == kind)
    }
    pub fn parameter(&self, name: &str) -> Option<&BlockTag<'a>> {
        self.tags_of(BlockKind::Param)
            .find(|t| t.subject.is_some_and(|n| n.eq_ignore_ascii_case(name)))
    }
    pub fn inline_in(&self, range: Range<usize>) -> &[InlineTag<'a>] {
        contained(&self.inline, range)
    }
    pub fn parse(raw: &'a str) -> Option<Self> {
        Self::parse_at(raw.trim(), raw.len() - raw.trim_start().len())
    }
    pub(crate) fn parse_at(raw: &'a str, base: usize) -> Option<Self> {
        if !raw.starts_with("/**") || !raw.ends_with("*/") || raw.starts_with("/***") {
            return None;
        }
        let body = raw.get(3..raw.len() - 2).unwrap_or_default();
        let origin = base + 3;
        let offset = |s: &str| s.as_ptr() as usize - body.as_ptr() as usize;
        let inline: Vec<_> = inline_tags(body, origin).collect();
        // An apparent block tag inside a multi-line literal or example is text.
        let mut spans = inline.iter().peekable();
        let mut starts = lines(body)
            .filter_map(|line| {
                let tail = content(line).trim_start().strip_prefix('@')?;
                let start = offset(tail) - 1;
                while spans.peek().is_some_and(|t| t.range.end <= origin + start) {
                    spans.next();
                }
                let name = tag_name(tail);
                if name.is_empty()
                    || spans
                        .peek()
                        .is_some_and(|t| t.range.contains(&(origin + start)))
                {
                    None
                } else {
                    Some((start, name, offset(line)))
                }
            })
            .peekable();
        let end = starts.peek().map_or(body.len(), |p| p.2);
        let mut description = display(&body[..end], origin, &inline);
        let mut tags = Vec::new();
        while let Some((start, name, _)) = starts.next() {
            let end = starts.peek().map_or(body.len(), |p| p.2);
            let raw_tag = body[start..end].trim_end();
            let kind = BlockKind::from_name(name);
            let rest = &raw_tag[1 + name.len()..];
            let first = || lines(rest).next().map(str::trim);
            let subject = match kind {
                BlockKind::Group => first().filter(|s| !s.is_empty()),
                BlockKind::Param | BlockKind::Throws => {
                    first().and_then(|s| s.split_whitespace().next())
                }
                BlockKind::See => first().and_then(reference).map(|(target, _)| target),
                _ => None,
            };
            let subject_range = subject.map(|s| origin + offset(s)..origin + offset(s) + s.len());
            let text = subject.map_or(rest, |s| &body[offset(s) + s.len()..start + raw_tag.len()]);
            let description = display(text, origin + offset(text), &inline);
            tags.push(BlockTag {
                name,
                kind,
                subject,
                subject_range,
                description,
                range: origin + start..origin + start + raw_tag.len(),
            });
        }
        if description.is_empty()
            && let Some(tag) = tags.iter().find(|t| t.kind == BlockKind::Description)
        {
            description.clone_from(&tag.description);
        }
        Some(Self {
            raw,
            range: base..base + raw.len(),
            description,
            tags,
            inline,
        })
    }
}

// Tags are ordered and non-overlapping. Keep lookup local even in long API docs.
fn contained<'d, 'a>(tags: &'d [InlineTag<'a>], range: Range<usize>) -> &'d [InlineTag<'a>] {
    let first = tags.partition_point(|t| t.range.start < range.start);
    let rest = &tags[first..];
    &rest[..rest.partition_point(|t| t.range.end <= range.end)]
}

// Render from the source spans, before stripping comment decoration. Literal
// text and examples can themselves contain stars, braces, or tag-like text.
fn display(text: &str, start: usize, tags: &[InlineTag]) -> String {
    let mut result = String::new();
    let mut pos = 0;
    for tag in contained(tags, start..start + text.len()) {
        let Some(value) = tag.display_text() else {
            continue;
        };
        result.push_str(&text[pos..tag.range.start - start]);
        for (i, line) in value.split('\n').enumerate() {
            if i > 0 {
                result.push_str("\n * ")
            }
            result.push_str(line)
        }
        pos = tag.range.end - start;
    }
    if pos == 0 {
        return clean(text);
    }
    result.push_str(&text[pos..]);
    clean(&result)
}

// Signatures may contain spaces. Quoted titles and HTML anchors are single references.
fn reference(s: &str) -> Option<(&str, &str)> {
    if s.is_empty() {
        return None;
    }
    let end = if let Some(title) = s.strip_prefix('"') {
        title.find('"')? + 2
    } else if s.starts_with("<a ") {
        s.find("</a>")? + 4
    } else {
        let mut depth = 0usize;
        let mut end = s.len();
        for (i, ch) in s.char_indices() {
            match ch {
                '(' | '<' => depth += 1,
                ')' | '>' => depth = depth.checked_sub(1)?,
                _ if depth == 0 && ch.is_whitespace() => {
                    end = i;
                    break;
                }
                _ => {}
            }
        }
        if depth != 0 {
            return None;
        }
        end
    };
    Some((&s[..end], s[end..].trim()))
}

impl InlineTag<'_> {
    /// Unknown and malformed tags keep their original markup.
    pub fn display_text(&self) -> Option<&str> {
        if !self.closed {
            return None;
        }
        match self.kind {
            InlineKind::Link => {
                let (target, label) = self.link()?;
                Some(if !label.is_empty() {
                    label
                } else if target.starts_with("<a ") {
                    target.split_once('>')?.1.trim_end_matches("</a>")
                } else {
                    target.trim_matches('"')
                })
            }
            InlineKind::Literal | InlineKind::Code => Some(&self.content),
            InlineKind::Hidden | InlineKind::Custom => None,
        }
    }
    pub fn link(&self) -> Option<(&str, &str)> {
        if self.closed && self.kind == InlineKind::Link {
            reference(&self.content)
        } else {
            None
        }
    }
    pub fn code(&self) -> Option<crate::ast::Ast<'_>> {
        if self.closed && self.kind == InlineKind::Code {
            crate::ast::Ast::parse(&self.content, "apex").ok()
        } else {
            None
        }
    }
}

// Match the closing tag without treating braces inside strings or comments as delimiters.
fn tag_end(code: &str, kind: InlineKind, can_close: bool) -> (usize, bool) {
    let apex = kind == InlineKind::Code;
    let mut depth = 0;
    let mut quoted = false;
    let mut comment = false;
    // A single-line example may end with a // comment immediately before
    // the tag delimiter. Prefer an explicit closing line when present.
    let mut comment_end = None;
    // A closed example owns all its lines, including Apex annotations.
    // Only use a later block tag as a boundary if no closing brace exists.
    let mut recovery = None;
    let mut chars = code.char_indices().peekable();
    while let Some((i, ch)) = chars.next() {
        // A following inline tag belongs to the prose after a trailing
        // line comment, even if it occurs before the next newline.
        if ch == '{' && depth == 0 && chars.peek().is_some_and(|(_, c)| *c == '@') {
            if let Some(end) = comment_end {
                return (end, true);
            }
            if kind == InlineKind::Link {
                return (code[..i].trim_end().len(), false);
            }
        }
        let newline = ch == '\n' || ch == '\r' && !code[i + 1..].starts_with('\n');
        if newline && (recovery.is_none() || comment_end.is_some()) {
            let next =
                content(code[i + 1..].split(['\r', '\n']).next().unwrap_or_default()).trim_start();
            if let Some(name) = next
                .strip_prefix('@')
                .map(tag_name)
                .filter(|n| !n.is_empty())
            {
                // An Apex annotation can follow a comment containing a brace.
                // Only an unambiguous documentation tag settles that boundary.
                if let Some(end) = comment_end
                    && !matches!(
                        BlockKind::from_name(name),
                        BlockKind::Custom | BlockKind::Deprecated
                    )
                {
                    return (end, true);
                }
                let end = code[..i].trim_end().len();
                if !can_close || kind == InlineKind::Link {
                    return (end, false);
                }
                recovery.get_or_insert(end);
            } else if !next.is_empty() {
                // A later code line means the brace was part of the comment.
                comment_end = None;
            }
        }
        if comment {
            if ch == '}' && depth == 0 {
                comment_end.get_or_insert(i);
            }
            comment = !newline;
            continue;
        }
        match ch {
            '\\' if quoted => {
                chars.next();
            }
            '\'' if apex => quoted = !quoted,
            _ if quoted => (),
            '/' if apex && chars.peek().is_some_and(|(_, c)| *c == '/') => comment = true,
            '{' => depth += 1,
            '}' if depth == 0 => return (i, true),
            '}' => depth -= 1,
            _ => (),
        }
    }
    comment_end.map_or((recovery.unwrap_or(code.len()), false), |i| (i, true))
}

pub(crate) fn format(raw: &str, indent: &str, config: &Configuration) -> String {
    if raw.len() < 6 || raw.starts_with("/***") {
        return raw.into();
    }
    let mut rendered = String::new();
    let mut pos = 3;
    for tag in inline_tags(&raw[3..raw.len() - 2], 3) {
        if !tag.closed {
            return raw.into();
        }
        if tag.kind != InlineKind::Code || tag.content.is_empty() {
            continue;
        }
        let options = Configuration {
            format_apex_doc: false,
            new_line_kind: dprint_core::configuration::NewLineKind::LineFeed,
            ..*config
        };
        if let Ok(formatted) = format_text(&tag.content, "apex", &options) {
            rendered.push_str(&raw[pos..tag.range.start]);
            let formatted = formatted.trim_end().replace('\n', "\n * ");
            let sep = if formatted.contains('\n') || raw[tag.range.clone()].contains(['\r', '\n']) {
                "\n"
            } else {
                " "
            };
            rendered.push_str(&format!("{{@{}{sep}{formatted}{sep}}}", tag.name));
            pos = tag.range.end;
        }
    }
    let rendered = if pos == 3 {
        clean(&raw[3..raw.len() - 2])
    } else {
        rendered.push_str(&raw[pos..raw.len() - 2]);
        clean(&rendered)
    };
    if rendered.is_empty() {
        return raw.into();
    }
    if !raw.contains(['\r', '\n']) && !rendered.contains('\n') {
        return format!("/** {rendered} */");
    }
    let mut out = String::with_capacity(raw.len());
    out.push_str("/**");
    for line in rendered.lines() {
        out.push('\n');
        out.push_str(indent);
        out.push_str(" *");
        if !line.is_empty() {
            out.push(' ');
            out.push_str(line)
        }
    }
    out.push('\n');
    out.push_str(indent);
    out.push_str(" */");
    out
}

// Formatting a complete example already checks its Apex tree. Compare the
// surrounding markup independently so prose, literals and references cannot
// disappear behind a successful Apex reparse.
pub(crate) fn equivalent(old: &str, new: &str) -> bool {
    fn markup(raw: &str) -> Option<String> {
        if !raw.starts_with("/**") || !raw.ends_with("*/") {
            return None;
        }
        let body = raw.get(3..raw.len() - 2)?;
        if !body.contains("{@") {
            return Some(clean(body));
        }
        let mut text = String::with_capacity(raw.len());
        let mut pos = 3;
        for tag in inline_tags(body, 3).filter(|t| t.kind == InlineKind::Code && t.closed) {
            text.push_str(&raw[pos..tag.range.start]);
            text.push_str("{@code}");
            pos = tag.range.end;
        }
        text.push_str(raw.get(pos..raw.len() - 2)?);
        Some(clean(&text))
    }
    matches!((markup(old),markup(new)),(Some(a),Some(b)) if a==b)
}

#[cfg(test)]
mod tests {
    use super::equivalent;
    #[test]
    fn guard_preserves_doc_markup() {
        assert!(equivalent(
            "/** {@code x=1;} */",
            "/**\n * {@code x = 1; }\n */"
        ));
        assert!(!equivalent(
            "/** @param x Meaning */",
            "/** @param y Meaning */"
        ));
        assert!(!equivalent(
            "/** {@link A Label} */",
            "/** {@link B Label} */"
        ));
        assert!(!equivalent(
            "/** {@literal x=1;} */",
            "/** {@literal x = 1;} */"
        ));
        assert!(!equivalent("/** {@code x=1;} */", "/** */"));
    }
}
