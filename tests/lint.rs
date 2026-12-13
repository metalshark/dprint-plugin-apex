use biome_plugin_sdk::{
    AnalysisInput, LintHandler,
    types::{Analysis, AnalysisCategory, ByteRange, LintRequest},
};
use dprint_core::plugins::NullCancellationToken;
use dprint_plugin_apex::{Apex, Configuration};
use std::path::Path;

fn lint(src: &str, req: &LintRequest) -> Analysis {
    lint_file("test.apex", src, req)
}

fn lint_file(path: &str, src: &str, req: &LintRequest) -> Analysis {
    Apex.lint(
        req,
        AnalysisInput {
            path: Path::new(path),
            text: src,
            config: &Configuration::default(),
            token: &NullCancellationToken,
        },
    )
    .unwrap()
}
#[test]
fn loop_scope_and_comments() {
    let src = "for(Account a:[select Id from Account]){update a;Database.query('SELECT Id FROM User');System.debug(a);} // System.debug('fake');";
    let result = lint(src, &LintRequest::default());
    assert!(!result.has_errors);
    let categories: Vec<_> = result
        .diagnostics
        .iter()
        .map(|d| d.category.as_deref().unwrap())
        .collect();
    assert_eq!(
        categories,
        [
            "lint/performance/noDmlInLoop",
            "lint/performance/noQueryInLoop",
            "lint/suspicious/noDebug"
        ]
    );
}
#[test]
fn doc_param_ranges() {
    let src = "class A{/** é\n * @param first Good\n * @param second Unknown\n */void run(String first){}}";
    let result = lint(src, &LintRequest::default());
    assert_eq!(result.diagnostics.len(), 1);
    let range = result.diagnostics[0].range.unwrap();
    assert_eq!(&src[range.start() as usize..range.end() as usize], "second");
}
#[test]
fn cursor_selects_either_edge_of_a_diagnostic() {
    let src = "// é\nSystem.debug(1);\n";
    let req = LintRequest::new(1);
    let full = lint(src, &req);
    assert_eq!(full.diagnostics.len(), 1);
    let span = full.diagnostics[0].range.unwrap();
    for point in [span.start(), span.end()] {
        let cursor = req
            .clone()
            .with_ranges(vec![ByteRange::new(point, point).unwrap()]);
        assert_eq!(lint(src, &cursor), full);
        let skipped = cursor.with_skip(vec!["suspicious/noDebug".into()]);
        assert!(lint(src, &skipped).diagnostics.is_empty());
    }
    let adjacent = req.with_ranges(vec![ByteRange::new(0, span.start()).unwrap()]);
    assert!(lint(src, &adjacent).diagnostics.is_empty());
}

#[test]
fn filtering() {
    let src = "System.debug(1);System.debug(2);";
    let mut req = LintRequest::new(1);
    req.only = vec!["suspicious/noDebug".into()];
    req.ranges = vec![ByteRange::new(20, 21).unwrap()];
    assert_eq!(lint(src, &req).diagnostics.len(), 1);
    req.skip = vec!["suspicious".into()];
    assert!(lint(src, &req).diagnostics.is_empty());
    req.categories = vec![AnalysisCategory::Lint];
    req.max_diagnostics = Some(0);
    let result = lint("class X{", &req);
    assert!(result.has_errors && result.diagnostics.is_empty());
}

