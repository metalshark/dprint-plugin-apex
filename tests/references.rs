//! Original syntax probes grouped by the reference sections in docs/references.md.
//! Tests exercise the formatter, without requiring an org or network connection.
use dprint_plugin_apex::{Configuration, format_text};

fn stable(ext: &str, cases: &[(&str, &str)]) {
    let config = Configuration::default();
    for &(source, expected) in cases {
        let formatted =
            format_text(source, ext, &config).unwrap_or_else(|e| panic!("{source}: {e}"));
        assert!(
            formatted.contains(expected),
            "Expected {expected:?} in {formatted}"
        );
        assert_eq!(format_text(&formatted, ext, &config).unwrap(), formatted);
    }
}

#[test]
fn apex_query_contexts_and_literals() {
    stable(
        "apex",
        &[
            (
                "List<Account> accounts=[select Id from Account where Id in :ids with user_mode];",
                "WHERE Id IN :ids\n  WITH USER_MODE",
            ),
            (
                "Object found=[find :term in name fields returning Account(Id)];",
                "FIND :term",
            ),
            (
                "Database.query('select Name from Account');",
                "'select Name from Account'",
            ),
            (
                "insert as user records; update as system records;",
                "insert as user records;\nupdate as system records;",
            ),
            (
                "String message = '''\nHello  there\nworld\n''';",
                "'''\nHello  there\nworld\n'''",
            ),
            (
                "switch on value { when 1,2 { n++; } when else { n--; } }",
                "when 1, 2 {",
            ),
        ],
    );
}

#[test]
fn soql_clauses() {
    stable(
        "soql",
        &[
            (
                "select typeof What when Account then Name else Name end from Event",
                "TYPEOF What WHEN Account THEN Name ELSE Name END",
            ),
            (
                "select Industry, count(Id) total from Account group by rollup(Industry) having count(Id)>1 order by Industry nulls last",
                "HAVING COUNT(Id) > 1",
            ),
            (
                "select fields(standard) from Account limit 10",
                "FIELDS(STANDARD)",
            ),
            (
                "select Id from Account where Id in (select AccountId from Contact where Email != null)",
                "IN (SELECT AccountId FROM Contact WHERE Email != NULL)",
            ),
            (
                "select Id from Account where CreatedDate=last_n_days:7 for update",
                "LAST_N_DAYS:7\nFOR UPDATE",
            ),
            (
                "select distance(Location__c,geolocation(37,-122),'mi') from Store__c",
                "GEOLOCATION(37, -122)",
            ),
        ],
    );
}

#[test]
fn sosl_search_groups_and_results() {
    stable(
        "sosl",
        &[
            (
                "find {Ada* OR Alex} in name fields returning Contact(Id, Name where Email != null order by Name limit 5), Lead(Id)",
                "FIND {Ada* OR Alex}\nIN NAME FIELDS",
            ),
            (
                "find {bike} returning Product2(Id) with PricebookId = '01s000000000001'",
                "WITH PRICEBOOKID = '01s000000000001'",
            ),
            (
                "find {test} returning Account(Id) with highlight",
                "WITH HIGHLIGHT",
            ),
            (
                "find {abc} in all fields returning Account(Id) with snippet(target_length=50)",
                "TARGET_LENGTH = 50",
            ),
        ],
    );
}

#[test]
fn set_options_in_queries_and_apex() {
    stable(
        "soql",
        &[
            (
                "select Id from Sample__dll set options(dataspace='default')",
                "FROM Sample__dll\nSET OPTIONS (dataspace = 'default')",
            ),
            (
                "select Id from Sample__dll where Name != '' limit 20 offset 5 SeT OpTiOnS(DATASPACE='North, East',honoremptystrings=true) for update",
                "OFFSET 5\nSET OPTIONS (dataspace = 'North, East', honorEmptyStrings = TRUE)\nFOR UPDATE",
            ),
            (
                "select Id from Account set options(explicitnamespace=:namespaceFlag)",
                "SET OPTIONS (explicitNamespace = :namespaceFlag)",
            ),
            (
                "// query\nselect Id from Sample__dll set options(dataspace='My Org', // inline\nhonorEmptyStrings=false)",
                "SET OPTIONS (\n  dataspace = 'My Org', // inline\n  honorEmptyStrings = FALSE\n)",
            ),
        ],
    );
    stable(
        "apex",
        &[
            (
                "list<Demo__dll> rows=[select Id from Demo__dll set options(dataspace=:settings.space, honorEmptyStrings=:options.get('Preserve'))];",
                "  SET OPTIONS (dataspace = :settings.space, honorEmptyStrings = :options.get('Preserve'))\n];",
            ),
            (
                "Object data=[select Id from Demo__dll set options(dataspace='MiXeD',honorEmptyStrings=false)];",
                "SET OPTIONS (dataspace = 'MiXeD', honorEmptyStrings = FALSE)",
            ),
            (
                "String q='SELECT Id FROM Account SET OPTIONS (explicitNamespace=:ns)';",
                "'SELECT Id FROM Account SET OPTIONS (explicitNamespace=:ns)'",
            ),
        ],
    );
}

#[test]
fn query_option_nodes_have_real_source_ranges() {
    let source = "SELECT Id FROM Demo__dll SET OPTIONS (dataspace = 'é', honorEmptyStrings = true)";
    let tree = dprint_plugin_apex::parse(source, "soql").unwrap();
    let body = tree.root_node().named_child(0).unwrap();
    let clause = body.child_by_field_name("set_options_clause").unwrap();
    let list = clause.named_child(0).unwrap();
    assert_eq!(list.named_child_count(), 2);
    let second = list.named_child(1).unwrap();
    assert_eq!(second.kind(), "query_option");
    assert_eq!(
        &source[second.child_by_field_name("name").unwrap().byte_range()],
        "honorEmptyStrings"
    );
    assert_eq!(
        &source[second.child_by_field_name("value").unwrap().byte_range()],
        "true"
    );
}

