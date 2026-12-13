use crate::{
    Apex, Configuration,
    apexdoc::{BlockKind, InlineKind},
    ast::{Declaration, DeclarationKind, Expression, ExpressionKind, Predicate, Syntax},
    syntax,
};
use biome_plugin_sdk::{AnalysisInput, LintHandler, types::*};
use std::ops::Range;
use tree_sitter::Node;

const RULES: [(&str, &str, &str); 6] = [
    (
        "performance",
        "noQueryInLoop",
        "Move repeated SOQL and SOSL queries outside the loop.",
    ),
    (
        "performance",
        "noDmlInLoop",
        "Collect records and perform DML outside the loop.",
    ),
    (
        "suspicious",
        "noDebug",
        "Remove System.debug calls before deployment.",
    ),
    (
        "correctness",
        "noUnknownApexDocParam",
        "Document a parameter declared by this method.",
    ),
    (
        "correctness",
        "noInvalidApexDoc",
        "Check ApexDoc tags against their declaration.",
    ),
    (
        "correctness",
        "noUnsupportedSyntax",
        "Use supported Apex declarations, trigger syntax and query options.",
    ),
];

fn selected(request: &LintRequest, category: AnalysisCategory, rule: Option<usize>) -> bool {
    if !request.categories.is_empty() && !request.categories.contains(&category) {
        return false;
    }
    let Some(i) = rule else { return true };
    if request.only.is_empty() && request.skip.is_empty() {
        return true;
    }
    let (group, name, _) = RULES[i];
    let key = format!("{group}/{name}");
    let matches = |s: &String| s == group || s == &key;
    (request.only.is_empty() || request.only.iter().any(matches))
        && !request.skip.iter().any(matches)
}

