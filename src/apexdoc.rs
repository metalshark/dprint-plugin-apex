//! Lossless ApexDoc views. Ranges include tag delimiters and refer to the original file.
use crate::{Configuration, format_text};
use std::{borrow::Cow, ops::Range};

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

// The parser and printer share the standard tag spellings. Extensions are
// accepted by the AST but keep their original spelling during formatting.
const BLOCK_TAGS: &[(&str, BlockKind)] = &[
    ("@author", BlockKind::Author),
    ("@deprecated", BlockKind::Deprecated),
    ("@example", BlockKind::Example),
    ("@group", BlockKind::Group),
    ("@param", BlockKind::Param),
    ("@return", BlockKind::Return),
    ("@see", BlockKind::See),
    ("@since", BlockKind::Since),
    ("@throws", BlockKind::Throws),
    ("@version", BlockKind::Version),
];

impl BlockKind {
    fn from_name(name: &str) -> Self {
        if name.eq_ignore_ascii_case("description") {
            return Self::Description;
        }
        if name.eq_ignore_ascii_case("exception") {
            return Self::Throws;
        }
        BLOCK_TAGS
            .iter()
            .find(|(tag, _)| tag[1..].eq_ignore_ascii_case(name))
            .map_or(Self::Custom, |&(_, kind)| kind)
    }
}

#[derive(Debug)]
pub struct BlockTag<'a> {
    pub name: &'a str,
    pub kind: BlockKind,
    pub range: Range<usize>,
    /// Original subject including any intervening comment margins.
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
    clean_text(text).into_owned()
}

fn clean_text(text: &str) -> Cow<'_, str> {
    if !text.contains(['\r', '\n']) {
        return Cow::Borrowed(text.trim());
    }
    let mut lines = lines(text);
    let mut out = String::with_capacity(text.len());
    out.push_str(lines.next().unwrap_or_default().trim_end());
    for line in lines {
        out.push('\n');
        out.push_str(content(line));
    }
    out.truncate(out.trim_end().len());
    out.drain(..out.len() - out.trim_start().len());
    Cow::Owned(out)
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

// Layout and syntax checks need different subsets of inline content. Scan
// borrowed spans and strip comment margins only when a consumer needs text.
struct InlineSpan<'a> {
    name: &'a str,
    kind: InlineKind,
    range: Range<usize>,
    raw: &'a str,
    closed: bool,
}