#[test]
fn malformed_options_are_syntax_errors() {
    for tail in [
        "",
        "()",
        "(dataspace)",
        "(= 'x')",
        "(dataspace=)",
        "(dataspace='x',)",
        "(dataspace='x' honorEmptyStrings=true)",
        "(dataspace='x') LIMIT 1",
        "(dataspace='x') SET OPTIONS (honorEmptyStrings=true)",
    ] {
        let query = format!("SELECT Id FROM Sample__dll SET OPTIONS {tail}");
        for (ext, src) in [("apex", format!("Object r=[{query}];")), ("soql", query)] {
            assert!(
                format_text(&src, ext, &Configuration::default()).is_err(),
                "{src}"
            );
        }
    }
}

#[test]
fn relationship_aliases_and_filters() {
    stable(
        "soql",
        &[
            (
                "select Id,(select Id from Contacts limit 5 offset 5) children from Account",
                "(SELECT Id FROM Contacts LIMIT 5 OFFSET 5) children",
            ),
            (
                "select Id from Account where CreatedDate>2026-01-02T00:00:00+0200 and A__c-B__c>2",
                "CreatedDate > 2026-01-02T00:00:00+0200 AND A__c - B__c > 2",
            ),
            (
                "select Id from Account using lookup OwnerId bind Name='Ada',IsActive=true",
                "USING LOOKUP OwnerId BIND Name = 'Ada', IsActive = TRUE",
            ),
            (
                "select Id from Account with security_enforced with extra_flag",
                "WITH SECURITY_ENFORCED\nWITH EXTRA_FLAG",
            ),
        ],
    );
    stable(
        "apex",
        &[
            (
                "Object o=[select Id,(select Name from Contacts) children from Account];",
                "(SELECT Name FROM Contacts) children",
            ),
            (
                "Object o=[find 'Ada' returning Contact(Id using lookup AccountId bind Name='Example')];",
                "USING LOOKUP AccountId BIND Name = 'Example'",
            ),
        ],
    );
    stable(
        "sosl",
        &[
            (
                "find {Ada} returning Account(Id using listview(id=recent))",
                "USING LISTVIEW(ID = recent)",
            ),
            (
                "find {Ada} returning Account(Id using listview=Recent)",
                "USING LISTVIEW = Recent",
            ),
        ],
    );
}

#[test]
fn unsupported_forms_are_parseable_for_lint() {
    for (ext, src) in [
        ("trigger", "trigger Bad on Account(before undelete) {}"),
        (
            "sosl",
            "FIND {bike} RETURNING Product2(Id) WITH PricebookId IN ('x','y')",
        ),
    ] {
        assert!(format_text(src, ext, &Configuration::default()).is_ok());
    }
}

#[test]
fn generic_declarations_and_qualified_stubs() {
    let src = "list<account> a=new list<account>();";
    let tree = dprint_plugin_apex::parse(src, "apex").unwrap();
    assert_eq!(
        tree.root_node().named_child(0).unwrap().kind(),
        "local_variable_declaration"
    );
    stable(
        "apex",
        &[
            (src, "List<Account> a = new List<Account>();"),
            ("Boolean ok=x<y&&y>z;", "x < y && y > z"),
        ],
    );
    stable(
        "cls",
        &[(
            "global class Outer.Inner{global Outer.Inner(){}}",
            "global class Outer.Inner {\n  global Outer.Inner() {}",
        )],
    );
}

#[test]
fn long_binary_chains_do_not_consume_the_nesting_budget() {
    let source = format!("String s={} 'end';", "'a'+".repeat(600));
    let output = format_text(&source, "apex", &Configuration::default()).unwrap();
    assert_eq!(output.matches("'a' + ").count(), 600);
    assert_eq!(
        output,
        format_text(&output, "apex", &Configuration::default()).unwrap()
    );
    let nested = format!("Integer i={}1{};", "(".repeat(200), ")".repeat(200));
    assert!(
        format_text(&nested, "apex", &Configuration::default())
            .unwrap_err()
            .contains("nesting")
    );
}

#[test]
fn missing_option_value_diagnostic() {
    let message = format_text(
        "SELECT Id FROM Sample__dll SET OPTIONS (dataspace=)",
        "soql",
        &Configuration::default(),
    )
    .unwrap_err();
    assert!(
        message.contains("Expected a value after '=' in SET OPTIONS"),
        "{message}"
    );
}

// Recorded Jorje 68.0 results, with explicit extensions for qualified stubs,
// Data 360 option lists and API-style SOSL braces. No JVM needed.
#[test]
fn jorje_probes() {
    for line in include_str!("../scripts/jorje/cases.tsv")
        .lines()
        .filter(|s| !s.starts_with('#'))
    {
        let mut parts = line.splitn(3, '\t');
        let label = parts.next().unwrap();
        let ext = parts.next().unwrap();
        let src = parts.next().unwrap();
        let rejected = matches!(
            label,
            "single-statement-class"
                | "multi-class"
                | "bare-method"
                | "annotation-constant"
                | "annotation-integer"
                | "remainder"
                | "empty-statement"
                | "do-single"
                | "array-literal"
                | "options-malformed"
                | "sosl-outer-offset"
        );
        let cfg = Configuration::default();
        let out = format_text(src, ext, &cfg);
        assert_eq!(out.is_err(), rejected, "{label} {out:?}");
        if let Ok(out) = out {
            assert_eq!(format_text(&out, ext, &cfg).unwrap(), out, "{label}")
        }
    }
}