#[test]
fn doc_validation_and_semantic_warnings() {
    for (src, count) in [
        (
            "class X{/** @param y second\n * @param x first\n * @param X duplicate\n * @return nothing */ void f(String x, String y){}}",
            3,
        ),
        (
            "class X{/** {@link } */ X(){} /** Unclosed {@link C */ Integer f(){return 1;}}",
            2,
        ),
        ("class X{/** @param */ X(String p){}}", 1),
        (
            "class X{/** @param B second\n * @param c third\n * @param a first\n * @param b duplicate */ X(String a, String b, String c){}}",
            2,
        ),
        (
            "class X{/** {@literal\n * @param fake\n * } */ void f(){}}",
            0,
        ),
    ] {
        let result = lint(src, &LintRequest::default());
        assert_eq!(result.diagnostics.len(), count, "{src}");
        assert!(
            result
                .diagnostics
                .iter()
                .all(|d| d.category.as_deref() == Some("lint/correctness/noInvalidApexDoc"))
        );
    }
    let valid =
        "Object x=[FIND 'bike' RETURNING Product2(Id) WITH PricebookId = '01s000000000001'];";
    assert!(lint(valid, &LintRequest::default()).diagnostics.is_empty());
    for src in [
        "trigger Bad on Account(before undelete) {}",
        "Object x=[FIND 'Ada' RETURNING User(Id) WITH NETWORK = null];",
        "Object x=[FIND 'bike' RETURNING Product2(Id) WITH PricebookId = null];",
        "Object x=[FIND 'bike' RETURNING Product2(Id) WITH PricebookId IN ('x','y')];",
    ] {
        let result = lint(src, &LintRequest::default());
        assert!(!result.has_errors);
        assert_eq!(
            result.diagnostics[0].category.as_deref(),
            Some("lint/correctness/noUnsupportedSyntax")
        );
    }
}

#[test]
fn broken_doc_link_does_not_hide_parameter_errors() {
    let src = "class C {/** é {@link unfinished\n * @param missing name */ void f(){} }";
    let result = lint(src, &LintRequest::default());
    let spans: Vec<_> = result
        .diagnostics
        .iter()
        .map(|d| {
            let r = d.range.unwrap();
            &src[r.start() as usize..r.end() as usize]
        })
        .collect();
    assert_eq!(spans, ["{@link unfinished", "missing"]);
}

#[test]
fn only_repeated_loop_parts_are_reported() {
    let src = "for(i=0,j=Database.countQuery(q);i<Database.countQuery(q);i++){for(Account a:[SELECT Id FROM Account]){update a;}} Database.query(q);";
    let result = lint(src, &LintRequest::default());
    assert!(!result.has_errors);
    let starts: Vec<_> = result
        .diagnostics
        .iter()
        .map(|d| d.range.unwrap().start() as usize)
        .collect();
    assert_eq!(
        starts,
        [
            src.rfind("Database.countQuery").unwrap(),
            src.find("[SELECT").unwrap(),
            src.find("update a").unwrap()
        ]
    );
}

#[test]
fn reserved_name_diagnostic_targets_only_the_declaration() {
    let src = "// é\nInteger UpDaTe; account.update();";
    let result = lint(src, &LintRequest::default());
    assert!(result.has_errors);
    assert_eq!(result.diagnostics.len(), 1);
    let range = result.diagnostics[0].range.unwrap();
    assert_eq!(&src[range.start() as usize..range.end() as usize], "UpDaTe");
    assert!(!lint("account.update();", &LintRequest::default()).has_errors);
}

#[test]
fn repeated_dynamic_queries_and_database_writes() {
    let src = "for (Account a : Database.query(q)) {
        System /* scope */ .Database.getQueryLocator(q);
        Database.getCursorWithBinds(q, bindings, mode);
        Database.getPaginationCursor(q);
        Search.find(q);
        SYSTEM.Search.QuErY(q);
        Database.insertImmediate(a);
        System.Database.updateAsync(a, callback);
        Database.convertLead(lead);
        Database.emptyRecycleBin(ids);
        my.Database.query(q);
        service.Search.find(q);
        Database.getAsyncSaveResult(token);
    } Search.query(q);";
    for (rule, expected) in [
        (
            "noQueryInLoop",
            &[
                "System /* scope */ .Database.getQueryLocator(q)",
                "Database.getCursorWithBinds(q, bindings, mode)",
                "Database.getPaginationCursor(q)",
                "Search.find(q)",
                "SYSTEM.Search.QuErY(q)",
            ][..],
        ),
        (
            "noDmlInLoop",
            &[
                "Database.insertImmediate(a)",
                "System.Database.updateAsync(a, callback)",
                "Database.convertLead(lead)",
                "Database.emptyRecycleBin(ids)",
            ][..],
        ),
    ] {
        let mut req = LintRequest::new(1);
        req.only = vec![format!("performance/{rule}")];
        let result = lint(src, &req);
        assert!(!result.has_errors);
        let spans: Vec<_> = result
            .diagnostics
            .iter()
            .map(|d| {
                let r = d.range.unwrap();
                &src[r.start() as usize..r.end() as usize]
            })
            .collect();
        assert_eq!(spans, expected);
    }
}