impl LintHandler<Configuration> for Apex {
    fn lint_info(&mut self, _: &LintInfoRequest) -> LintInfo {
        LintInfo::new("apex", "Salesforce Apex")
            .with_options_schema(
                serde_json::from_str(include_str!("../schema.json")).expect("valid bundled schema"),
            )
            .with_languages(
                ["soql", "sosl"]
                    .map(|id| {
                        LanguageInfo::new(id, id.to_uppercase())
                            .with_file_extensions(vec![id.into()])
                    })
                    .into(),
            )
            .with_rules(
                RULES
                    .iter()
                    .map(|&(group, name, summary)| {
                        RuleInfo::new(
                            group,
                            name,
                            Severity::Warning,
                            env!("CARGO_PKG_VERSION"),
                            summary,
                        )
                        .with_recommended(true)
                    })
                    .collect(),
            )
    }
    fn lint(
        &mut self,
        req: &LintRequest,
        input: AnalysisInput<'_, Configuration>,
    ) -> Result<Analysis, String> {
        if input.token.is_cancelled() {
            return Err("Lint cancelled".into());
        }
        let text = input.text;
        let ext = syntax::extension(input.path);
        let tree = syntax::parse_tree(text)?;
        let unit_error = syntax::unit_error(tree.root_node(), ext, text);
        let mut diagnostics = Vec::new();
        let max = req.max_diagnostics.map_or(usize::MAX, |n| n as usize);
        let has_errors = unit_error.is_some() || tree.root_node().has_error();
        let enabled: [bool; RULES.len()] =
            std::array::from_fn(|i| selected(req, AnalysisCategory::Lint, Some(i)));
        let requested = if has_errors {
            selected(req, AnalysisCategory::Syntax, None)
        } else {
            enabled.contains(&true)
        };
        if max == 0 || !requested {
            return Ok(Analysis::new().with_has_errors(has_errors));
        }
        let emit = |diagnostics: &mut Vec<Diagnostic>,
                    range: Range<usize>,
                    rule: Option<usize>,
                    msg: Option<String>| {
            if diagnostics.len() >= max || rule.is_some_and(|i| !enabled[i]) {
                return;
            }
            let Some(span) = ByteRange::new(range.start as u32, range.end as u32) else {
                return;
            };
            if !req.ranges.is_empty()
                && !req.ranges.iter().any(|r| {
                    // Cursors and missing tokens are points on either edge.
                    if r.start() == r.end() || span.start() == span.end() {
                        r.start() <= span.end() && span.start() <= r.end()
                    } else {
                        r.start() < span.end() && span.start() < r.end()
                    }
                })
            {
                return;
            }
            let (severity, key, summary) = if let Some(i) = rule {
                let (group, name, summary) = RULES[i];
                (Severity::Warning, format!("lint/{group}/{name}"), summary)
            } else {
                (Severity::Error, "parse".into(), "Unexpected syntax")
            };
            diagnostics.push(
                Diagnostic::new(
                    severity,
                    vec![Span::plain(msg.unwrap_or_else(|| summary.into()))],
                )
                .with_category(key)
                .with_range(span),
            )
        };
        if let Some((node, msg)) = unit_error {
            emit(&mut diagnostics, node.byte_range(), None, Some(msg.into()));
        }
        // Only the outermost repeated range matters. Its nested loops also
        // repeat their initializers, unlike the outer loop's initializer.
        let mut repeated = 0..0;
        let mut trigger_end = 0;
        for n in syntax::nodes(tree.root_node()) {
            if diagnostics.len() >= max || unit_error.is_some() {
                break;
            }
            let mut report = |range, rule, msg| emit(&mut diagnostics, range, rule, msg);
            if has_errors {
                if let Some(problem) = syntax::problem(n) {
                    report(n.byte_range(), None, Some(problem))
                }
                continue;
            }
            if !n.is_named() {
                continue;
            }
            let in_loop = repeated.contains(&n.start_byte());
            if !in_loop
                && (enabled[0] || enabled[1])
                && let Some(range) = loop_range(n)
            {
                repeated = range;
                continue;
            }
            let rule = match n.kind() {
                "query_expression" if in_loop => 0,
                "dml_expression" if in_loop => 1,
                "method_invocation" if enabled[2] || in_loop => {
                    let Some(call) = Syntax::new(n, text).expression() else {
                        continue;
                    };
                    let Some(rule) = call_rule(call, in_loop) else {
                        continue;
                    };
                    rule
                }
                "sosl_query_body" | "soql_query_body"
                    if enabled[5]
                        && (n.kind() == "sosl_query_body"
                            || n.child_by_field_name("with_clause").is_some()) =>
                {
                    check_query_clauses(Syntax::new(n, text), |target, msg| {
                        report(target.range(), Some(5), Some(msg.into()));
                    });
                    continue;
                }
                "with_highlight" if enabled[5] && syntax::embedded_search(n) => {
                    report(
                        n.byte_range(),
                        Some(5),
                        Some("Salesforce documents WITH HIGHLIGHT for SOAP and REST. Verify support before using it in Apex.".into()),
                    );
                    continue;
                }
                "formal_parameters" if enabled[5] && n.named_child_count() > 32 => {
                    // Comments count as named children. Only inspect potentially long lists.
                    if n.parent().is_some_and(|p| p.kind() == "method_declaration")
                        && let Some(extra) = Syntax::new(n, text).children().nth(32)
                    {
                        report(
                            extra.range(),
                            Some(5),
                            Some("Apex methods accept at most 32 input parameters.".into()),
                        );
                    }
                    continue;
                }
                "trigger_body" if enabled[5] => {
                    trigger_end = n.end_byte();
                    continue;
                }
                "static" if enabled[5] && n.start_byte() < trigger_end => {
                    report(
                        n.byte_range(),
                        Some(5),
                        Some(
                            "Move static declarations out of the trigger and into an Apex class."
                                .into(),
                        ),
                    );
                    continue;
                }
                "before_undelete" if enabled[5] => {
                    report(
                        n.byte_range(),
                        Some(5),
                        Some("Use after undelete. Salesforce has no before undelete event.".into()),
                    );
                    continue;
                }
                kind @ ("offset_clause" | "limit_clause") if enabled[5] => {
                    let Some(value) = n.child_by_field_name("value") else {
                        continue;
                    };
                    if value.kind() != "int"
                        || matches!(text[value.byte_range()].parse::<i32>(), Ok(0..=2000))
                    {
                        continue;
                    }
                    let msg = if kind == "offset_clause" {
                        "Use an OFFSET between 0 and 2000."
                    } else if n
                        .parent()
                        .is_some_and(|p| matches!(p.kind(), "sosl_query_body" | "sobject_return"))
                    {
                        "Use a LIMIT between 0 and 2000. The cap applies to the entire SOSL search."
                    } else {
                        continue;
                    };
                    report(value.byte_range(), Some(5), Some(msg.into()));
                    continue;
                }
                kind @ ("with_network_expression"
                | "with_pricebook_expression"
                | "with_metadata_expression")
                    if enabled[5] =>
                {
                    let Some(value) = Syntax::new(n, text).children().next() else {
                        continue;
                    };
                    let msg = match kind {
                        "with_network_expression" if value.kind() == "null_literal" => {
                            "Specify a quoted NetworkId. Use an all-zero ID for an internal search."
                        }
                        "with_pricebook_expression" if value.kind() != "string_literal" => {
                            "Specify a single quoted PricebookId with '='."
                        }
                        "with_metadata_expression"
                            if !value.text().eq_ignore_ascii_case("'LABELS'")
                                && !value.text().contains('\\') =>
                        {
                            "Use 'LABELS' to request field labels with WITH METADATA."
                        }
                        _ => continue,
                    };
                    report(value.range(), Some(5), Some(msg.into()));
                    continue;
                }
                _ if enabled[3] || enabled[4] => {
                    if let Some(decl) = Syntax::new(n, text).declaration() {
                        check_doc(decl, |range, rule, msg| {
                            report(range, Some(rule), Some(msg))
                        });
                    }
                    continue;
                }
                _ => continue,
            };
            report(n.byte_range(), Some(rule), None)
        }
        Ok(Analysis::new()
            .with_diagnostics(diagnostics)
            .with_has_errors(has_errors))
    }
    fn debug_tree(&mut self, input: AnalysisInput<'_, Configuration>) -> Result<String, String> {
        Ok(syntax::parse(input.text, syntax::extension(input.path))?
            .root_node()
            .to_sexp())
    }
}