#[test]
fn rejects_incomplete_query_extensions() {
    for tail in [
        "SET OPTIONS :",
        "SET OPTIONS :opts(",
        "WHERE Start__c = 25:00:00Z",
        "WHERE FORMULA() = true",
        "WITH Feature(enabled=)",
        "USING LOOKUP OwnerId BIND Name='A' BIND Id='B'",
    ] {
        let src = format!("SELECT Id FROM Account {tail}");
        assert!(
            format_text(&src, "soql", &Configuration::default()).is_err(),
            "{src}"
        );
    }
}

#[test]
fn standalone_queries_respect_extension_even_after_comments() {
    for (ext, src, expected) in [
        ("SOQL", "// search\nFIND {Ada}", "Expected a SELECT"),
        (
            "sosl",
            "/* note */ SELECT Id FROM Account",
            "Expected a FIND",
        ),
    ] {
        assert!(
            format_text(src, ext, &Configuration::default())
                .unwrap_err()
                .contains(expected)
        );
    }
}

#[test]
fn contextual_names_and_compound_comments() {
    stable(
        "cls",
        &[(
            "public WITH /*keep*/ SHARING class Demo{void run(){a.update();a.this();a.select();}}",
            "public with /*keep*/ sharing class Demo",
        )],
    );
    stable(
        "trigger",
        &[(
            "trigger T on Account(before /*event*/ insert){}",
            "before /*event*/ insert",
        )],
    );
    stable("apex", &[("Find f=new Find();find();", "find();")]);
    stable(
        "soql",
        &[
            (
                "select fields,typeof,distance from Account where formula=1 and distance=2",
                "SELECT fields, typeof, distance",
            ),
            (
                "select Id from Account where Id not /*n*/ in :ids group /*g*/ by Id order /*o*/ by Id nulls /*l*/ last all /*a*/ rows",
                "ORDER /*o*/ BY Id NULLS /*l*/ LAST\nALL /*a*/ ROWS",
            ),
            (
                "select Id from Account for /*lock*/ update",
                "FOR /*lock*/ UPDATE",
            ),
            ("select A.select from A", "SELECT A.select"),
        ],
    );
}

#[test]
fn extended_query_syntax() {
    stable(
        "soql",
        &[
            (
                "select fields(custom) fields from Account using scope mine,Contact c with UserId=:current.getId()",
                "FIELDS(CUSTOM) fields",
            ),
            (
                "select Id from A where T=12:34:56.000+01:00 and U=12:34:56-0500",
                "12:34:56.000+01:00 AND U = 12:34:56-0500",
            ),
            (
                "select Id from A where N=.5 and X=+5 and D=2024-01-01T00:00:00.1234Z",
                "N = .5 AND X = +5",
            ),
            (
                "select Id from A where Name like 'a\\%' and Id in :myMap.keySet() limit :limits.getMax() set options :builder.build()",
                "LIMIT :limits.getMax()\nSET OPTIONS :builder.build()",
            ),
            (
                "select Id from A using Foo(x=y) with Foo.Bar='x'",
                "WITH Foo.Bar = 'x'",
            ),
        ],
    );
    stable(
        "sosl",
        &[
            (
                "find 'Ada' in email fields returning ns.Account(Id) with PricebookId=null",
                "RETURNING ns.Account(Id)",
            ),
            (
                "find :terms[0] with Foo in ('x','y') using Foo search",
                "FIND :terms[0]",
            ),
        ],
    );
}

#[test]
fn reject_invalid_contexts() {
    for (ext, sources) in [
        (
            "cls",
            &[
                "class A{Integer SeLeCt;}",
                "class A{void update(){}}",
                "class A{String a{get;get;}}",
                "@A.B class A{}",
                "@Foo(false) class A{}",
                "class A{<T> T f(){}}",
            ][..],
        ),
        (
            "apex",
            &[
                "return a == b instanceof C;",
                "return a instanceof C == b;",
                "return [FIND {Ada}];",
                "return 1_000;",
                "return 1e3;",
                "return 5D;",
                "return 1f;",
                r"return '\u0XYZ';",
                r"return 'a\%b';",
                r"return 'a\_b';",
                "return 'a\nb';",
            ],
        ),
        (
            "soql",
            &[
                "select count from A",
                "select Id from where",
                "select Id from A where X=1L",
                "select foo() from A",
                "select foo(Id,Name) from A",
                "select max(avg(sum(N))) from A",
                "select typeof What end from A",
                "select Id from A where T=12:34:56.0Z",
                "select Id from A where X includes :vals",
                "select Id from A where Id in (select Id from B order by Id limit 1)",
                "select (select Id from B all rows) from A",
                "select (select Id from B for update) from A",
                "select (select Id from B set options :opts) from A",
            ],
        ),
        (
            "sosl",
            &[
                "find 'Ada' returning Account(Name n)",
                "find 'Ada' returning A(Id) returning B(Id)",
                "find 'Ada' with Network=:net",
                "find 'Ada' with Foo=3",
            ],
        ),
    ] {
        for src in sources {
            assert!(
                format_text(src, ext, &Configuration::default()).is_err(),
                "{src}"
            );
        }
    }
    stable(
        "apex",
        &[(
            r"String text='\u00e9';Double d=1.2D;Long n=1L;",
            "Double d = 1.2D;",
        )],
    );
}

#[test]
fn system_run_as_has_an_exact_statement_boundary() {
    stable(
        "apex",
        &[
            ("system.RUNAS(u){foo();}", "System.runAs(u) {"),
            ("return System . runAs(u);", "return System .runAs(u);"),
            ("Object x=SYSTEM .RUNAS;", "Object x = SYSTEM .RUNAS;"),
            ("System . runAsUser(u);", "System.runAsUser(u);"),
            ("System.runAs__c(u);", "System.runAs__c(u);"),
            ("other.runAs(u);", "other.runAs(u);"),
        ],
    );
    for invalid in [
        "System.runAs(u);",
        "other.runAs(u){}",
        "System . runAs(u){}",
        "return System.runAs(u);",
    ] {
        assert!(
            format_text(invalid, "apex", &Configuration::default()).is_err(),
            "{invalid}"
        );
    }
}

