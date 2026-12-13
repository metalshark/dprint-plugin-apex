use tree_sitter::{Node, Parser, Tree};
use tree_sitter_language::LanguageFn;

unsafe extern "C" {
    fn tree_sitter_apex() -> *const ();
}

pub fn extension(path: &std::path::Path) -> &str {
    path.extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
}

pub fn parse(text: &str, ext: &str) -> Result<Tree, String> {
    let tree = parse_tree(text)?;
    if let Some((node, msg)) = unit_error(tree.root_node(), ext, text) {
        let pos = node.start_position();
        return Err(format!("{msg} at {}:{}", pos.row + 1, pos.column + 1));
    }
    Ok(tree)
}

pub(crate) fn validated_tree(text: &str, ext: &str) -> Result<Tree, String> {
    let tree = parse(text, ext)?;
    let root = tree.root_node();
    if root.has_error() {
        let error = nodes(root).find_map(|node| {
            let msg = problem(node)?;
            let pos = node.start_position();
            Some(format!("{msg} at {}:{}", pos.row + 1, pos.column + 1))
        });
        return Err(error.unwrap_or("Invalid syntax".into()));
    }
    Ok(tree)
}

// Keep the recovery tree for Biome diagnostics, even for a wrong file kind.
pub(crate) fn unit_error<'a>(
    root: Node<'a>,
    ext: &str,
    text: &str,
) -> Option<(Node<'a>, &'static str)> {
    let recovering = root.has_error();
    let mut joins = Vec::new();
    for (node, depth) in preorder::<true>(root) {
        if depth > 160 {
            return Some((node, "Syntax nesting exceeds 160 levels"));
        }
        if !recovering
            && node.is_named()
            && let Some(error) = context_error(node, text, &mut joins)
        {
            return Some(error);
        }
    }
    if recovering {
        return None;
    }
    let trigger = ext.eq_ignore_ascii_case("trigger");
    let named = trigger || ext.eq_ignore_ascii_case("cls");
    let mut seen = false;
    for node in root.children(&mut root.walk()).filter(|n| !n.is_extra()) {
        if ext.eq_ignore_ascii_case("soql") {
            if node.kind() != "soql_query_body" {
                return Some((node, "Expected a SELECT query in a SOQL file"));
            }
        } else if ext.eq_ignore_ascii_case("sosl") {
            if node.kind() != "sosl_query_body" {
                return Some((node, "Expected a FIND search in a SOSL file"));
            }
        } else if matches!(node.kind(), "soql_query_body" | "sosl_query_body") {
            return Some((node, "Expected brackets around an Apex query"));
        }
        if named {
            if seen
                || !(node.kind() == "trigger_declaration"
                    || !trigger
                        && matches!(
                            node.kind(),
                            "class_declaration" | "interface_declaration" | "enum_declaration"
                        ))
            {
                return Some((
                    node,
                    if trigger {
                        "Expected a single trigger declaration"
                    } else {
                        "Expected a single Apex type or trigger declaration"
                    },
                ));
            }
            seen = true;
        }
    }
    None
}

// Only bare names in these productions are reserved. Member access and
// qualified paths have their own rules, as do the names of query functions.
fn reserved(name: &str, query: bool) -> bool {
    let mut buf = [0; 11];
    let Some(word) = buf.get_mut(..name.len()) else {
        return false;
    };
    word.copy_from_slice(name.as_bytes());
    word.make_ascii_lowercase();
    match &*word {
        b"commit" => !query,
        b"bind" | b"excludes" | b"first" | b"includes" | b"java" | b"last" | b"returning"
        | b"set" | b"sharing" | b"transient" | b"with" | b"without" | b"get" | b"find"
        | b"before" | b"after" | b"cube" | b"rollup" | b"count" => query,
        b"abstract" | b"and" | b"as" | b"asc" | b"break" | b"bulk" | b"by" | b"catch"
        | b"class" | b"continue" | b"delete" | b"desc" | b"do" | b"else" | b"enum" | b"extends"
        | b"false" | b"final" | b"finally" | b"for" | b"from" | b"global" | b"having" | b"if"
        | b"implements" | b"in" | b"insert" | b"instanceof" | b"interface" | b"like" | b"limit"
        | b"list" | b"map" | b"merge" | b"new" | b"not" | b"null" | b"nulls" | b"on" | b"or"
        | b"override" | b"private" | b"protected" | b"public" | b"return" | b"select"
        | b"static" | b"super" | b"testmethod" | b"this" | b"throw" | b"trigger" | b"true"
        | b"try" | b"undelete" | b"update" | b"upsert" | b"using" | b"virtual" | b"webservice"
        | b"where" | b"while" => true,
        _ => false,
    }
}

