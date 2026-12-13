use crate::{Configuration, apexdoc, syntax};
use dprint_core::configuration::resolve_new_line_kind;
use tree_sitter::{Node, TreeCursor};

pub fn format_text(source: &str, ext: &str, config: &Configuration) -> Result<String, String> {
    syntax::check_size(source.len())?;
    let text = source.strip_prefix('\u{feff}').unwrap_or(source);
    let bom = &source[..source.len() - text.len()];
    if text.trim().is_empty() {
        return Ok(bom.into());
    }
    let tree = syntax::validated_tree(text, ext)?;
    let root = tree.root_node();
    let mut printer = Printer {
        cursor: root.walk(),
        width_parents: Vec::new(),
        out: String::with_capacity(text.len() + 1),
        text,
        config,
        unit: if config.use_tabs {
            "\t".into()
        } else {
            " ".repeat(config.indent_width.min(24).into())
        },
    };
    printer.print(root, 0, 0, false, "");
    let mut out = printer.out;
    out.push('\n');
    if out.contains('\r') {
        out = out.replace("\r\n", "\n");
    }
    if resolve_new_line_kind(text, config.new_line_kind) == "\r\n" {
        out = out.replace('\n', "\r\n")
    }
    // Reparse every changed output. Identical bytes already have a validated tree.
    if out != text {
        syntax::check_size(bom.len() + out.len())?;
        let check = syntax::parse(&out, ext)?;
        if check.root_node().has_error() || !equivalent(root, check.root_node(), text, &out) {
            return Err("Formatting changed the syntax tree. File left unchanged.".into());
        }
    }
    out.insert_str(0, bom);
    Ok(out)
}

fn equivalent(a: Node, b: Node, x: &str, y: &str) -> bool {
    let mut ac = a.walk();
    let mut bc = b.walk();
    let mut pending = vec![(a, b)];
    while let Some((a, b)) = pending.pop() {
        // The grammar recognises lowercase boolean as a distinct primitive.
        if a.kind_id() != b.kind_id() {
            if a.kind() != "boolean_type" || b.kind() != "type_identifier" {
                return false;
            }
            if !y[b.byte_range()].eq_ignore_ascii_case("boolean") {
                return false;
            }
            continue;
        }
        let count = a.child_count();
        if count != b.child_count() {
            return false;
        }
        if count == 0 {
            let old = &x[a.byte_range()];
            let new = &y[b.byte_range()];
            if old == new {
                continue;
            }
            let same = match a.kind() {
                "block_comment" => {
                    old.replace("\r\n", "\n") == new.replace("\r\n", "\n")
                        || apexdoc::equivalent(old, new)
                }
                "string_literal"
                | "term"
                | "line_comment"
                | "multi_line_string_literal"
                | "assignment_operator"
                | "<="
                | ">="
                | "<<"
                | ">>"
                | ">>>" => old.replace("\r\n", "\n") == new.replace("\r\n", "\n"),
                _ => old.eq_ignore_ascii_case(new),
            };
            if !same {
                return false;
            }
            continue;
        }
        let sorted =
            count > 1 && a.kind() == "modifiers" && a.children(&mut ac).all(|n| movable(n, x));
        if sorted {
            let keys = |n: Node| {
                let mut values: Vec<_> = n
                    .children(&mut n.walk())
                    .filter(|c| c.kind() == "modifier")
                    .map(|c| c.child(0).map(|m| m.kind_id()))
                    .collect();
                values.sort();
                values
            };
            if keys(a) != keys(b) {
                return false;
            }
        }
        pending.extend(
            a.children(&mut ac)
                .filter(|n| !sorted || n.kind() != "modifier")
                .zip(
                    b.children(&mut bc)
                        .filter(|n| !sorted || n.kind() != "modifier"),
                ),
        );
    }
    true
}

// Keep commented modifiers in source order.
// An annotation argument can contain slashes in an ordinary string.
fn movable(node: Node, text: &str) -> bool {
    match node.kind() {
        "annotation" => true,
        "modifier" => !text[node.byte_range()].contains('/'),
        _ => false,
    }
}