#[test]
fn contextual_enum_constants_and_apex_space_escape() {
    stable(
        "cls",
        &[("enum E {With, without, inherited, transient}", "With,")],
    );
    stable(
        "apex",
        &[
            (r"String s='a\sb';", r"'a\sb'"),
            ("obj.break();", "obj.break();"),
        ],
    );
    for (ext, source) in [("cls", "enum E { break }"), ("apex", r"String s='a\qb';")] {
        assert!(format_text(source, ext, &Configuration::default()).is_err());
    }
}

#[test]
fn apex_integer_bounds_apply_before_unary_negation() {
    stable(
        "apex",
        &[
            ("return 2147483647;", "2147483647"),
            ("return -2147483647-1;", "-2147483647 - 1"),
            (
                "return -9223372036854775807L-1L;",
                "-9223372036854775807L - 1L",
            ),
            ("return 2147483648l;", "2147483648l"),
            ("return 9223372036854775807L;", "9223372036854775807L"),
            ("return 00000000000000000000001;", "00000000000000000000001"),
            ("return 2147483648.0;", "2147483648.0"),
        ],
    );
    stable(
        "soql",
        &[("select Id from A where X=2147483648", "2147483648")],
    );
    for (ext, src, message) in [
        ("apex", "return 2147483648;", "Integer literal"),
        ("apex", "return -2147483648;", "Integer literal"),
        ("apex", "return 9223372036854775808L;", "Long literal"),
        ("apex", "return -9223372036854775808l;", "Long literal"),
        (
            "soql",
            "select Id from A where X=:2147483648",
            "Integer literal",
        ),
    ] {
        let error = format_text(src, ext, &Configuration::default()).unwrap_err();
        assert!(error.contains(message), "{src}: {error}");
    }
}

fn check_query_literal(value: &str, valid: bool) {
    let query = format!("select Id from A where D={value}");
    let embedded = format!("return [{query}];");
    for (ext, src) in [("soql", &query), ("apex", &embedded)] {
        if valid {
            stable(ext, &[(src, value)]);
        } else {
            assert!(
                format_text(src, ext, &Configuration::default()).is_err(),
                "{src}"
            );
        }
    }
}

#[test]
fn soql_date_and_datetime_years() {
    for suffix in ["", "T00:00:00Z"] {
        for year in [
            "0001", "0099", "0100", "0999", "1000", "4999", "5000", "9999",
        ] {
            check_query_literal(&format!("{year}-01-01{suffix}"), true);
        }
        for year in ["000", "0000", "10000"] {
            check_query_literal(&format!("{year}-01-01{suffix}"), false);
        }
    }
}

#[test]
fn soql_fractional_seconds() {
    for prefix in ["", "2024-01-01T"] {
        for fraction in ["", ".000", ".1234", ".99999"] {
            check_query_literal(&format!("{prefix}12:34:56{fraction}+01:00"), true);
        }
        for fraction in [".", ".1", ".12", ".123456", ".123456789"] {
            check_query_literal(&format!("{prefix}12:34:56{fraction}Z"), false);
        }
    }
}

#[test]
fn soql_time_zone_boundaries() {
    for prefix in ["", "2024-01-01t"] {
        for zone in ["z", "+17:59", "-18:00", "+1800"] {
            check_query_literal(&format!("{prefix}12:34:56{zone}"), true);
        }
        for zone in ["-18:01", "+19:00", "-2400", "+1260"] {
            check_query_literal(&format!("{prefix}12:34:56{zone}"), false);
        }
        for zone in ["+1801", "-2359"] {
            check_query_literal(&format!("{prefix}12:34:56{zone}"), prefix.is_empty());
        }
    }
}

#[test]
fn soql_relative_dates_require_the_documented_count() {
    for value in [
        "TODAY",
        "NEXT_90_DAYS",
        "THIS_FISCAL_QUARTER",
        "LAST_N_WEEKS:0",
        "N_FISCAL_YEARS_AGO:2",
    ] {
        check_query_literal(value, true);
    }
    for value in [
        "TODAY:1",
        "NEXT_90_DAYS:1",
        "THIS_DAY",
        "LAST_N_DAYS",
        "N_FISCAL_YEARS_AGO",
        "NEXT_N_MONTHS:-1",
    ] {
        check_query_literal(value, false);
    }
}

#[test]
fn soql_preserves_calendar_values_without_normalizing_them() {
    for value in [
        "2023-02-29",
        "2024-02-29",
        "2023-02-29T00:00:00Z",
        "2024-04-31",
    ] {
        check_query_literal(value, true);
    }
}

#[test]
fn soql_reserved_aliases_leave_qualified_names_available() {
    let reserved = "AND ASC DESC EXCLUDES FIRST FROM GROUP HAVING IN INCLUDES LAST LIKE
                    LIMIT NOT NULL NULLS OR SELECT USING WHERE WITH";
    for word in reserved.split_whitespace().chain(["bind", "Java"]) {
        for query in [
            format!("SELECT Id FROM Account AS {word}"),
            format!("SELECT COUNT(Id) {word} FROM Account"),
        ] {
            assert!(
                format_text(&query, "soql", &Configuration::default()).is_err(),
                "{query}"
            );
        }
    }
    stable(
        "soql",
        &[
            (
                "select g.First, g.Bind, g.Java, g.Includes, g.Excludes from Group g",
                "FROM Group g",
            ),
            (
                "select Name, count(Id) total from Group group by Name",
                "GROUP BY Name",
            ),
        ],
    );
}