// Only compare explicit object names. Relationship paths need schema resolution.
fn primary_object(query: Node) -> Option<Node> {
    let from = query.child_by_field_name("from_clause")?;
    let source = from
        .named_children(&mut from.walk())
        .find(|n| !n.is_extra())?;
    let storage = if source.kind() == "storage_alias" {
        source.child(0)?
    } else {
        source
    };
    storage.child(0).filter(|n| n.kind() == "identifier")
}

// A source alias may qualify a direct join field without traversing a relationship.
fn direct_join_operand(left: Node, query: Node, text: &str) -> bool {
    if left.kind() != "field_identifier" {
        return false;
    }
    let Some(path) = left.child(0).filter(|n| n.kind() == "dotted_identifier") else {
        return true;
    };
    let mut cursor = path.walk();
    let mut parts = path.named_children(&mut cursor).filter(|n| !n.is_extra());
    let Some(prefix) = parts.next() else {
        return false;
    };
    if parts.count() != 1 {
        return false;
    }
    let Some(from) = query.child_by_field_name("from_clause") else {
        return false;
    };
    let name = &text[prefix.byte_range()];
    from.named_children(&mut from.walk())
        .filter_map(|source| source.child_by_field_name("alias"))
        .any(|alias| name.eq_ignore_ascii_case(&text[alias.byte_range()]))
}

pub(crate) fn embedded_search(node: Node) -> bool {
    std::iter::successors(node.parent(), Node::parent)
        .find(|p| p.kind() == "sosl_query_body")
        .and_then(|search| search.parent())
        .is_some_and(|p| p.kind() == "query_expression")
}

#[derive(Eq, Hash, PartialEq)]
enum SwitchValue<'a> {
    Null,
    Number(i64),
    String(std::borrow::Cow<'a, str>),
    Verbatim(&'a str),
    Enum(String),
}

// Decode once for comparison only. Keep the quotes in both borrowed and owned keys.
fn switch_string(literal: &str) -> SwitchValue<'_> {
    if !literal.contains('\\') {
        return SwitchValue::String(literal.into());
    }
    let mut units = literal.encode_utf16();
    let decoded = std::iter::from_fn(|| {
        let unit = units.next()?;
        if unit != b'\\' as u16 {
            return Some(unit);
        }
        // The ordinary string grammar guarantees complete escapes.
        Some(match (units.next()? as u8).to_ascii_lowercase() {
            b'u' => units.by_ref().take(4).try_fold(0, |value, digit| {
                Some((value << 4) | (digit as u8 as char).to_digit(16)? as u16)
            })?,
            b'n' => 10,
            b'r' => 13,
            b't' => 9,
            b'b' => 8,
            b'f' => 12,
            b's' => 32,
            other => other as u16,
        })
    });
    match char::decode_utf16(decoded).collect::<Result<String, _>>() {
        Ok(value) => SwitchValue::String(value.into()),
        Err(_) => SwitchValue::Verbatim(literal),
    }
}

fn switch_value<'a>(node: Node, text: &'a str) -> Option<SwitchValue<'a>> {
    let raw = |n: Node| &text[n.byte_range()];
    let number = |n| raw(n).trim_end_matches(['l', 'L']).parse::<i64>().ok();
    Some(match node.kind() {
        "null_literal" => SwitchValue::Null,
        "string_literal" => switch_string(raw(node)),
        "multi_line_string_literal" => SwitchValue::Verbatim(raw(node)),
        "identifier" => SwitchValue::Enum(raw(node).to_ascii_lowercase()),
        "int" => SwitchValue::Number(number(node)?),
        "unary_expression" => {
            let operand = node.child_by_field_name("operand")?;
            if operand.kind() != "int" {
                return None;
            }
            let magnitude = number(operand)?;
            SwitchValue::Number(match node.child_by_field_name("operator")?.kind() {
                "-" => -magnitude,
                "+" => magnitude,
                _ => return None,
            })
        }
        _ => return None,
    })
}