fn inline_tags(body: &str, origin: usize) -> impl Iterator<Item = InlineSpan<'_>> {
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
            let kind = match name {
                n if n.eq_ignore_ascii_case("code") => InlineKind::Code,
                n if n.eq_ignore_ascii_case("literal") => InlineKind::Literal,
                n if n.eq_ignore_ascii_case("link") => InlineKind::Link,
                n if n.eq_ignore_ascii_case("hidden") => InlineKind::Hidden,
                _ => InlineKind::Custom,
            };
            let (length, closed) =
                tag_end(&body[pos..], kind, last_close.is_some_and(|end| end >= pos));
            let end = pos + length;
            let raw = &body[pos..end];
            pos = end + usize::from(closed);
            return Some(InlineSpan {
                name,
                kind,
                range: origin + start..origin + pos,
                raw,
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
        let inline: Vec<_> = inline_tags(body, origin)
            .map(|tag| InlineTag {
                name: tag.name,
                kind: tag.kind,
                range: tag.range,
                content: clean(tag.raw),
                closed: tag.closed,
            })
            .collect();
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
            // Only continuation lines have a comment margin. Borrow the first
            // populated line so diagnostics still point into the original file.
            let first = || {
                let mut parts = lines(rest);
                let head = parts.next()?.trim();
                if head.is_empty() {
                    parts
                        .map(|line| content(line).trim_start())
                        .find(|s| !s.is_empty())
                } else {
                    Some(head)
                }
            };
            let subject = match kind {
                BlockKind::Group => first(),
                BlockKind::Param | BlockKind::Throws => {
                    first().and_then(|s| s.split_whitespace().next())
                }
                // A signature, quoted title or anchor can span lines. Keep
                // the original source slice, bounded by the next block tag.
                BlockKind::See => first()
                    .and_then(|line| reference(&raw_tag[offset(line) - start..]))
                    .map(|(target, _)| target),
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

fn reference_delimiter(target: &str) -> Option<&'static str> {
    if target.starts_with('"') {
        Some("\"")
    } else {
        // The printer can see just the first line of a continued anchor.
        let rest = target.strip_prefix("<a")?;
        (rest.is_empty() || rest.starts_with(char::is_whitespace)).then_some("</a>")
    }
}

// Signatures may contain spaces. Quoted titles and HTML anchors are single references.
fn reference(s: &str) -> Option<(&str, &str)> {
    if s.is_empty() {
        return None;
    }
    let end = if let Some(close) = reference_delimiter(s) {
        // Skip the opening quote or angle bracket.
        1 + s[1..].find(close)? + close.len()
    } else {
        // An overload has one parameter list. Only type arguments nest.
        let mut parameters = false;
        let mut generics = 0usize;
        let mut end = s.len();
        for (i, ch) in s.char_indices() {
            match ch {
                '(' if !parameters && generics == 0 => parameters = true,
                ')' if parameters && generics == 0 => parameters = false,
                '(' | ')' => return None,
                '<' => generics += 1,
                '>' => generics = generics.checked_sub(1)?,
                _ if !parameters && generics == 0 && ch.is_whitespace() => {
                    end = i;
                    break;
                }
                _ => {}
            }
        }
        if parameters || generics != 0 {
            return None;
        }
        end
    };
    Some((&s[..end], s[end..].trim()))
}

// The closing angle bracket must be outside quoted attribute values.
fn anchor_label(anchor: &str) -> Option<&str> {
    let mut quote = None;
    for (i, byte) in anchor.bytes().enumerate() {
        match (quote, byte) {
            (None, b'>') => return Some(&anchor[i + 1..]),
            (None, b'"' | b'\'') => quote = Some(byte),
            (Some(open), _) if open == byte => quote = None,
            _ => {}
        }
    }
    None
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
                } else if let Some(anchor) = target.strip_suffix("</a>") {
                    anchor_label(anchor)?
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
    // A brace inside a quoted title or anchor label is reference text.
    // Track its delimiter in this scan so broken links still stop at later tags.
    let mut link_text = if kind == InlineKind::Link {
        // Skip comment margins before a continued title or anchor without
        // copying the text or changing offsets into the original comment.
        let horizontal = |c: char| c.is_whitespace() && !matches!(c, '\r' | '\n');
        let mut target = code.trim_start_matches(horizontal);
        while target.starts_with(['\r', '\n']) {
            target = target.trim_start();
            if let Some(rest) = target.strip_prefix('*') {
                target = rest.trim_start_matches(horizontal);
            }
        }
        reference_delimiter(target).map(|close| (code.len() - target.len(), close))
    } else {
        None
    };
    let mut depth = 0;
    let mut delimiter: Option<&str> = None;
    let mut comment = false;
    // A single-line example may end with a // comment immediately before
    // the tag delimiter. Prefer an explicit closing line when present.
    let mut comment_end = None;
    // A closed example owns all its lines, including Apex annotations.
    // Only use a later block tag as a boundary if no closing brace exists.
    let mut recovery = None;
    let mut chars = code.char_indices().peekable();
    while let Some((i, ch)) = chars.next() {
        // Multiline Apex strings permit lone apostrophes and literal braces.
        if let Some(close) = delimiter {
            if ch == '\\' {
                chars.next();
            } else if ch == '\'' && code[i..].starts_with(close) {
                if close.len() == 3 {
                    chars.nth(1);
                }
                delimiter = None;
            }
            continue;
        }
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
        if let Some((start, delimiter)) = link_text {
            if i > start && code[i..].starts_with(delimiter) {
                link_text = None;
            }
            continue;
        }
        if comment {
            if ch == '}' && depth == 0 {
                comment_end.get_or_insert(i);
            }
            comment = !newline;
            continue;
        }
        match ch {
            '\'' if apex && code[i..].starts_with("'''") => {
                chars.nth(1);
                delimiter = Some("'''");
            }
            '\'' if apex => delimiter = Some("'"),
            '/' if apex && chars.peek().is_some_and(|(_, c)| *c == '/') => comment = true,
            '{' => depth += 1,
            '}' if depth == 0 => return (i, true),
            '}' => depth -= 1,
            _ => (),
        }
    }
    comment_end.map_or((recovery.unwrap_or(code.len()), false), |i| (i, true))
}

// Only the standard block tags have canonical spellings. Leave extensions alone.
fn block_tag(word: &str) -> Option<&'static str> {
    if !word.starts_with('@') {
        return None;
    }
    BLOCK_TAGS
        .iter()
        .find(|(tag, _)| tag.eq_ignore_ascii_case(word))
        .map(|&(tag, _)| tag)
}

fn group_name(word: &str) -> &str {
    [
        "Class",
        "Enum",
        "Interface",
        "Method",
        "Property",
        "Variable",
    ]
    .into_iter()
    .find(|name| name.eq_ignore_ascii_case(word))
    .unwrap_or(word)
}

// IMO splits runs of metadata, but a tag mentioned inside a description
// (including the Apex annotation @Deprecated) is still prose.
fn metadata_tag(word: &str) -> Option<&'static str> {
    block_tag(word).filter(|tag| matches!(*tag, "@author" | "@since" | "@version"))
}