#[test]
fn soql_source_aliases_can_precede_their_namesake_clauses() {
    for (name, clause, expected) in [
        (
            "oRder",
            "order /*Keep*/ by oRder.Id",
            "ORDER /*Keep*/ BY oRder.Id",
        ),
        ("offSet", "offset :page", "OFFSET :page"),
        ("aLL", "all rows", "ALL ROWS"),
    ] {
        let query = format!("select {name}.Id from Account {name}");
        let source = format!("FROM Account {name}");
        stable(
            "soql",
            &[
                (&query, &source),
                (
                    &format!("{query} {clause}"),
                    &format!("{source}\n{expected}"),
                ),
            ],
        );
        stable("apex", &[(&format!("return [{query} {clause}];"), &source)]);
    }
}

#[test]
fn soql_field_paths_keep_keyword_spelling() {
    stable(
        "soql",
        &[
            (
                "select fIeLdS.Name,fields(standard) from Account fIeLdS",
                "SELECT fIeLdS.Name, FIELDS(STANDARD)",
            ),
            (
                "select distance(dIsTaNcE.Location__c,geolocation(1,2),'mi') from Store__c dIsTaNcE",
                "DISTANCE(dIsTaNcE.Location__c, GEOLOCATION(1, 2), 'mi')",
            ),
            (
                "select cube.Name from Account group by rollup(cube.Name)",
                "GROUP BY ROLLUP(cube.Name)",
            ),
        ],
    );
    stable(
        "apex",
        &[(
            "return [select typeOf.What.Name from Task typeOf where formula.Owner.Name=null];",
            "WHERE formula.Owner.Name = NULL",
        )],
    );
}

#[test]
fn soql_distance_arguments_and_clauses() {
    stable(
        "soql",
        &[
            (
                "select distance(Home__c,Office__c,'km') from A",
                "DISTANCE(Home__c, Office__c, 'km')",
            ),
            (
                "select Id from A where distance(P,:origin,'MI') /* radius */ < :r order by distance(P,geolocation(:lat,:lon),'km')",
                "ORDER BY DISTANCE(P, GEOLOCATION(:lat, :lon), 'km')",
            ),
        ],
    );
    for query in [
        "select distance(:origin,P,'mi') from A",
        "select distance(geolocation(1,2),P,'mi') from A",
        "select distance(P,:origin,:unit) from A",
        "select distance(P,:origin,'yd') from A",
        "select Id from A where distance(P,:origin,'km') <= 1",
        "select Id from A group by distance(P,:origin,'mi')",
    ] {
        assert!(
            format_text(query, "soql", &Configuration::default()).is_err(),
            "{query}"
        );
    }
}

#[test]
fn count_ordering_is_scoped_to_the_same_query() {
    stable(
        "soql",
        &[
            (
                "select count() from Account limit 5",
                "COUNT()\nFROM Account\nLIMIT 5",
            ),
            (
                "select count(Id) total from Account group by Name order by count(Id)",
                "ORDER BY COUNT(Id)",
            ),
            (
                "select Id,(select count() from Contacts) from Account order by Name",
                "ORDER BY Name",
            ),
        ],
    );
    for query in [
        "select count() from Account order /*sort*/ by Name",
        "select Id,(select count() from Contacts order by Name) from Account",
    ] {
        let embedded = format!("return [{query}];");
        for (ext, src) in [("soql", query), ("apex", embedded.as_str())] {
            let err = format_text(src, ext, &Configuration::default()).unwrap_err();
            assert!(
                err.contains("ORDER BY is unavailable with COUNT()"),
                "{err}"
            );
        }
    }
}

#[test]
fn soql_subtotals_own_the_whole_grouping_list() {
    for keyword in ["rollup", "cube"] {
        let query = format!(
            "select count(Id) from A group by {keyword}(Name,calendar_year(convertTimezone(CreatedDate)),Type) having count(Id)>1"
        );
        let expected = format!(
            "GROUP BY {}(Name, CALENDAR_YEAR(CONVERTTIMEZONE(CreatedDate)), Type)",
            keyword.to_uppercase()
        );
        stable("soql", &[(&query, &expected)]);
        stable("apex", &[(&format!("return [{query}];"), &expected)]);
        for body in [
            format!("Name,{keyword}(Id)"),
            format!("{keyword}(Id),Name"),
            format!("{keyword}(A,B,C,D)"),
            format!("{keyword}(distance(P,:point,'mi'))"),
        ] {
            let src = format!("select count(Id) from A group by {body}");
            assert!(
                format_text(&src, "soql", &Configuration::default()).is_err(),
                "{src}"
            );
        }
    }
}

#[test]
fn typeof_distinguishes_object_names_from_fields() {
    let query = "select typeof e.What when First then Owner.Name, Fields else Account.First end from Event e";
    stable(
        "soql",
        &[(
            query,
            "TYPEOF e.What WHEN First THEN Owner.Name, Fields ELSE Account.First END",
        )],
    );
    stable(
        "apex",
        &[(
            &format!("return [{query}];"),
            "WHEN First THEN Owner.Name, Fields",
        )],
    );
    for body in [
        "First when Account then Name",
        "What when select then Name",
        "What when Account then First",
        "What when Account then Name else Last",
    ] {
        let query = format!("select typeof {body} end from Event");
        assert!(
            format_text(&query, "soql", &Configuration::default()).is_err(),
            "{query}"
        );
    }
}