fn check_query_clauses(search: Syntax<'_>, mut warn: impl FnMut(Syntax<'_>, &'static str)) {
    fn filters_status(predicate: Predicate<'_>) -> bool {
        if let Some((field, _, _)) = predicate.comparison() {
            return field.text().eq_ignore_ascii_case("PublishStatus");
        }
        predicate.terms().any(filters_status)
    }

    let mut groups = [""; 3];
    let mut first = None;
    let filters = search
        .children()
        .filter_map(Syntax::clause)
        .flat_map(|c| c.category_filters());
    for (i, filter) in filters.enumerate() {
        first.get_or_insert(filter.syntax);
        if i == groups.len() {
            warn(filter.group, "Use at most three data category conditions.");
            break;
        }
        let name = filter.group.text();
        if groups[..i].iter().any(|g| g.eq_ignore_ascii_case(name)) {
            warn(filter.group, "Specify each data category group only once.");
        }
        groups[i] = name;
    }
    if search.kind() != "sosl_query_body" {
        return;
    }
    let Some(returning) = search.field("returning_clause").and_then(Syntax::clause) else {
        if let Some(category) = first {
            warn(
                category,
                "Add a RETURNING clause to this data category search.",
            );
        } else if search
            .parent()
            .is_some_and(|p| p.kind() == "query_expression")
        {
            warn(
                search.child("find_clause").unwrap_or(search),
                "Add a RETURNING clause to SOSL in Apex.",
            );
        }
        return;
    };
    if first.is_none() {
        return;
    }
    for result in returning.returning() {
        let name = result.object.text();
        let article = name.eq_ignore_ascii_case("KnowledgeArticleVersion")
            || name
                .as_bytes()
                .last_chunk::<5>()
                .is_some_and(|s| s.eq_ignore_ascii_case(b"__kav"));
        if article
            && !result
                .clauses()
                .filter_map(|c| c.predicate())
                .any(filters_status)
        {
            warn(
                result.object,
                "Filter Knowledge articles by PublishStatus when searching by data category.",
            );
        }
    }
}

fn call_rule(call: Expression, in_loop: bool) -> Option<usize> {
    let receiver = call.receiver()?;
    let name = call.name()?.text();
    let obj = match receiver.kind {
        ExpressionKind::Name => receiver.syntax.text(),
        ExpressionKind::Field
            if receiver
                .receiver()?
                .syntax
                .text()
                .eq_ignore_ascii_case("System") =>
        {
            receiver.name()?.text()
        }
        _ => return None,
    };
    if obj.eq_ignore_ascii_case("System") && name.eq_ignore_ascii_case("debug") {
        return Some(2);
    }
    if !in_loop {
        return None;
    }

    let matches = |names: &[&str]| names.iter().any(|n| name.eq_ignore_ascii_case(n));
    if obj.eq_ignore_ascii_case("Search") {
        return matches(&["find", "query"]).then_some(0);
    }
    if !obj.eq_ignore_ascii_case("Database") {
        return None;
    }
    if matches(&[
        "query",
        "queryWithBinds",
        "countQuery",
        "countQueryWithBinds",
        "getQueryLocator",
        "getQueryLocatorWithBinds",
        "getCursor",
        "getCursorWithBinds",
        "getPaginationCursor",
        "getPaginationCursorWithBinds",
    ]) {
        // The query_expression visitor reports a literal at its own span.
        let mut arg = call.arguments().next()?;
        while arg.kind == ExpressionKind::Group {
            arg = arg.operand()?;
        }
        return (arg.kind != ExpressionKind::Query).then_some(0);
    }
    matches(&[
        "insert",
        "update",
        "delete",
        "upsert",
        "undelete",
        "merge",
        "convertLead",
        "emptyRecycleBin",
        "insertAsync",
        "updateAsync",
        "deleteAsync",
        "insertImmediate",
        "updateImmediate",
        "deleteImmediate",
    ])
    .then_some(1)
}