// Track only the delimiter still needed on a later line. Never scan beyond
// the current line or treat parentheses in a reference label as a signature.
enum ContinuedSubject {
    Group,
    See,
    Until(&'static str),
}

fn see_continuation(target: &str) -> Option<ContinuedSubject> {
    let close = if target.is_empty() {
        return Some(ContinuedSubject::See);
    } else if let Some(close) = reference_delimiter(target) {
        (!target[1..].contains(close)).then_some(close)
    } else {
        let name = target.split_whitespace().next()?;
        (name.contains('(') && !target.contains(')')).then_some(")")
    };
    close.map(ContinuedSubject::Until)
}

// Wrap prose as we emit it. Treat references, inline markup and indented
// examples as opaque, so a space inside a signature or literal stays intact.
fn prose(out: &mut String, line: &str, margin: &str, width: usize, previous: &mut usize) {
    let column = std::mem::take(previous);
    let mut words = line.split_whitespace().peekable();
    let first = words.peek().and_then(|word| block_tag(word));
    // The entire first populated line is the group name. Canonicalize the
    // standard prefix without collapsing whitespace inside custom names.
    if first == Some("@group") {
        out.push_str(margin);
        out.push_str(" @group");
        let group = line.trim_start()["@group".len()..].trim_start();
        if let Some(name) = group.split_whitespace().next() {
            out.push(' ');
            out.push_str(group_name(name));
            out.push_str(&group[name.len()..]);
        }
        return;
    }
    if line.is_empty()
        || line.contains("{@")
        || line.contains(['<', '`', '"'])
        || first.is_none()
            && (line.starts_with([' ', '@', '*', '-', '#', '>'])
                || line.contains("  ")
                || line.contains(" @"))
        || first == Some("@see") && line.contains('(')
    {
        out.push_str(margin);
        if !line.is_empty() {
            out.push(' ');
            if let Some(tag) = first {
                out.push_str(tag);
                out.push_str(&line.trim_start()[tag.len()..]);
            } else {
                out.push_str(line);
            }
        }
        return;
    }
    let mut col = if first.is_none() { column } else { 0 };
    let mut last_tag = None;
    let metadata = matches!(first, Some("@author" | "@since" | "@version"));
    for (i, word) in words.enumerate() {
        let tag = if i == 0 {
            first
        } else if metadata {
            metadata_tag(word)
        } else {
            None
        };
        let word = tag.unwrap_or(word);
        let subject = matches!(last_tag, Some("@param" | "@throws" | "@see"));
        last_tag = tag;
        let len = word.chars().count();
        // Moving an Apex annotation to the start of a line creates a block tag.
        let can_break = !subject && !word.starts_with('@');
        if col == 0 || tag.is_some() || col + 1 + len > width && can_break {
            out.push_str(margin);
            col = 0;
        }
        out.push(' ');
        out.push_str(word);
        col += len + usize::from(col > 0);
    }
    if !line.ends_with(['.', '!', '?', ':']) && col > width / 2 {
        *previous = col;
    }
}

pub(crate) fn format(raw: &str, indent: &str, config: &Configuration) -> String {
    if raw.len() < 6 || raw.starts_with("/***") {
        return raw.into();
    }
    // A continuation line starts with the enclosing indentation and " * ".
    let columns = if config.use_tabs {
        indent.len() * usize::from(config.indent_width.min(24))
    } else {
        indent.len()
    };
    let options = Configuration {
        line_width: config.line_width.saturating_sub(columns as u32 + 3),
        format_apex_doc: false,
        new_line_kind: dprint_core::configuration::NewLineKind::LineFeed,
        ..*config
    };
    let compact = !raw.contains(['\r', '\n']);
    let width = options.line_width as usize;
    let body = &raw[3..raw.len() - 2];
    let mut single = compact && (body.contains("{@") || body.trim().chars().count() + 4 <= width);
    if single && body.trim_start().starts_with('@') {
        let mut words = body.split_whitespace();
        single = words.next().and_then(metadata_tag).is_none()
            || !words.any(|word| metadata_tag(word).is_some());
    }
    let mut protected = Vec::new();
    let mut examples = Vec::new();
    for tag in inline_tags(body, 0) {
        if !tag.closed {
            return raw.into();
        }
        if tag.kind != InlineKind::Code {
            if body[tag.range.clone()].contains(['\r', '\n']) {
                protected.push(tag.range);
            }
            continue;
        }
        // Keep the original delimiters. Only the bytes between them change.
        let start = tag.range.start + 2 + tag.name.len();
        let end = tag.range.end - 1;
        let snippet = clean_text(tag.raw);
        if snippet.is_empty() {
            examples.push((start..end, String::new(), false));
            continue;
        }
        let Ok(mut code) = format_text(&snippet, "apex", &options) else {
            protected.push(tag.range);
            continue;
        };
        code.truncate(code.trim_end().len());
        let inline_width = "{@  }".len() + tag.name.len() + code.chars().count();
        let multiline = code.contains('\n') || inline_width > width;
        single &= !multiline && inline_width + 4 <= width;
        examples.push((start..end, code, multiline));
    }

    let mut out = String::with_capacity(raw.len());
    out.push_str("/**");
    let margin = if single {
        String::new()
    } else {
        format!("\n{indent} *")
    };
    let push_line = |out: &mut String, line: &str| {
        out.push_str(&margin);
        if !line.is_empty() {
            out.push(' ');
            out.push_str(line);
        }
    };
    // Source slices end at a tag name or the end of the comment. After an
    // example, the first line starts with its closing brace on the current line.
    let mut end = None;
    let mut protected = protected.into_iter().peekable();
    let mut source = |out: &mut String, text: &str| {
        let mut previous = 0;
        let mut continuation = None;
        for (i, line) in lines(text).enumerate() {
            let line = if i == 0 {
                line.trim_end()
            } else {
                content(line)
            };
            let line = if end.is_none() {
                line.trim_start()
            } else {
                line
            };
            if end.is_none() && line.is_empty() {
                continue;
            }
            // The opening line already contains inline markup. Keep subsequent
            // lines inside the tag out of both wrapping and block tag detection.
            if protected.peek().is_some() {
                let offset = line.as_ptr() as usize - body.as_ptr() as usize;
                while protected.peek().is_some_and(|span| span.end <= offset) {
                    protected.next();
                }
                if protected.peek().is_some_and(|span| span.start < offset) {
                    push_line(out, line);
                    end = Some(out.len());
                    previous = 0;
                    continuation = None;
                    continue;
                }
            }
            // A new block tag always ends the previous subject.
            let trimmed = line.trim_start();
            if let Some(name) = trimmed.strip_prefix('@') {
                let tag = tag_name(name);
                continuation = if tag.eq_ignore_ascii_case("see") {
                    see_continuation(name[tag.len()..].trim_start())
                } else if name.eq_ignore_ascii_case("group") {
                    Some(ContinuedSubject::Group)
                } else {
                    None
                };
            } else if !trimmed.is_empty()
                && let Some(subject) = continuation.take()
            {
                continuation = match subject {
                    ContinuedSubject::Group => None,
                    ContinuedSubject::See => see_continuation(trimmed),
                    ContinuedSubject::Until(close) => (!line.contains(close)).then_some(subject),
                };
                push_line(out, line);
                end = Some(out.len());
                previous = 0;
                continue;
            }
            if let Some(prefix) = line.strip_suffix("{@code")
                && !single
                && (prefix.trim().is_empty() || prefix.trim_end().ends_with(':') || prefix == "}")
            {
                if prefix == "}" {
                    out.push('}');
                } else if !prefix.trim().is_empty() {
                    push_line(out, prefix.trim_end());
                } else if let Some(last) = end {
                    out.truncate(last);
                }
                push_line(out, "{@code");
            } else if end.is_some() && i == 0 {
                out.push_str(line);
            } else if single && !line.trim_start().starts_with('@') {
                push_line(out, line);
            } else {
                prose(out, line, &margin, width, &mut previous);
            }
            if !line.is_empty() {
                end = Some(out.len());
            }
        }
    };
    let mut pos = 0;
    for (range, code, multiline) in examples {
        source(&mut out, &body[pos..range.start]);
        if code.is_empty() {
            pos = range.end;
            continue;
        }
        if multiline {
            for line in code.lines() {
                push_line(&mut out, line);
            }
            out.push_str(&margin);
        } else {
            out.push(' ');
            out.push_str(&code);
        }
        out.push(' ');
        pos = range.end;
    }
    source(&mut out, &body[pos..]);
    let Some(end) = end else { return raw.into() };
    out.truncate(end); // Discard trailing blank comment lines.
    if !single {
        out.push('\n');
        out.push_str(indent);
    }
    out.push_str(" */");
    out
}

// Formatting a complete example already checks its Apex tree. Compare the
// surrounding markup independently so prose, literals and references cannot
// disappear behind a successful Apex reparse.
pub(crate) fn equivalent(old: &str, new: &str) -> bool {
    fn markup(raw: &str) -> Option<(String, Vec<Cow<'_, str>>)> {
        if !raw.starts_with("/**") || !raw.ends_with("*/") {
            return None;
        }
        let body = raw.get(3..raw.len() - 2)?;
        if !body.contains("{@") {
            return Some((clean(body), Vec::new()));
        }
        let mut text = String::with_capacity(raw.len());
        let mut protected = Vec::new();
        let mut pos = 3;
        for tag in inline_tags(body, 3) {
            if tag.kind == InlineKind::Code && tag.closed {
                text.push_str(&raw[pos..tag.range.start]);
                text.push_str(" {@code} ");
                pos = tag.range.end;
            } else {
                protected.push(clean_text(tag.raw));
            }
        }
        text.push_str(raw.get(pos..raw.len() - 2)?);
        Some((clean(&text), protected))
    }
    fn words(text: &str) -> impl Iterator<Item = &str> {
        let mut group = false;
        text.split_whitespace().map(move |word| {
            let tag = block_tag(word);
            let value = if group {
                group_name(word)
            } else {
                tag.unwrap_or(word)
            };
            group = tag == Some("@group");
            value
        })
    }
    matches!((markup(old),markup(new)),(Some((a, x)),Some((b, y))) if x == y && words(&a).eq(words(&b)))
}

#[cfg(test)]
mod tests {
    use super::{Cow, clean_text, equivalent};

    #[test]
    fn inline_text_borrows_until_margins_need_removal() {
        assert!(matches!(clean_text("  Résumé  "), Cow::Borrowed("Résumé")));
        assert_eq!(clean_text("Résumé\r\n *   text  "), "Résumé\n  text");
    }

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
        assert!(!equivalent(
            "/** {@literal a  b} */",
            "/** {@literal a b} */"
        ));
    }
}