// Keep namespace boundaries and ignore comments and spacing around dots.
fn qualified_name(node: Node, text: &str) -> String {
    if node.child_count() == 0 {
        return text[node.byte_range()].to_ascii_lowercase();
    }
    let mut path = String::new();
    for part in nodes(node).filter(|n| !n.is_extra() && n.child_count() == 0) {
        path.push_str(&text[part.byte_range()]);
    }
    path.make_ascii_lowercase();
    path
}

fn context_error<'a>(
    n: Node<'a>,
    text: &str,
    joins: &mut Vec<usize>,
) -> Option<(Node<'a>, &'static str)> {
    let raw = |node: Node| &text[node.byte_range()];
    let field = |key| n.child_by_field_name(key);
    let next_non_extra_sibling = || {
        let mut next = n.next_named_sibling()?;
        while next.is_extra() {
            next = next.next_named_sibling()?;
        }
        Some(next)
    };
    match n.kind() {
        "int" if n.byte_range().len() >= 10 => {
            let token = raw(n);
            if let Some(digits) = token.strip_suffix(['l', 'L']) {
                if digits.parse::<i64>().is_err() {
                    return Some((n, "Apex Long literal exceeds 9223372036854775807"));
                }
            } else if token.trim_start_matches('-').parse::<i32>().is_err() {
                // Only inspect context on overflow. Query literals share this
                // token, but binds switch back to Apex expression syntax.
                for parent in std::iter::successors(n.parent(), Node::parent) {
                    match parent.kind() {
                        // Jorje parses the magnitude before applying the paging sign.
                        "limit_clause" | "offset_clause" => {
                            return Some((n, "Query paging magnitude exceeds 2147483647"));
                        }
                        "bound_apex_expression" => break,
                        "soql_query_body" | "sosl_query_body" => return None,
                        _ => {}
                    }
                }
                return Some((n, "Apex Integer literal exceeds 2147483647"));
            }
        }
        "method_invocation" | "field_access"
            if raw(n)
                .as_bytes()
                .get(..7)
                .is_some_and(|s| s.eq_ignore_ascii_case(b"System.")) =>
        {
            let name = field(if n.kind() == "field_access" {
                "field"
            } else {
                "name"
            })?;
            if raw(name).eq_ignore_ascii_case("runAs") && name.start_byte() == n.start_byte() + 7 {
                return Some((name, "System.runAs requires a statement block"));
            }
        }
        "run_as_statement" => {
            let name = field("name")?;
            if !text[n.start_byte()..name.end_byte()].eq_ignore_ascii_case("System.runAs") {
                return Some((name, "Expected System.runAs before a block"));
            }
        }
        // TYPEOF branch object names follow Apex identifier rules.
        "when_expression" => {
            let name = field("name")?;
            if reserved(raw(name), false) {
                return Some((name, "Reserved TYPEOF object name"));
            }
        }
        "class_declaration"
        | "enum_constant"
        | "interface_declaration"
        | "enum_declaration"
        | "trigger_declaration"
        | "method_declaration"
        | "when_sobject_type"
        | "formal_parameter"
        | "variable_declarator"
        | "enhanced_for_statement" => {
            let name = field("name")?;
            if reserved(raw(name), false) {
                return Some((name, "Reserved Apex declaration name"));
            }
            if n.kind() == "formal_parameter"
                && let Some(dots) = field("variadic")
            {
                // Jorje reads the qualified type and ellipsis as one token.
                let ty = field("type")?;
                if ty.end_byte() != dots.start_byte()
                    || name.start_byte() == dots.end_byte()
                    || !raw(ty)
                        .chars()
                        .all(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '$'))
                {
                    return Some((
                        dots,
                        "Expected a variadic parameter such as String... items",
                    ));
                }
            }
        }
        "field_identifier" | "storage_identifier" | "storage_alias" | "alias_expression"
        | "sobject_return" => {
            let name = match n.kind() {
                "storage_alias" | "alias_expression" => {
                    let alias = field("alias")?;
                    if n.parent()?.kind() == "selected_fields" {
                        let function = n.child(0)?.child_by_field_name("function_name")?;
                        if !raw(function).eq_ignore_ascii_case("format") {
                            return Some((alias, "Expected FORMAT for an SOSL field alias"));
                        }
                        if embedded_search(n) {
                            return Some((alias, "SOSL field aliases are unavailable in Apex"));
                        }
                    }
                    // Salesforce reserves GROUP as an alias, but Group is an sObject.
                    if raw(alias).eq_ignore_ascii_case("group") {
                        return Some((alias, "Reserved query alias"));
                    }
                    alias
                }
                "sobject_return" => field("object")?,
                _ => n,
            };
            if reserved(raw(name), true) {
                return Some((name, "Reserved query identifier"));
            }
        }
        "try_statement" if n.named_child_count() >= 3 => {
            let mut cursor = n.walk();
            let mut types = n
                .named_children(&mut cursor)
                .filter_map(|clause| {
                    clause
                        .child_by_field_name("parameter")?
                        .child_by_field_name("type")
                })
                .peekable();
            let first = types.next()?;
            types.peek()?; // A single catch followed by finally needs no table.
            let mut seen = std::collections::HashSet::new();
            seen.insert(qualified_name(first, text));
            for ty in types {
                if !seen.insert(qualified_name(ty, text)) {
                    return Some((ty, "Duplicate Apex catch type"));
                }
            }
        }
        "switch_block" => {
            let mut values = std::collections::HashSet::new();
            let mut cursor = n.walk();
            let mut rules = n
                .named_children(&mut cursor)
                .filter(|c| !c.is_extra())
                .peekable();
            while let Some(rule) = rules.next() {
                let label = rule.child(0)?;
                if label.child(label.child_count() - 1)?.kind() == "else" {
                    if rules.peek().is_some() {
                        return Some((label, "Apex when else must be the last switch branch"));
                    }
                    break;
                }
                for value in label.named_children(&mut label.walk()) {
                    if let Some(key) = switch_value(value, text)
                        && !values.insert(key)
                    {
                        return Some((value, "Duplicate Apex when value"));
                    }
                }
            }
        }
        "accessor_list" => {
            let mut seen = [false; 2];
            for child in n.named_children(&mut n.walk()).filter(|c| !c.is_extra()) {
                let tag = child.child_by_field_name("accessor")?;
                let index = usize::from(tag.kind() == "get");
                if seen[index] {
                    return Some((tag, "Duplicate property accessor"));
                }
                seen[index] = true;
            }
        }
        "instanceof_expression" => {
            let comparison = |expr: Node| {
                expr.kind() == "instanceof_expression"
                    || expr.child_by_field_name("operator").is_some_and(|op| {
                        matches!(
                            op.kind(),
                            "==" | "!=" | "<>" | "===" | "!==" | "<" | ">" | "<=" | ">="
                        )
                    })
            };
            if field("left").is_some_and(comparison) || n.parent().is_some_and(comparison) {
                return Some((n, "Parenthesize instanceof when combining comparisons"));
            }
        }
        "for_update_clause" => {
            let order = n.parent()?.child_by_field_name("order_by_clause")?;
            return Some((order, "ORDER BY is unavailable with FOR UPDATE"));
        }
        "count_expression" => {
            if !raw(field("function_name")?).eq_ignore_ascii_case("count") {
                return Some((n, "Only COUNT accepts an empty argument list"));
            }
            // Look only at the query owning this SELECT, including in subqueries.
            let query = n.parent()?.parent()?;
            if let Some(order) = query.child_by_field_name("order_by_clause") {
                return Some((order, "ORDER BY is unavailable with COUNT()"));
            }
        }
        "function_expression" => {
            let parent = n.parent()?;
            if parent.kind() == "function_expression"
                && parent.parent()?.kind() == "function_expression"
            {
                return Some((n, "Query functions cannot be nested more than twice"));
            }
            // Only DISTANCE has a unit argument.
            let unit = field("unit")?;
            if !raw(unit).eq_ignore_ascii_case("'km'") && !raw(unit).eq_ignore_ascii_case("'mi'") {
                return Some((unit, "Expected 'km' or 'mi' for DISTANCE"));
            }
            match parent.kind() {
                "group_by_clause" | "subtotal_expression" => {
                    return Some((n, "DISTANCE is unavailable in GROUP BY"));
                }
                "comparison_expression" => {
                    let op = next_non_extra_sibling()?;
                    if !matches!(raw(op), "<" | ">") {
                        return Some((op, "DISTANCE requires < or >"));
                    }
                }
                _ => {}
            }
        }
        "calculated_field" => {
            let op = next_non_extra_sibling()?;
            if op.kind() != "value_comparison_operator" || raw(op).eq_ignore_ascii_case("LIKE") {
                return Some((op, "Expected a scalar comparison after field arithmetic"));
            }
        }
        "subquery" => {
            let parent = n.parent()?;
            let body = n
                .named_children(&mut n.walk())
                .find(|c| c.kind() == "soql_query_body")?;
            let join = parent.kind() == "comparison_expression";
            if join {
                // Stop at this WHERE so an independent query in an Apex bind
                // never inherits restrictions from the enclosing expression.
                let mut scope = parent.parent()?;
                while scope.kind() == "and_expression" {
                    scope = scope.parent()?;
                }
                if scope.kind() != "where_clause" {
                    return Some((parent, "Joins require a WHERE condition outside OR and NOT"));
                }
                let query = scope.parent()?;
                if query.parent().is_some_and(|p| p.kind() == "subquery") {
                    return Some((parent, "Joins are unavailable inside subquery filters"));
                }
                if let (Some(outer), Some(inner)) = (primary_object(query), primary_object(body))
                    && raw(outer).eq_ignore_ascii_case(raw(inner))
                {
                    return Some((
                        inner,
                        "A join cannot query the same object as its outer query",
                    ));
                }
                // Preorder visits joins in source order. Keep outer counts live
                // while traversing independent queries inside Apex binds.
                while joins.last().is_some_and(|&end| end <= n.start_byte()) {
                    joins.pop();
                }
                let end = scope.end_byte();
                if joins.ends_with(&[end, end]) {
                    return Some((parent, "At most two joins are allowed per WHERE clause"));
                }
                joins.push(end);
                let left = parent.child(0)?;
                if !direct_join_operand(left, query, text) {
                    return Some((left, "Expected a direct field on the left of a join"));
                }
            }
            for clause in body
                .named_children(&mut body.walk())
                .filter(|c| !c.is_extra())
            {
                if join && clause.kind() == "select_clause" {
                    // A semi-join or anti-join projects one field without traversal.
                    let mut cursor = clause.walk();
                    let mut columns = clause.named_children(&mut cursor).filter(|c| !c.is_extra());
                    let column = columns.next()?;
                    let value = if column.kind() == "alias_expression" {
                        column.child(0)?
                    } else {
                        column
                    };
                    if value.kind() != "field_identifier"
                        || value.child(0)?.kind() == "dotted_identifier"
                    {
                        return Some((value, "Expected a single unqualified join field"));
                    }
                    if let Some(extra) = columns.next() {
                        return Some((extra, "A join subquery selects only one field"));
                    }
                    continue;
                }
                if matches!(
                    clause.kind(),
                    "set_options_clause" | "all_rows_clause" | "for_update_clause"
                ) || join
                    && !matches!(
                        clause.kind(),
                        "from_clause" | "using_clause" | "where_clause" | "with_clause"
                    )
                {
                    return Some((clause, "Clause is unavailable in this subquery"));
                }
            }
        }
        "set_comparison_operator" if matches!(n.child(0)?.kind(), "INCLUDES" | "EXCLUDES") => {
            let next = next_non_extra_sibling()?;
            if next.kind() != "comparable_list" {
                return Some((next, "Expected a parenthesized value list"));
            }
        }
        "returning_clause" if n.named_child_count() > 1 => {
            let mut objects = std::collections::HashSet::new();
            let mut has_view = false;
            for result in n.named_children(&mut n.walk()).filter(|c| !c.is_extra()) {
                let object = result.child_by_field_name("object")?;
                if !objects.insert(qualified_name(object, text)) {
                    return Some((object, "Duplicate object in SOSL RETURNING"));
                }
                if let Some(view) = result
                    .child_by_field_name("using_clause")
                    .and_then(|c| c.child_by_field_name("list_view"))
                {
                    if has_view {
                        return Some((view, "Only one list view is allowed per SOSL search"));
                    }
                    has_view = true;
                }
            }
        }
        "with_snippet_expression" => {
            let length = field("length")?;
            if raw(length).starts_with('-') && embedded_search(n) {
                return Some((length, "Expected a nonnegative snippet length in Apex"));
            }
        }
        "term_separator_start" if embedded_search(n) => {
            return Some((n, "Use a quoted FIND term or bind inside Apex"));
        }
        _ => {}
    }
    None
}