struct Printer<'a, 'tree> {
    cursor: TreeCursor<'tree>,
    width_parents: Vec<&'tree str>,
    text: &'a str,
    config: &'a Configuration,
    unit: String,
    out: String,
}
impl<'tree> Printer<'_, 'tree> {
    fn print(
        &mut self,
        node: Node<'tree>,
        depth: usize,
        column: usize,
        query: bool,
        parent: &str,
    ) -> usize {
        let k = node.kind();
        let raw = &self.text[node.byte_range()];
        let query = match k {
            "soql_query_body" | "sosl_query_body" => true,
            "bound_apex_expression" => false,
            _ => query,
        };
        if k == "block_comment" && raw.starts_with("/**") && self.config.format_apex_doc {
            let doc = apexdoc::format(raw, &self.unit.repeat(depth), self.config);
            self.out.push_str(&doc);
            return advance(column, &doc);
        }
        if node.child_count() == 0 {
            let start = self.out.len();
            leaf(node, raw, query, parent, &mut self.out);
            return advance(column, &self.out[start..]);
        }
        // Some grammar productions hide significant bytes (java: and version digits).
        let mut children = layout_children(node, &mut self.cursor);
        let mut end = node.start_byte();
        for c in &children {
            if !self.text[end..c.start_byte()].trim().is_empty() {
                self.out.push_str(raw);
                return advance(column, raw);
            }
            end = c.end_byte();
        }
        if !self.text[end..node.end_byte()].trim().is_empty() {
            self.out.push_str(raw);
            return advance(column, raw);
        }
        if k == "modifiers" && children.len() > 1 && children.iter().all(|&n| movable(n, self.text))
        {
            children.sort_by_key(|n| {
                if n.kind() == "annotation" {
                    0
                } else {
                    rank(&self.text[n.byte_range()])
                }
            });
        }
        let block = matches!(
            k,
            "class_body"
                | "interface_body"
                | "block"
                | "constructor_body"
                | "switch_block"
                | "enum_body"
        ) || k == "accessor_list"
            && children.iter().any(|c| {
                c.kind() == "accessor_declaration" && self.text[c.byte_range()].contains('{')
            });
        let root = k == "parser_output";
        let collection = matches!(k, "array_initializer" | "map_initializer");
        let args = matches!(
            k,
            "argument_list"
                | "formal_parameters"
                | "annotation_argument_list"
                | "comparable_list"
                | "query_option_list"
                | "trigger_event_list"
        );
        let body = matches!(k, "soql_query_body" | "sosl_query_body");
        let width = self.config.line_width as usize;
        let indent = usize::from(self.config.indent_width.min(24));
        let result = k == "sobject_return" && children.last().is_some_and(|c| c.kind() == ")");
        let suffix = match k {
            "trigger_event_list" | "formal_parameters" => node.next_sibling().map_or(0, |n| {
                // Reserve the body opener and, for empty bodies, the closing brace.
                let body = if n.kind() == "trigger_body" {
                    n.child(0).unwrap_or(n)
                } else {
                    n
                };
                match body.kind() {
                    "block" | "constructor_body" => 2 + usize::from(body.child_count() == 2),
                    ";" => 1,
                    _ => 0,
                }
            }),
            _ => usize::from(result && node.next_sibling().is_some_and(|n| n.kind() == ",")),
        };
        let split = block
            || k == "query_expression"
            || collection
                && children
                    .iter()
                    .filter(|n| n.is_named() && !n.is_extra())
                    .nth(1)
                    .is_some()
            || k == "annotation_argument_list"
                && children
                    .iter()
                    .filter(|n| n.kind() == "annotation_key_value")
                    .nth(1)
                    .is_some()
            || (args || k == "subquery" || collection || result)
                && !self.fits(node, width.saturating_sub(column + suffix));
        let fields = matches!(
            k,
            "select_clause" | "returning_clause" | "order_by_clause" | "selected_fields"
        ) && children.iter().any(|n| n.kind() == ",")
            && !self.fits(node, width.saturating_sub(column));
        let conditions = matches!(k, "and_expression" | "or_expression")
            && !self.fits(node, width.saturating_sub(column));
        // Only direct System and Schema qualifiers identify platform types.
        // A custom namespace or nested class may use the same names.
        let custom_scope = k == "scoped_type_identifier" && {
            let qualifier = &self.text[children[0].byte_range()];
            !qualifier.eq_ignore_ascii_case("System") && !qualifier.eq_ignore_ascii_case("Schema")
        };
        let mut col = column;
        let mut ignore_next = false;
        for (i, &child) in children.iter().enumerate() {
            let kind = child.kind();
            let wrap_value = k == "variable_declarator"
                && i > 0
                && children[i - 1].kind() == "assignment_operator"
                && self.wrap_initializer(child, col + 1, (depth + 1) * indent);
            let inner = i > 0
                && (wrap_value
                    || fields && k != "selected_fields"
                    || conditions
                    || split && i + 1 < children.len());
            let level = depth + usize::from(inner);
            if i > 0 {
                let prev = children[i - 1];
                let p = prev.kind();
                let list_break = fields
                    && match k {
                        "order_by_clause" => kind == "order_expression",
                        "selected_fields" => p == ",",
                        _ => i == 1 || p == ",",
                    }
                    || conditions && matches!(kind, "AND" | "OR");
                let preserve_lines = root || block || list_break;
                let comment = prev.is_extra() || child.is_extra();
                let gap = if preserve_lines || comment {
                    // Tree-sitter rows only advance on LF. Count standalone CR
                    // too, stopping once we know there is a blank line.
                    let gap = &self.text.as_bytes()[prev.end_byte()..child.start_byte()];
                    gap.iter()
                        .enumerate()
                        .filter(|&(i, &b)| {
                            b == b'\n' || b == b'\r' && gap.get(i + 1) != Some(&b'\n')
                        })
                        .take(2)
                        .count()
                } else {
                    0
                };
                let trailing = matches!(kind, "line_comment" | "block_comment")
                    && !(split && (args || collection) && p == "," && kind == "block_comment")
                    && gap == 0
                    && !matches!(p, "{" | "(")
                    && !self.text[child.byte_range()].starts_with("/**");
                let newline = wrap_value
                    || p == "line_comment"
                    || !trailing
                        && (root
                            || list_break
                            || body
                                && !(kind == "using_lookup_bind_clause" && p == "using_clause")
                                && (parent != "subquery" || column == depth * indent)
                            || block && p != "{" && kind != ","
                            || split
                                && children.len() > 2
                                && (i + 1 == children.len()
                                    || p == ","
                                    || k == "annotation_argument_list"
                                    || !result && i == 1
                                    || result && (p == "(" || kind.ends_with("_clause")))
                            || k == "modifiers" && p == "annotation"
                            || p == "modifiers"
                                && prev
                                    .child(prev.child_count().saturating_sub(1))
                                    .is_some_and(|n| n.kind() == "annotation")
                            || gap > 0 && comment);
                if newline {
                    self.out.push('\n');
                    let annotated_method = p == "method_declaration"
                        && kind == "method_declaration"
                        && self.text[child.byte_range()].starts_with('@');
                    if annotated_method || gap > 1 && preserve_lines && p != "{" && kind != "}" {
                        self.out.push('\n')
                    }
                    for _ in 0..level {
                        self.out.push_str(&self.unit)
                    }
                    col = level * indent;
                } else if !tight(k, prev, child, self.text) {
                    self.out.push(' ');
                    col += 1;
                }
            }
            col = if ignore_next || custom_scope && kind == "type_identifier" {
                // Leading comments belong to the ignored node and do not consume the directive.
                ignore_next = child.is_extra();
                let part = &self.text[child.byte_range()];
                self.out.push_str(part);
                advance(col, part)
            } else {
                ignore_next = kind == "line_comment"
                    && matches!(
                        self.text[child.byte_range()].trim_end(),
                        "// prettier-ignore" | "// dprint-ignore" | "// biome-ignore format"
                    );
                self.print(child, level, col, query, k)
            };
        }
        col
    }

    // Move a call to the next line if it fits there whole. Collection literals
    // already break at the opening brace, so only measure their "new Type{".
    fn wrap_initializer(&mut self, value: Node<'tree>, start: usize, next: usize) -> bool {
        let width = self.config.line_width as usize;
        let (node, extra) = match value.kind() {
            "method_invocation" | "object_creation_expression" => (value, 1), // semicolon
            "map_creation_expression" | "array_creation_expression"
                if value.child_by_field_name("value").is_some() =>
            {
                (value.child_by_field_name("type").unwrap(), "new {".len())
            }
            _ => return false,
        };
        self.flat_width(node, width.saturating_sub(next + extra))
            .is_some_and(|len| start + len + extra > width)
    }

    fn fits(&mut self, node: Node<'tree>, remaining: usize) -> bool {
        self.flat_width(node, remaining).is_some()
    }

    // Stop as soon as the group exceeds its budget. A cursor keeps even
    // very long binary chains off the Wasm call stack.
    fn flat_width(&mut self, node: Node<'tree>, budget: usize) -> Option<usize> {
        let mut remaining = budget;
        let cursor = &mut self.cursor;
        let parents = &mut self.width_parents;
        cursor.reset(node);
        parents.clear();
        loop {
            let current = cursor.node();
            if cursor.goto_first_child() {
                parents.push(current.kind());
                continue;
            }
            let kind = current.kind();
            let raw = &self.text[current.byte_range()];
            // ApexDoc may expand during printing. Avoid formatting it here just
            // to predict its width.
            if matches!(kind, "line_comment" | "multi_line_string_literal")
                || kind == "block_comment" && self.config.format_apex_doc && raw.starts_with("/**")
            {
                return None;
            }
            let len = raw.chars().take(remaining.saturating_add(1)).count();
            if len > remaining || kind == "block_comment" && raw.contains(['\r', '\n']) {
                return None;
            }
            remaining -= len;
            loop {
                let previous = cursor.node();
                if cursor.goto_next_sibling() {
                    let next = cursor.node();
                    if (previous.is_extra() || next.is_extra())
                        && self.text[previous.end_byte()..next.start_byte()].contains(['\r', '\n'])
                    {
                        return None;
                    }
                    if !tight(parents.last().unwrap(), previous, next, self.text) {
                        if remaining == 0 {
                            return None;
                        }
                        remaining -= 1;
                    }
                    break;
                }
                if !cursor.goto_parent() || cursor.node() == node {
                    return Some(budget - remaining);
                }
                parents.pop();
            }
        }
    }
}