#[test]
fn query_locator_does_not_double_report_inline_queries() {
    let src = "while (ok) { Database.getQueryLocator(([SELECT Id FROM Account])); }";
    let result = lint(src, &LintRequest::default());
    assert!(!result.has_errors);
    assert_eq!(result.diagnostics.len(), 1);
    let r = result.diagnostics[0].range.unwrap();
    assert_eq!(
        &src[r.start() as usize..r.end() as usize],
        "[SELECT Id FROM Account]"
    );
}

#[test]
fn selections_include_missing_tokens_at_their_edges() {
    for (src, suffix) in [
        ("// é\nclass A { Integer i;", ""),
        ("class A { Integer i }", " }"),
    ] {
        let point = src.strip_suffix(suffix).unwrap().len() as u32;
        let req = LintRequest::new(1);
        let full = lint(src, &req);
        assert_eq!(full.diagnostics.len(), 1);
        assert_eq!(full.diagnostics[0].range, ByteRange::new(point, point));
        let selected = |start, end| {
            lint(
                src,
                &req.clone()
                    .with_ranges(vec![ByteRange::new(start, end).unwrap()]),
            )
        };
        assert_eq!(selected(0, point), full);
        assert_eq!(selected(point, src.len() as u32), full);
        assert!(selected(0, point - 1).diagnostics.is_empty());
    }
}

#[test]
fn apexdoc_callable_tags_require_the_right_declaration() {
    let src = "/** @param key Key */ class Example {
        /** @return Value */ String value { get; set; }
        /** @throws MyException Error */ Integer total;
        /** @throws MyException Error */ Example() {}
        /** @return Value */ String read() {return value;}
    }";
    let result = lint(src, &LintRequest::default());
    assert!(!result.has_errors);
    let tags: Vec<_> = result
        .diagnostics
        .iter()
        .map(|d| {
            assert_eq!(
                d.category.as_deref(),
                Some("lint/correctness/noInvalidApexDoc")
            );
            let range = d.range.unwrap();
            &src[range.start() as usize..range.end() as usize]
        })
        .collect();
    assert_eq!(
        tags,
        [
            "@param key Key",
            "@return Value",
            "@throws MyException Error"
        ]
    );
}

#[test]
fn repeated_or_earlier_params_do_not_reset_declaration_order() {
    for (tags, first) in [
        ("@param c C\n * @param a A", "a"),
        ("@param a A\n * @param c C\n * @param A Again", "A"),
    ] {
        let src = format!(
            "class X {{/** {tags}\n * @param b B\n * @param d D */ void f(String a, String b, String c, String d) {{}}}}"
        );
        let result = lint(&src, &LintRequest::default());
        let subjects: Vec<_> = result
            .diagnostics
            .iter()
            .map(|d| {
                let r = d.range.unwrap();
                &src[r.start() as usize..r.end() as usize]
            })
            .collect();
        assert_eq!(subjects, [first, "b"]);
    }
}

#[test]
fn apexdoc_overload_delimiters_match_for_links_and_see_tags() {
    let src = r#"/** {@link C#run(Map<String, List<Id>>, Integer) Run}
 * {@link C#run(String>}
 * @see C#run(Map<String, Id)>
 * @see C#run(Map<String, Id>, Integer)
 * @see Api#run(String,
 * Integer) More
 * @see "Alternate
 * title"
 * @see "Alternate title"
 * @see <a href="https://example.org">More</a>
 */ class C {}"#;
    let result = lint(src, &LintRequest::default());
    let spans: Vec<_> = result
        .diagnostics
        .iter()
        .map(|d| {
            let r = d.range.unwrap();
            &src[r.start() as usize..r.end() as usize]
        })
        .collect();
    assert_eq!(
        spans,
        ["{@link C#run(String>}", "@see C#run(Map<String, Id)>"]
    );
}