#[test]
fn soql_join_subqueries_select_one_unqualified_field() {
    let polymorphic = "typeof What when Account then Name end";
    stable(
        "soql",
        &[
            (
                &format!(
                    "select {polymorphic} from Event where WhatId in (select /* key */ Id from Account)"
                ),
                "WHERE WhatId IN (SELECT /* key */ Id FROM Account)",
            ),
            (
                &format!("select Id,(select {polymorphic} from Events) from Account"),
                "TYPEOF What WHEN Account THEN Name END",
            ),
            (
                "select Id from Account where Id not in (select AccountId keyField from Contact)",
                "NOT IN (SELECT AccountId keyField FROM Contact)",
            ),
        ],
    );
    for op in ["in", "not in"] {
        for projection in [
            polymorphic,
            "What.Id",
            "WhatId, /* extra */ Id",
            "count(Id) total",
            "fields(all)",
        ] {
            let query =
                format!("select Id from Account where Id {op} (select {projection} from Event)");
            let embedded = format!("return [{query}];");
            for (ext, src) in [("soql", &query), ("apex", &embedded)] {
                assert!(
                    format_text(src, ext, &Configuration::default()).is_err(),
                    "{src}"
                );
            }
        }
    }
}

#[test]
fn soql_join_operands_distinguish_aliases_from_relationships() {
    stable(
        "soql",
        &[
            (
                "select Id from Contact c where C.Id in (select ContactId from Case)",
                "WHERE C.Id IN",
            ),
            (
                "select Id from Contact where Account.Id in :ids and Owner.Id not in ('x','y')",
                "Account.Id IN :ids",
            ),
        ],
    );
    for left in ["Account.Id", "c.Account.Id", "calendar_year(CreatedDate)"] {
        for op in ["in", "not in"] {
            let query =
                format!("select Id from Contact c where {left} {op} (select Id from Account)");
            let err = format_text(&query, "soql", &Configuration::default()).unwrap_err();
            assert!(err.contains("direct field"), "{query}: {err}");
        }
    }
}

#[test]
fn soql_field_arithmetic_requires_fields_and_scalar_comparisons() {
    stable(
        "soql",
        &[(
            "select Id from Contact where X__c+Owner.Y__c /*test*/ >= :(x-y)",
            "X__c + Owner.Y__c /*test*/ >= :(x - y)",
        )],
    );
    for condition in [
        "X__c-Y__c in :ids",
        "X__c+Y__c not in (1,2)",
        "X__c-Y__c in (select Id from Account)",
        "X__c-Y__c /*test*/ like 'x'",
        "X__c+Y__c includes ('x')",
        "calendar_year(CreatedDate)-X__c > 2",
        "X__c-calendar_year(CreatedDate) > 2",
    ] {
        let query = format!("select Id from Contact where {condition}");
        assert!(
            format_text(&query, "soql", &Configuration::default()).is_err(),
            "{query}"
        );
    }
}

#[test]
fn soql_joins_observe_their_own_where_scope() {
    stable(
        "soql",
        &[
            (
                "select Id from Account where Id not in (select AccountId from Contact where Id in :ids) and (Name='x' or Name='y')",
                "Id NOT IN",
            ),
            (
                "select Id from Account where Id in (select AccountId from Contact where Name=:f([select Id from Contact where Id in (select ContactId from Case)]))",
                "WHERE Id IN (SELECT ContactId FROM Case)",
            ),
        ],
    );
    for query in [
        "select Id from Account where Id in (select AccountId from Contact where Id not in (select ContactId from Case))",
        "select Id,(select Id from Contacts where Id in (select ContactId from Case)) from Account",
        "select AccountId from Contact group by AccountId having AccountId in (select Id from Account)",
        "select Id from Account where (Id in (select AccountId from Contact) and Name != null) or Name = null",
        "select Id from Account where not (Id not in (select AccountId from Contact))",
    ] {
        let error = format_text(query, "soql", &Configuration::default()).unwrap_err();
        assert!(error.contains("Joins"), "{query}: {error}");
    }
}

#[test]
fn soql_join_limit_is_local_to_each_where() {
    let query = "select Id from Account where Id in (select AccountId from Contact)
        and Name=:f([select Id from Contact where Id in (select ContactId from Case)
            and Id not in (select ContactId from Asset)])
        and (Id in :ids and Id not in (select AccountId from Opportunity))";
    stable("soql", &[(query, "SELECT AccountId FROM Opportunity")]);
    let third = format!("{query} and Id in (select AccountId from Contract)");
    let error = format_text(&third, "soql", &Configuration::default()).unwrap_err();
    assert!(error.contains("two joins"), "{error}");
}

#[test]
fn soql_self_joins_compare_objects_independently_of_aliases() {
    stable(
        "soql",
        &[(
            "select Id from Account a where Id in (select AccountId from Contact a)",
            "IN (SELECT AccountId FROM Contact a)",
        )],
    );
    for op in ["in", "not in"] {
        let query = format!(
            "select Id from Account a, a.Owner o where a.Id {op} (select ParentId from /* source */ aCCOUNT b)"
        );
        let err = format_text(&query, "soql", &Configuration::default()).unwrap_err();
        assert!(err.contains("same object"), "{err}");
    }
}

#[test]
fn soql_locking_excludes_ordering_in_the_same_query() {
    stable(
        "soql",
        &[
            (
                "select Id from Account order by Id limit 1 set options :opts",
                "ORDER BY Id\nLIMIT 1",
            ),
            (
                "select Id,(select Id from Contacts order by Name) from Account for update",
                "FROM Account\nFOR UPDATE",
            ),
        ],
    );
    for (ext, source) in [
        (
            "soql",
            "select Id from Account order /* sort */ by Id limit 1 set options :opts for update",
        ),
        (
            "apex",
            "return [select Id from Account order by Id for /* lock */ update];",
        ),
    ] {
        let err = format_text(source, ext, &Configuration::default()).unwrap_err();
        assert!(
            err.contains("ORDER BY is unavailable with FOR UPDATE"),
            "{err}"
        );
    }
}