fn advance(column: usize, part: &str) -> usize {
    part.rsplit_once('\n').map_or_else(
        || column + part.chars().count(),
        |(_, last)| last.chars().count(),
    )
}

// A long string concatenation can have thousands of binary nodes. Print
// their tokens in order, keeping parentheses and the actual CST intact.
fn layout_children<'tree>(node: Node<'tree>, cursor: &mut TreeCursor<'tree>) -> Vec<Node<'tree>> {
    if node.kind() != "binary_expression" {
        return node.children(cursor).collect();
    }
    let mut children = Vec::new();
    cursor.reset(node);
    cursor.goto_first_child();
    loop {
        if cursor.node().kind() == "binary_expression" && cursor.goto_first_child() {
            continue;
        }
        children.push(cursor.node());
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() || cursor.node() == node {
                return children;
            }
        }
    }
}

fn tight(parent: &str, prev: Node, next: Node, text: &str) -> bool {
    let left = prev.kind();
    let right = next.kind();
    // In Jorje, joining System to the dot commits to the special runAs
    // statement token. Preserve a separated member access in expressions.
    if right == "."
        && left == "identifier"
        && matches!(parent, "method_invocation" | "field_access")
        && text[prev.byte_range()].eq_ignore_ascii_case("System")
        && next
            .next_sibling()
            .is_some_and(|name| text[name.byte_range()].eq_ignore_ascii_case("runAs"))
    {
        return false;
    }
    // A whitespace-free pair of signs can become an increment or decrement.
    if parent == "unary_expression"
        && matches!(left, "+" | "-")
        && text[next.byte_range()].starts_with(left)
    {
        return false;
    }
    left.trim().is_empty()
        || right.trim().is_empty()
        || matches!(
            right,
            "..."
                | ","
                | ";"
                | ")"
                | "]"
                | "."
                | "safe_navigation_operator"
                | "type_arguments"
                | "dimensions"
                | "dimensions_expr"
                | "formal_parameters"
                | "argument_list"
                | "annotation_argument_list"
                | "map_initializer"
                | "array_initializer"
                | "term_separator_end"
        )
        || matches!(
            left,
            "(" | "[" | "." | "@" | "safe_navigation_operator" | "term_separator_start"
        )
        || left == "{" && right == "}"
        || matches!(parent, "type_arguments" | "type_parameters") && (left == "<" || right == ">")
        || matches!(
            parent,
            "update_expression"
                | "unary_expression"
                | "annotation_key_value"
                | "date_literal_with_param"
                | "bound_apex_expression"
                | "array_access"
                | "currency_literal"
        )
        || right == "("
            && matches!(
                parent,
                "function_expression"
                    | "subtotal_expression"
                    | "formula_expression"
                    | "with_type"
                    | "count_expression"
                    | "sobject_return"
                    | "fields_expression"
                    | "geo_location_type"
                    | "using_listview_clause"
            )
}