#[test]
fn sosl_metadata_warns_only_on_unrecognized_plain_values() {
    let req = LintRequest::default();
    for value in ["'LaBeLs'", r"'\u004cABELS'", "'FIELDS'", "''"] {
        let src = format!(
            "return [find 'é' returning Contact(Name) with metadata = /* label */ {value}];"
        );
        let result = lint(&src, &req);
        assert!(!result.has_errors);
        if matches!(value, "'FIELDS'" | "''") {
            assert_eq!(result.diagnostics.len(), 1);
            let span = result.diagnostics[0].range.unwrap();
            assert_eq!(&src[span.start() as usize..span.end() as usize], value);
        } else {
            assert!(result.diagnostics.is_empty(), "{src}");
        }
    }
}

#[test]
fn query_paging_warnings_cover_only_out_of_range_literals() {
    for value in ["-1", "-0", "0", "002000", "2001", ":pages[0]"] {
        for query in [
            format!("find :term returning Contact(Id offset /* skip */ {value})"),
            format!("find :term returning Contact(Id limit {value}),Account(Id) limit 10"),
            format!("find :term returning Contact(Id limit 10) limit /* cap */ {value}"),
            format!("select Id from Contact limit 3000 offset {value}"),
        ] {
            let src = format!("return [{query}];");
            let result = lint(&src, &LintRequest::default());
            assert!(!result.has_errors, "{src}");
            assert_eq!(
                result.diagnostics.len(),
                usize::from(matches!(value, "-1" | "2001")),
                "{src}"
            );
            if let Some(d) = result.diagnostics.first() {
                let span = d.range.unwrap();
                assert_eq!(&src[span.start() as usize..span.end() as usize], value);
            }
        }
    }
}

#[test]
fn category_searches_check_the_article_filter_in_its_own_scope() {
    for (objects, warning) in [
        ("", true),
        (" returning KnowledgeArticleVersion(Id)", true),
        (" returning FAQ__kav(Id where Title=:PublishStatus)", true),
        (
            " returning FAQ__kav(Id where Title=:f([select Id from Knowledge__kav where PublishStatus='Online']))",
            true,
        ),
        (
            " returning Knowledge__KAV(Id where Language='en_US' and (publishStatus=:state))",
            false,
        ),
        (" returning Question(Id)", false),
    ] {
        let src =
            format!("return [find :term{objects} with data /* note */ category Geo__c at US__c];");
        let result = lint(&src, &LintRequest::default());
        assert!(!result.has_errors, "{src}");
        assert_eq!(result.diagnostics.len(), usize::from(warning), "{src}");
    }
}

#[test]
fn category_warnings_point_to_the_repeated_or_excess_group() {
    for base in [
        "find :term returning Question(Id)",
        "select Id from Question",
    ] {
        for (tail, expected) in [
            ("", None),
            (" and /* group */ gEO__c below UK__c", Some("gEO__c")),
            (
                " and Topic at FAQ and Team at Sales and Region at West",
                Some("Region"),
            ),
        ] {
            let src = format!("return [{base} with data category Geo__c at (US,UK,CA,FR){tail}];");
            let result = lint(&src, &LintRequest::default());
            assert!(!result.has_errors, "{src}");
            assert_eq!(
                result.diagnostics.len(),
                usize::from(expected.is_some()),
                "{src}"
            );
            if let Some(group) = expected {
                let span = result.diagnostics[0].range.unwrap();
                assert_eq!(&src[span.start() as usize..span.end() as usize], group);
            }
        }
    }
}