#[test]
fn sosl_search_groups_are_contextual() {
    for group in ["all", "email", "name", "phone", "sidebar"] {
        let src =
            format!("find {{Ada}} in {group} /* scope */ fields returning Contact(Name,Phone)");
        stable(
            "sosl",
            &[(
                &src,
                &format!("IN {} /* scope */ FIELDS", group.to_uppercase()),
            )],
        );
    }
    for group in ["custom", "names", "address"] {
        let src = format!("return [find :term in {group} fields];");
        assert!(
            format_text(&src, "apex", &Configuration::default()).is_err(),
            "{src}"
        );
    }
}

#[test]
fn standalone_sosl_format_aliases() {
    stable(
        "sosl",
        &[
            (
                "find {Ada} returning Account(CreatedDate,format(CreatedDate) shown)",
                "CreatedDate, FORMAT(CreatedDate) shown",
            ),
            (
                "find :term returning Account(format(convertCurrency(AnnualRevenue)) /* alias */ shown)",
                "FORMAT(CONVERTCURRENCY(AnnualRevenue)) /* alias */ shown",
            ),
        ],
    );
    for (ext, query) in [
        (
            "apex",
            "return [find :term returning Account(format(CreatedDate) shown)];",
        ),
        ("sosl", "find {Ada} returning Account(count(Id) shown)"),
        (
            "sosl",
            "find {Ada} returning Account(format(CreatedDate) group)",
        ),
    ] {
        assert!(
            format_text(query, ext, &Configuration::default()).is_err(),
            "{query}"
        );
    }
}

#[test]
fn sosl_snippet_lengths_preserve_api_fallback_values() {
    for length in ["-1", "0", "49", "50", "1000", "1001"] {
        let query = format!("find {{Ada}} returning Case(Id) with snippet(target_length={length})");
        stable("sosl", &[(&query, &format!("TARGET_LENGTH = {length}"))]);
    }
    stable(
        "apex",
        &[(
            "return [find :term with snippet(target_length=0)];",
            "TARGET_LENGTH = 0",
        )],
    );
    let query = "return [find :term with snippet(target_length=/* value */-1)];";
    let err = format_text(query, "apex", &Configuration::default()).unwrap_err();
    assert!(err.contains("nonnegative snippet length"), "{err}");
}

#[test]
fn sosl_network_and_pricebook_filters_use_quoted_ids() {
    stable(
        "sosl",
        &[(
            "find {Ada} returning User(Id where Name like 'A%') with network in ('a',/* next */'b')",
            "WHERE Name LIKE 'A%')\nWITH NETWORK IN ('a', /* next */ 'b')",
        )],
    );
    stable(
        "apex",
        &[(
            "return [find :term with network='000000000000000'];",
            "WITH NETWORK = '000000000000000'",
        )],
    );
    for filter in [
        "= true",
        "like 'x'",
        "not in ('x')",
        "in ('x',1)",
        "in (:id)",
    ] {
        for key in ["network", "PricebookId"] {
            let query = format!("find :term with {key} {filter}");
            assert!(
                format_text(&query, "sosl", &Configuration::default()).is_err(),
                "{query}"
            );
        }
    }
}

#[test]
fn sosl_list_view_limit_is_per_search() {
    let account = "Account(Id using ListView=Recent)";
    let contact = "Contact(Id using /* view */ ListView(id=My_Contacts))";
    let separate = format!(
        "Object a=[find :term returning {account}]; Object b=[find :term returning {contact}];"
    );
    stable("apex", &[(&separate, "LISTVIEW(ID = My_Contacts)")]);
    let single = format!("find {{Ada}} returning Lead, {account}, Contact(Id)");
    stable("sosl", &[(&single, "USING LISTVIEW = Recent")]);
    let both = format!("find {{Ada}} returning {account}, Lead, {contact}");
    let error = format_text(&both, "sosl", &Configuration::default()).unwrap_err();
    assert!(error.contains("Only one list view"), "{error}");
}

#[test]
fn paging_sign_does_not_extend_the_integer_range() {
    for clause in ["limit", "offset"] {
        for value in ["2147483648", "-2147483648"] {
            let query = format!("find {{Ada}} returning Contact(Id {clause} {value})");
            let err = format_text(&query, "sosl", &Configuration::default()).unwrap_err();
            assert!(err.contains("paging magnitude"), "{err}");
        }
    }
}

#[test]
fn sosl_returning_objects_are_distinct_per_search() {
    for objects in [
        "Account(Id), Lead, ACCOUNT(Name)",
        "ns.Account, NS /* scope */ . account(Id)",
    ] {
        let source = format!("find {{Ada}} returning {objects}");
        let error = format_text(&source, "sosl", &Configuration::default()).unwrap_err();
        assert!(error.to_string().contains("Duplicate object"), "{error}");
    }
    stable(
        "sosl",
        &[(
            "find {Ada} returning ns.Account(Id),other.Account(Id),Account",
            "ns.Account(Id), other.Account(Id), Account",
        )],
    );
}

#[test]
fn apex_switch_default_must_be_last() {
    for label in ["1", "Account a", "else"] {
        let source =
            format!("switch on x {{ when /* default */ ELSE {{}} // next\n when {label} {{}} }}");
        let error = format_text(&source, "apex", &Configuration::default()).unwrap_err();
        assert!(error.to_string().contains("when else must be"), "{error}");
    }
    stable(
        "apex",
        &[(
            "switch on x { when 1 { switch on y { when else {} } } when else {} /* end */ }",
            "switch on y {",
        )],
    );
}