fn rank(s: &str) -> usize {
    [
        "global",
        "public",
        "protected",
        "private",
        "abstract",
        "virtual",
        "override",
        "static",
        "final",
        "transient",
        "webservice",
        "testmethod",
    ]
    .iter()
    .position(|m| m.eq_ignore_ascii_case(s))
    .unwrap_or(12)
        + 1
}

const TYPES: &[&str] = &[
    "String",
    "Integer",
    "Long",
    "Double",
    "Decimal",
    "Boolean",
    "Date",
    "Datetime",
    "Time",
    "Blob",
    "Id",
    "Object",
    "List",
    "Map",
    "Set",
    "SObject",
    "Account",
    "Contact",
    "Lead",
    "Opportunity",
    "Case",
    "User",
    "Task",
    "Event",
    "Exception",
    "PageReference",
    "Database",
    "System",
    "Schema",
    "Test",
];

const QUERY_OPTIONS: &[&str] = &["dataspace", "honorEmptyStrings", "explicitNamespace"];

const ANNOTATIONS: &[&str] = &[
    "AuraEnabled",
    "Continuation",
    "Deprecated",
    "Future",
    "HttpDelete",
    "HttpGet",
    "HttpPatch",
    "HttpPost",
    "HttpPut",
    "InvocableMethod",
    "InvocableVariable",
    "IsTest",
    "JsonAccess",
    "NamespaceAccessible",
    "ReadOnly",
    "RemoteAction",
    "RestResource",
    "SuppressWarnings",
    "TestSetup",
    "TestVisible",
];