#[test]
fn highlight_advisory_is_specific_to_embedded_searches() {
    let req = LintRequest::default();
    let query =
        "FIND 'é' RETURNING Contact(Name) WITH /* api */ highlight WITH SPELL_CORRECTION=false";
    assert!(lint_file("query.sosl", query, &req).diagnostics.is_empty());
    let src = format!("return [{query}];");
    let result = lint(&src, &req);
    assert!(!result.has_errors);
    assert_eq!(result.diagnostics.len(), 1);
    let span = result.diagnostics[0].range.unwrap();
    assert_eq!(
        &src[span.start() as usize..span.end() as usize],
        "highlight"
    );
    let skipped = req.with_skip(vec!["correctness/noUnsupportedSyntax".into()]);
    assert!(lint(&src, &skipped).diagnostics.is_empty());
}

#[test]
fn apex_searches_require_their_own_returning_clause() {
    let req = LintRequest::default();
    let query = "find :term in name fields limit 5";
    assert!(lint_file("query.sosl", query, &req).diagnostics.is_empty());
    let src = format!("Object a=[{query}]; Object b=[find :term returning Contact];");
    let result = lint(&src, &req);
    assert!(!result.has_errors);
    assert_eq!(result.diagnostics.len(), 1);
    let span = result.diagnostics[0].range.unwrap();
    assert_eq!(
        &src[span.start() as usize..span.end() as usize],
        "find :term"
    );
}

#[test]
fn static_modifiers_are_unsupported_only_inside_trigger_bodies() {
    let src = "trigger T on Account(after undelete) {
        static /* shared */ final Integer n = 1;
        public STATIC void f() {}
        String label = 'static'; // static
        Helper.process();
    }";
    let result = lint_file("T.trigger", src, &LintRequest::default());
    assert!(!result.has_errors);
    let modifiers: Vec<_> = result
        .diagnostics
        .iter()
        .map(|diagnostic| {
            assert_eq!(
                diagnostic.category.as_deref(),
                Some("lint/correctness/noUnsupportedSyntax")
            );
            let range = diagnostic.range.unwrap();
            &src[range.start() as usize..range.end() as usize]
        })
        .collect();
    assert_eq!(modifiers, ["static", "STATIC"]);
    let script = "trigger T on Account(before insert) {} class Helper { static void process() {} }";
    let result = lint(script, &LintRequest::default());
    assert!(!result.has_errors && result.diagnostics.is_empty());
}

#[test]
fn method_parameter_limit_ignores_comments_and_generic_commas() {
    for count in [31, 32, 33, 40] {
        let params = (1..=count)
            .map(|i| format!("Map<Id,String> p{i}"))
            .collect::<Vec<_>>()
            .join(", /* next */ ");
        for src in [
            format!("class C {{ C({params}) {{}} static void f({params}) {{}} }}"),
            format!("interface I {{ void f({params}); }}"),
        ] {
            let result = lint_file("C.cls", &src, &LintRequest::default());
            assert!(!result.has_errors);
            assert_eq!(result.diagnostics.len(), usize::from(count > 32));
            if let Some(d) = result.diagnostics.first() {
                assert_eq!(
                    d.category.as_deref(),
                    Some("lint/correctness/noUnsupportedSyntax")
                );
                let range = d.range.unwrap();
                assert_eq!(
                    &src[range.start() as usize..range.end() as usize],
                    "Map<Id,String> p33"
                );
            }
        }
    }
}

#[test]
fn apexdoc_parameter_mismatch_preserves_the_matched_prefix() {
    let src = "class C { /**
     * @param first One
     * @param missing Unknown
     * @param second Two
     * @param FIRST Repeated
     * @param third Three
     * @param second Repeated
     */ void f(String first, String second, String third) {} }";
    let result = lint(src, &LintRequest::default());
    let diagnostics: Vec<_> = result
        .diagnostics
        .iter()
        .map(|d| {
            let range = d.range.unwrap();
            (
                &src[range.start() as usize..range.end() as usize],
                d.category.as_deref().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        diagnostics,
        [
            ("missing", "lint/correctness/noUnknownApexDocParam"),
            ("FIRST", "lint/correctness/noInvalidApexDoc"),
            ("second", "lint/correctness/noInvalidApexDoc"),
        ]
    );
}