#[test]
fn apex_switch_values_are_unique_within_each_switch() {
    for branches in [
        "when null, NULL {}",
        "when 1 {} when 1L {}",
        "when -3, - /* sign */ 3 {}",
        "when 'A' {} when 'A' {}",
        "when RED, red {}",
    ] {
        let source = format!("switch on x {{ {branches} }}");
        let error = format_text(&source, "apex", &Configuration::default()).unwrap_err();
        assert!(error.contains("Duplicate Apex when value"), "{error}");
    }
    stable(
        "apex",
        &[
            ("switch on x { when 'A','a' {} }", "when 'A', 'a'"),
            (
                "switch on x { when -1,1 { switch on y { when 1 {} } } }",
                "switch on y {",
            ),
        ],
    );
}

#[test]
fn apex_switch_compares_decoded_strings_without_rewriting_escapes() {
    for labels in [
        r"'A', '\u0041'",
        r"'\s', ' '",
        r"'\n', '\u000A'",
        r"'a😀b', 'a\uD83D\uDE00b'",
        r"'\'', '\u0027'",
    ] {
        let source = format!("switch on x {{ when {labels} {{}} }}");
        let error = format_text(&source, "apex", &Configuration::default()).unwrap_err();
        assert!(error.contains("Duplicate Apex when value"), "{error}");
    }
    stable(
        "apex",
        &[(
            r"switch on x { when 'a','\u0041','\\u0041','\uD800','\uD801','\\uD800' {} }",
            r"when 'a', '\u0041', '\\u0041', '\uD800', '\uD801', '\\uD800'",
        )],
    );
}

#[test]
fn apex_multiline_strings_allow_apostrophes_and_validate_escapes() {
    for body in [
        "a'b'c",
        "a''b''c",
        r"a\'''b",
        r"end\'",
        "first\\\nsecond",
        r"\s\u00E9",
    ] {
        let literal = format!("'''\n{body}'''");
        stable("apex", &[(&format!("String s={literal};"), &literal)]);
    }
    for literal in [
        "'''text'''",
        "''' \ntext'''",
        "'''\n\\q'''",
        "'''\n\\u00ZZ'''",
        "'''\nend''''",
    ] {
        let source = format!("String s={literal};");
        assert!(
            format_text(&source, "apex", &Configuration::default()).is_err(),
            "{source}"
        );
    }
}

#[test]
fn apex_try_requires_its_own_catch_or_finally() {
    for src in [
        "try {}",
        "try { try {} finally {} } /* no outer handler */ run();",
        "try {} finally {} catch (Exception e) {}",
        "try {} finally {} finally {}",
    ] {
        assert!(
            format_text(src, "apex", &Configuration::default()).is_err(),
            "{src}"
        );
    }
    stable(
        "apex",
        &[
            (
                "try{} /* cleanup */ finally{}",
                "try {} /* cleanup */ finally {}",
            ),
            (
                "try{}catch(DmlException e){}catch(Exception e){}finally{}",
                "catch (DmlException e) {} catch (Exception e) {} finally {}",
            ),
        ],
    );
}

#[test]
fn apex_catch_types_are_unique_per_try_statement() {
    for (first, repeated) in [
        ("DmlException", "DMLEXCEPTION"),
        ("Ns.Api.BadException", "ns /* owner */ . Api.BadException"),
    ] {
        let src = format!(
            "try {{}} catch ({first} a) {{}} catch (OtherException b) {{}} catch /* c */ ({repeated} c) {{}}"
        );
        let error = format_text(&src, "apex", &Configuration::default()).unwrap_err();
        assert!(error.contains("Duplicate Apex catch type"), "{error}");
    }
    stable(
        "apex",
        &[(
            "try {try {} catch (Api.BadException a) {}} catch (Api.BadException b) {} catch (Other.BadException c) {} finally {}",
            "catch (Api.BadException b) {} catch (Other.BadException c) {}",
        )],
    );
}

#[test]
fn apex_loop_control_accepts_comments_but_no_labels() {
    for keyword in ["break", "continue"] {
        let src = format!(
            "while (ok) {{ for (Account a : accounts) {{ {keyword} /* target */ outer; }} }}"
        );
        assert!(
            format_text(&src, "apex", &Configuration::default()).is_err(),
            "{src}"
        );
    }
    stable(
        "apex",
        &[
            ("while(ok){continue /* next */ ;}", "continue /* next */;"),
            (
                "for(Account a:[SELECT Id FROM Account]){break // exit\n;}",
                "break // exit\n  ;",
            ),
        ],
    );
}

#[test]
fn apex_constructors_keep_type_arguments_on_the_type() {
    for src in [
        "return new C() {};",
        "return new Api.C(1) /* body */ { void run() {} };",
        "return new <String> C();",
        "return new <Id,Account> Map();",
    ] {
        assert!(
            format_text(src, "apex", &Configuration::default()).is_err(),
            "{src}"
        );
    }
    stable(
        "apex",
        &[
            ("class Local {} Object value=new Local();", "new Local()"),
            ("return new List<Account>();", "new List<Account>()"),
            (
                "return new Map<String,Integer>{'a'=>1};",
                "new Map<String, Integer>{ 'a' => 1 }",
            ),
        ],
    );
}

#[test]
fn variadic_ellipsis_belongs_to_the_type_name() {
    for param in [
        "String ... items",
        "String /* gap */... items",
        "String...items",
        "String[]... items",
        "List<String>... items",
        "Api . Item... items",
    ] {
        let src = format!("class C {{ void run({param}) {{}} }}");
        assert!(
            format_text(&src, "cls", &Configuration::default()).is_err(),
            "{src}"
        );
    }
    stable(
        "cls",
        &[(
            "class C{void run(Api.Item... /* note */ items){}}",
            "run(Api.Item... /* note */ items)",
        )],
    );
}