pub(crate) fn check_size(bytes: usize) -> Result<(), String> {
    if bytes > 4 * 1024 * 1024 {
        return Err("File exceeds 4 MiB".into());
    }
    Ok(())
}

pub(crate) fn parse_tree(text: &str) -> Result<Tree, String> {
    check_size(text.len())?;
    let mut parser = Parser::new();
    // SAFETY: build.rs links the generated Tree-sitter language constructor.
    let lang = unsafe { LanguageFn::from_raw(tree_sitter_apex) };
    parser
        .set_language(&lang.into())
        .map_err(|e| e.to_string())?;
    parser.parse(text, None).ok_or("Parser stopped".into())
}

pub(crate) fn nodes(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    preorder::<false>(node).map(|(node, _)| node)
}

// Only validation needs the layout pass's binary-chain depth accounting.
fn preorder<const TRACK_DEPTH: bool>(node: Node<'_>) -> impl Iterator<Item = (Node<'_>, usize)> {
    let mut cursor = node.walk();
    let mut depth = 0;
    let mut ancestors = Vec::new();
    let mut done = false;
    std::iter::from_fn(move || {
        if done {
            return None;
        }
        let node = cursor.node();
        let binary = TRACK_DEPTH && node.kind() == "binary_expression";
        let level = depth + usize::from(!binary || ancestors.last() != Some(&true));
        if cursor.goto_first_child() {
            if TRACK_DEPTH {
                ancestors.push(binary);
                depth = level;
            }
        } else {
            while !cursor.goto_next_sibling() {
                if !cursor.goto_parent() {
                    done = true;
                    break;
                }
                if TRACK_DEPTH {
                    let binary = ancestors.pop().unwrap();
                    depth -= usize::from(!binary || ancestors.last() != Some(&true));
                }
            }
        }
        Some((node, level))
    })
}

pub fn problem(n: Node) -> Option<String> {
    if n.is_missing() {
        // Error recovery inserts the first alternative (often TRUE), even
        // when the omitted option value could be a string or a bind.
        if let Some(parent) = n.parent()
            && parent.kind() == "boolean"
            && parent.parent().is_some_and(|p| p.kind() == "query_option")
        {
            return Some("Expected a value after '=' in SET OPTIONS".into());
        }
        Some(format!("Expected {}", n.kind()))
    } else if n.is_error() {
        if n.child(0).is_some_and(|c| c.kind() == "SET")
            && n.child(1).is_some_and(|c| c.kind() == "OPTIONS")
        {
            return Some(
                "Expected SET OPTIONS :options or SET OPTIONS (name = value, ...) after query filters and paging".into(),
            );
        }
        if n.parent().is_some_and(|p| p.kind() == "query_option_list") {
            return Some("Expected comma-separated name = value pairs in SET OPTIONS".into());
        }
        Some("Unexpected syntax".into())
    } else {
        None
    }
}