const ANNOTATION_KEYS: &[&str] = &[
    "SeeAllData",
    "IsParallel",
    "Cacheable",
    "Continuation",
    "Callout",
    "UrlMapping",
    "Label",
    "Description",
    "Required",
    "Category",
    "IconName",
];

fn canonical<'a>(raw: &'a str, words: &[&'a str]) -> &'a str {
    words
        .iter()
        .copied()
        .find(|word| word.eq_ignore_ascii_case(raw))
        .unwrap_or(raw)
}

fn leaf(node: Node, raw: &str, query: bool, parent: &str, out: &mut String) {
    let kind = node.kind();
    if kind == "type_identifier"
        && let Some((base, suffix)) = raw.rsplit_once("__")
    {
        // Preserve custom and namespaced stems. Only recognized object
        // suffixes use platform casing, and only in a type position.
        const SUFFIXES: &[&str] = &[
            "b",
            "c",
            "ChangeEvent",
            "DataCategorySelection",
            "dlm",
            "dlo",
            "e",
            "Feed",
            "History",
            "ka",
            "kav",
            "mdt",
            "Share",
            "x",
        ];
        if let Some(known) = SUFFIXES.iter().find(|s| s.eq_ignore_ascii_case(suffix)) {
            out.push_str(canonical(base, TYPES));
            out.push_str("__");
            out.push_str(known);
        } else {
            out.push_str(raw);
        }
        return;
    }
    let value = match kind {
        // Compound operators may contain case-sensitive comments.
        "<=" | ">=" | "<<" | ">>" | ">>>" => raw,
        "type_identifier" | "boolean_type" => canonical(raw, TYPES),
        "identifier" if parent == "query_option" => canonical(raw, QUERY_OPTIONS),
        "identifier" if parent == "annotation" => canonical(raw, ANNOTATIONS),
        "identifier" if parent == "annotation_key_value" => canonical(raw, ANNOTATION_KEYS),
        "identifier" if parent == "run_as_statement" => canonical(raw, &["System", "runAs"]),
        "Package" | "Version" | "Request" | "testMethod" => kind,
        _ if !node.is_named()
            || query
                && matches!(
                    (kind, parent),
                    ("date_literal", _)
                        | (
                            "identifier",
                            "with_type"
                                | "function_expression"
                                | "count_expression"
                                | "geo_location_type"
                        )
                ) =>
        {
            let start = out.len();
            out.push_str(raw);
            if query {
                out[start..].make_ascii_uppercase()
            } else {
                out[start..].make_ascii_lowercase()
            }
            return;
        }
        _ => raw,
    };
    out.push_str(value)
}