fn loop_range(n: Node) -> Option<Range<usize>> {
    let start = match n.kind() {
        "enhanced_for_statement" => n.child_by_field_name("body")?.start_byte(),
        "for_statement" => ["condition", "update", "body"]
            .into_iter()
            .find_map(|field| n.child_by_field_name(field))?
            .start_byte(),
        "while_statement" | "do_statement" => n.start_byte(),
        _ => return None,
    };
    Some(start..n.end_byte())
}

fn check_doc(decl: Declaration, mut emit: impl FnMut(Range<usize>, usize, String)) {
    if matches!(
        decl.kind,
        DeclarationKind::Variable
            | DeclarationKind::Annotation
            | DeclarationKind::Parameter
            | DeclarationKind::Local
    ) {
        return;
    }
    let Some(doc) = decl.doc() else { return };
    for tag in doc.inline {
        if !tag.closed || tag.kind == InlineKind::Link && tag.link().is_none() {
            emit(tag.range, 4, format!("Malformed inline @{} tag.", tag.name));
        }
    }
    let callable = matches!(
        decl.kind,
        DeclarationKind::Constructor | DeclarationKind::Method
    );
    let mut ordered = None;
    let mut fallback = None;
    let mut next = 0;
    let mut returned = false;
    for tag in doc.tags {
        match tag.kind {
            BlockKind::Param | BlockKind::Throws if !callable => {
                emit(
                    tag.range,
                    4,
                    format!("@{} requires a method or constructor.", tag.name),
                );
            }
            BlockKind::Param => {
                let (Some(name), Some(range)) = (tag.subject, tag.subject_range) else {
                    emit(tag.range, 4, "Expected a parameter name.".into());
                    continue;
                };
                // In-order tags need only the next declaration, even for partial docs.
                if fallback.is_none()
                    && let Some(param) = ordered.get_or_insert_with(|| decl.parameters()).next()
                    && param
                        .name()
                        .is_some_and(|p| p.text().eq_ignore_ascii_case(name))
                {
                    next += 1;
                    continue;
                }
                // After a mismatch, keep the matched prefix marked for duplicate checks.
                let params = fallback.get_or_insert_with(|| {
                    decl.parameters()
                        .enumerate()
                        .filter_map(|(i, p)| Some((p.name()?.text(), i < next)))
                        .collect::<Vec<_>>()
                });
                let matches = |(p, _): &(&str, bool)| p.eq_ignore_ascii_case(name);
                let Some(index) = params
                    .get(next)
                    .is_some_and(matches)
                    .then_some(next)
                    .or_else(|| params.iter().position(matches))
                else {
                    emit(
                        range,
                        3,
                        format!("No parameter named '{name}' is declared here."),
                    );
                    continue;
                };
                if params[index].1 {
                    emit(range, 4, format!("Duplicate documentation for '{name}'."))
                } else if index < next {
                    emit(range, 4, "Document parameters in declaration order.".into())
                }
                params[index].1 = true;
                // An earlier or repeated tag cannot rewind the declaration order.
                next = next.max(index + 1);
            }
            BlockKind::Return => {
                if decl.kind != DeclarationKind::Method
                    || decl
                        .ty()
                        .is_some_and(|ty| ty.text().eq_ignore_ascii_case("void"))
                {
                    emit(tag.range, 4, "This declaration returns no value.".into());
                } else if returned {
                    emit(tag.range, 4, "Duplicate @return tag.".into())
                }
                returned = true;
            }
            BlockKind::See if tag.subject.is_none() => {
                emit(tag.range, 4, "Expected a valid @see reference.".into())
            }
            BlockKind::Throws | BlockKind::Group if tag.subject.is_none() => {
                emit(tag.range, 4, format!("Missing name after @{}.", tag.name))
            }
            _ => {}
        }
    }
}
