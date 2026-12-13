use dprint_plugin_apex::{Configuration, format_text};

fn check(src: &str, ext: &str, expected: &str) {
    let cfg = Configuration::default();
    let out = format_text(src, ext, &cfg).unwrap();
    assert_eq!(out, expected);
    assert_eq!(format_text(&out, ext, &cfg).unwrap(), out);
}

#[test]
fn declarations_and_collections() {
    check(
        "@istest PUBLIC CLASS Example{final static public boolean ok=TRUE;private map<string,integer> items=new map<string,integer>{'a'=>1,'b'=>2};}",
        "cls",
        "@IsTest
public class Example {
  public static final Boolean ok = true;
  private Map<String, Integer> items = new Map<String, Integer>{
    'a' => 1,
    'b' => 2
  };
}
",
    );
}
#[test]
fn trigger_and_bind_expression() {
    check(
        "trigger Cases on Case(before insert,after update){for(Case c:Trigger.new){c.Subject=c.Account?.Name??'unknown';}}",
        "trigger",
        "trigger Cases on Case (before insert, after update) {
  for (Case c : Trigger.new) {
    c.Subject = c.Account?.Name ?? 'unknown';
  }
}
",
    );
    check(
        "Account a=[select Id,(select Name from Contacts) from Account where Id=:ids[0] limit 1];",
        "apex",
        "Account a = [
  SELECT Id, (SELECT Name FROM Contacts)
  FROM Account
  WHERE Id = :ids[0]
  LIMIT 1
];
",
    );
}

#[test]
fn query_languages() {
    check(
        "find {A* OR B} in all fields returning Account(Id,Name),Contact(Id)",
        "sosl",
        "FIND {A* OR B}
IN ALL FIELDS
RETURNING Account(Id, Name), Contact(Id)
",
    );
    check(
        "select count(Id) from Account where CreatedDate=last_n_days:30 group by Industry",
        "soql",
        "SELECT COUNT(Id)
FROM Account
WHERE CreatedDate = LAST_N_DAYS:30
GROUP BY Industry
",
    );
    check(
        "Object matches=[find 'Rare Case' in name fields returning Contact(Id)];",
        "apex",
        "Object matches = [
  FIND 'Rare Case'
  IN NAME FIELDS
  RETURNING Contact(Id)
];
",
    );
}

#[test]
fn docs_and_trivia() {
    check(
        "class A{/** Example\n * {@code list<string> s=new list<string>{'}','b'}; }\n * @see Other\n */void f(){// comment\nSystem.debug('Hi'); // end\n}}",
        "cls",
        "class A {
  /**
   * Example
   * {@code
   * List<String> s = new List<String>{
   *   '}',
   *   'b'
   * };
   * }
   * @see Other
   */
  void f() {
    // comment
    System.debug('Hi'); // end
  }
}
",
    );
    check(
        "// prettier-ignore\nInteger   a=1;\nInteger b=2;",
        "apex",
        "// prettier-ignore\nInteger   a=1;\nInteger b = 2;\n",
    );
    check(
        "/** {@code not valid.. } */ class X{}",
        "cls",
        "/** {@code not valid.. } */\nclass X {}\n",
    );
}

#[test]
fn width_and_endings() {
    let cfg = Configuration {
        line_width: 24,
        use_tabs: true,
        new_line_kind: dprint_core::configuration::NewLineKind::CarriageReturnLineFeed,
        ..Default::default()
    };
    let src = "select Id,Name,AccountId,Email from Contact";
    let out = format_text(src, "soql", &cfg).unwrap();
    assert_eq!(
        out,
        "SELECT\r\n\tId,\r\n\tName,\r\n\tAccountId,\r\n\tEmail\r\nFROM Contact\r\n"
    );
    assert_eq!(format_text(&out, "soql", &cfg).unwrap(), out);
}
#[test]
fn rejects_invalid_files() {
    for (ext, src) in [
        ("cls", "class X{"),
        ("soql", "select from"),
        ("sosl", "find {"),
    ] {
        assert!(format_text(src, ext, &Configuration::default()).is_err())
    }
}
#[test]
fn hidden_tokens_and_literals() {
    check(
        "Object v=Package.Version.1.0;String s='a  {b}';",
        "apex",
        "Object v = Package.Version.1.0;\nString s = 'a  {b}';\n",
    );
}

#[test]
fn adjacent_signs_keep_their_lexical_boundaries() {
    for expr in ["- -x", "+ +x", "- --x", "+ ++x", "a++ + ++b", "a - -b"] {
        check(
            &format!("return {expr};"),
            "apex",
            &format!("return {expr};\n"),
        );
    }
}

#[test]
fn trailing_example_comments_do_not_consume_links() {
    let src = "/** Example {@code Integer x=1; // result} and {@link Account} */";
    let doc = dprint_plugin_apex::apexdoc::ApexDoc::parse(src).unwrap();
    assert_eq!(doc.inline.len(), 2);
    assert_eq!(doc.inline[0].content, "Integer x=1; // result");
    assert_eq!(doc.inline[1].link(), Some(("Account", "")));
    check(
        src,
        "apex",
        "/** Example {@code Integer x = 1; // result } and {@link Account} */\n",
    );
}

#[test]
fn annotation_urls_do_not_disable_modifier_ordering() {
    check(
        "global @RestResource(urlMapping='/services/*') with sharing class Api{}",
        "cls",
        "@RestResource(UrlMapping='/services/*')\nglobal with sharing class Api {}\n",
    );
    check(
        "with /*keep*/ sharing public class Api{}",
        "cls",
        "with /*keep*/ sharing public class Api {}\n",
    );
}

#[test]
fn braces_in_prose_do_not_extend_a_line_comment_example() {
    let raw = "/** {@code Integer x=1; // result} followed by }\n * @return A } character\n */";
    let doc = dprint_plugin_apex::apexdoc::ApexDoc::parse(raw).unwrap();
    assert_eq!(doc.inline[0].content, "Integer x=1; // result");
    assert_eq!(doc.tags[0].description, "A } character");
    check(
        raw,
        "apex",
        "/**\n * {@code Integer x = 1; // result } followed by }\n * @return A } character\n */\n",
    );
}

#[test]
fn sosl_search_terms_preserve_slashes_and_escaped_braces() {
    for term in [
        r"//server/path",
        r"/*literal*/",
        r"one \} two",
        r"end\\",
        r#""Ada Lovelace" OR "東京""#,
        r#""one \" two""#,
        r#""end\\""#,
    ] {
        check(
            &format!("find {{{term}}} returning Contact(Id)"),
            "sosl",
            &format!("FIND {{{term}}}\nRETURNING Contact(Id)\n"),
        );
    }
    for term in [r#""John Smith"#, r#"Ada""#, r#""one \""#, r#"end\\""#] {
        let query = format!("find {{{term}}} returning Contact(Id)");
        assert!(
            format_text(&query, "sosl", &Configuration::default()).is_err(),
            "{query}"
        );
    }
}

#[test]
fn ignore_directives_cover_leading_comments_and_one_declaration() {
    for directive in [
        "// dprint-ignore",
        "// prettier-ignore",
        "// biome-ignore format",
    ] {
        check(
            &format!(
                "class C{{\n{directive}\n// rationale\n/**  keep  */\nvoid  f( ){{call( 1 );}}\nvoid  g( ){{}}}}"
            ),
            "cls",
            &format!(
                "class C {{\n  {directive}\n  // rationale\n  /**  keep  */\n  void  f( ){{call( 1 );}}\n  void g() {{}}\n}}\n"
            ),
        );
    }
    check(
        "// dprint-ignore\n/* reason */\nInteger   x=1;\nInteger y=2;",
        "apex",
        "// dprint-ignore\n/* reason */\nInteger   x=1;\nInteger y = 2;\n",
    );
}

#[test]
fn qualified_types_preserve_custom_names_and_normalize_platform_types() {
    check(
        "useType(account.CLASS,ns.account.class,obj.className);",
        "apex",
        "useType(Account.class, ns.account.class, obj.className);\n",
    );
    check(
        "list<myPkg.account> rows;test . Outer . contact value;myPkg.list<string> items;\nsystem.string label='myPkg.account';schema.account record;account other;",
        "apex",
        "List<myPkg.account> rows;\ntest.Outer.contact value;\nmyPkg.list<String> items;\nSystem.String label = 'myPkg.account';\nSchema.Account record;\nAccount other;\n",
    );
}

#[test]
fn file_limit_counts_whitespace_and_utf8_bom() {
    const LIMIT: usize = 4 * 1024 * 1024;
    let format = |src: &str| format_text(src, "cls", &Configuration::default());
    check("\u{feff}class C{}", "cls", "\u{feff}class C {}\n");
    check("\u{feff} \n", "cls", "\u{feff}");
    let mut blank = " ".repeat(LIMIT);
    assert_eq!(format(&blank).unwrap(), "");
    blank.push(' ');
    assert_eq!(format(&blank).unwrap_err(), "File exceeds 4 MiB");

    let mut source = String::from("\u{feff}//");
    source.push_str(&"x".repeat(LIMIT - source.len()));
    // The final newline would put the formatted file over the limit.
    assert_eq!(format(&source).unwrap_err(), "File exceeds 4 MiB");
    source.push('\n');
    assert_eq!(format(&source).unwrap_err(), "File exceeds 4 MiB");
}

#[test]
fn comment_placement_across_line_endings() {
    let expected = "class C {\n  Integer a; // trailing\n\n  // next\n  Integer b;\n  /* own */\n  Integer c;\n}\n";
    let doc = "/**\n * Résumé\n * @param key Record\n * @return Done\n */\nclass C {}\n";
    for ending in ["\r", "\n", "\r\n"] {
        check(&doc.replace('\n', ending), "cls", doc);
        check(&expected.replace('\n', ending), "cls", expected);
    }
    check(
        "Integer a;\r\n\r// next\rInteger b;",
        "apex",
        "Integer a;\n\n// next\nInteger b;\n",
    );
}

#[test]
fn width_checks_reset_after_wrapping_outer_arguments() {
    let cfg = Configuration {
        line_width: 20,
        ..Configuration::default()
    };
    let source = "outer(inner(a,b),other(c,d));shortCall(x,y);";
    let expected = "outer(\n  inner(a, b),\n  other(c, d)\n);\nshortCall(x, y);\n";
    for input in [source, expected] {
        assert_eq!(format_text(input, "apex", &cfg).unwrap(), expected);
    }
}

#[test]
fn embedded_examples_use_the_remaining_columns() {
    // Two levels of indentation and the " * " prefix leave 35 columns.
    let source =
        "class A{class B{/** {@code Account item=new Account(Name='Acme');} */void f(){}}}";
    for (tabs, indent) in [(false, "      "), (true, "\t\t")] {
        let cfg = Configuration {
            indent_width: 3,
            use_tabs: tabs,
            line_width: 44,
            ..Default::default()
        };
        let out = format_text(source, "cls", &cfg).unwrap();
        let unit = if tabs { "\t" } else { "   " };
        assert!(
            out.contains(&format!(
                "{indent} * Account item =\n{indent} * {unit}new Account(Name = 'Acme');"
            )),
            "{out}"
        );
        assert_eq!(format_text(&out, "cls", &cfg).unwrap(), out);
    }
}

#[test]
fn apexdoc_code_wraps_at_the_boundary_without_touching_other_tags() {
    let cfg = Configuration {
        line_width: 32,
        ..Default::default()
    };
    let src = "/** {@code Integer count=1;} */";
    let compact = "/** {@code Integer count = 1; } */\n";
    let expanded = "/**\n * {@code\n * Integer count = 1;\n * }\n */\n";
    for (width, expected) in [
        (compact.trim().len() as u32, compact),
        (32, "/**\n * {@code Integer count = 1; }\n */\n"),
        (1, expanded),
    ] {
        let options = Configuration {
            line_width: width,
            ..cfg
        };
        for input in [src, expected] {
            assert_eq!(format_text(input, "apex", &options).unwrap(), expected);
        }
    }
    let raw = "/**\n * {@literal a=b} {@link A#f()}\n * {@code invalid.. }\n * {@code Integer count=1;}\n */\n";
    let out = format_text(raw, "apex", &cfg).unwrap();
    assert_eq!(out, raw.replace("count=1;}", "count = 1; }"));
    assert_eq!(format_text(&out, "apex", &cfg).unwrap(), out);
}

#[test]
fn long_initializers_keep_the_call_or_collection_header_together() {
    let cfg = Configuration {
        line_width: 40,
        ..Default::default()
    };
    let src = "Boolean isValid=Example.validateAccount(account);Map<String, String> values=new Map<String,String>{'k'=>'v'};";
    let expected = "Boolean isValid =\n  Example.validateAccount(account);\nMap<String, String> values =\n  new Map<String, String>{ 'k' => 'v' };\n";
    for input in [src, expected] {
        assert_eq!(format_text(input, "apex", &cfg).unwrap(), expected);
    }
}

#[test]
fn outer_comment_owns_margins_and_endings_across_example_ranges() {
    let cfg = Configuration {
        line_width: 40,
        new_line_kind: dprint_core::configuration::NewLineKind::CarriageReturnLineFeed,
        ..Default::default()
    };
    let input = "class A{/** Résumé {@code Integer x=1;}\n *\n * @example {@code Account item=new Account(Name='Acme');} then {@code x++;}\n * @see Account\n */void f(){}}";
    let expected = "class A {
  /**
   * Résumé {@code Integer x = 1; }
   *
   * @example {@code
   * Account item =
   *   new Account(Name = 'Acme');
   * } then {@code x++; }
   * @see Account
   */
  void f() {}
}
"
    .replace('\n', "\r\n");
    for source in [input, &expected] {
        assert_eq!(format_text(source, "cls", &cfg).unwrap(), expected);
    }
}

#[test]
fn apexdoc_standard_tags_and_inline_markup() {
    let input = "/**
 * @Author  Ada @Since 1.0 @Version 2
 * @Deprecated Use {@link Api#call(Integer, String) new API}.
 * @Param  key   Lookup key
 * @Return {@literal a   b}
 * @Throws   QueryException  Missing
 * @See Api#call(Integer, String)
 * @Group mEtHoD
 * @Example
 * {@code
 * Integer x=1;
 * }
 * {@hidden internal}
 * @Custom  Keep  THIS
 */";
    let expected = "/**
 * @author Ada
 * @since 1.0
 * @version 2
 * @deprecated Use {@link Api#call(Integer, String) new API}.
 * @param key Lookup key
 * @return {@literal a   b}
 * @throws QueryException Missing
 * @see Api#call(Integer, String)
 * @group Method
 * @example
 * {@code Integer x = 1; }
 * {@hidden internal}
 * @Custom  Keep  THIS
 */
";
    check(input, "apex", expected);
    let doc = dprint_plugin_apex::apexdoc::ApexDoc::parse(expected).unwrap();
    assert_eq!(doc.tags.len(), 11);
    assert_eq!(doc.inline.len(), 4);
}

#[test]
fn apexdoc_wraps_prose_within_the_comment_margin() {
    let input = "class A{/**\n * A short explanation of how to find a record.\n * @Param key The key used to find a record.\n * @Group Own Group Name\n * @See Tools#lookup(Integer, String)\n */void f(){}}";
    let expected = "class A {
  /**
   * A short explanation of how to
   * find a record.
   * @param key The key used to find
   * a record.
   * @group Own Group Name
   * @see Tools#lookup(Integer, String)
   */
  void f() {}
}
";
    let cfg = Configuration {
        line_width: 36,
        ..Default::default()
    };
    for src in [input, expected] {
        assert_eq!(format_text(src, "cls", &cfg).unwrap(), expected);
    }
}

#[test]
fn apexdoc_imo_examples_and_object_suffixes() {
    check(
        "/**
 * Example: {@code account__C a=new account__C(); }{@code x++;}
 *
 * {@code }
 * {@code Knowledge__datacategoryselection k;}
 */",
        "apex",
        "/**
 * Example:
 * {@code Account__c a = new Account__c(); }
 * {@code x++; }
 * {@code}
 * {@code Knowledge__DataCategorySelection k; }
 */
",
    );
    check(
        "myPkg.account__C value; ns__custom__C row; a.field__C='account__C';",
        "apex",
        "myPkg.account__C value;\nns__custom__c row;\na.field__C = 'account__C';\n",
    );
}

#[test]
fn continued_apexdoc_subjects_survive_narrow_widths() {
    let cfg = Configuration {
        line_width: 28,
        ..Default::default()
    };
    let input = "/**
 * @See
 *
 * Api#lookup(String, Integer, Boolean)
 * @Group
 * Customer Account Query Helpers
 * Additional details about the helpers.
 */
";
    let expected = "/**
 * @see
 *
 * Api#lookup(String, Integer, Boolean)
 * @group
 * Customer Account Query Helpers
 * Additional details about
 * the helpers.
 */
";
    for src in [input, expected] {
        assert_eq!(format_text(src, "apex", &cfg).unwrap(), expected);
    }
}

#[test]
fn wrapping_does_not_promote_apex_annotations_to_doc_tags() {
    let src = "/**\n * @param key Passed to an @AuraEnabled method for lookup.\n * @return An @IsTest helper.\n */";
    for width in 12..=60 {
        let cfg = Configuration {
            line_width: width,
            ..Default::default()
        };
        let formatted = format_text(src, "apex", &cfg).unwrap();
        let doc = dprint_plugin_apex::apexdoc::ApexDoc::parse(&formatted).unwrap();
        assert_eq!(doc.tags.len(), 2, "{formatted}");
        assert!(doc.tags[0].description.contains("@AuraEnabled"));
        assert!(doc.tags[1].description.contains("@IsTest"));
        assert_eq!(format_text(&formatted, "apex", &cfg).unwrap(), formatted);
    }
}

#[test]
fn apexdoc_tag_mentions_stay_in_their_description() {
    check(
        "/** @param name Used by an @Deprecated method. */",
        "apex",
        "/** @param name Used by an @Deprecated method. */\n",
    );
    check(
        "/**\n * @Return See @param name for details.\n * @Author Ada @Since 1.0 @Version 2\n */",
        "apex",
        "/**\n * @return See @param name for details.\n * @author Ada\n * @since 1.0\n * @version 2\n */\n",
    );
}

#[test]
fn multiline_see_targets_keep_their_internal_line_breaks() {
    let cfg = Configuration {
        line_width: 24,
        ..Default::default()
    };
    let input = r#"/**
 * @see Api#run(String,
 * Integer, Boolean, Datetime)
 * @see
 * "First line
 * a second line with several words
 * last line"
 * @see <a href="https://example.org">
 * a link label with several words
 * </a>
 * @see <a
 * href="https://example.org">another long link label</a>
 * Additional details should still wrap.
 */
"#;
    let expected = input.replace("details should", "details\n * should");
    for src in [input, &expected] {
        assert_eq!(format_text(src, "apex", &cfg).unwrap(), expected);
    }
}

#[test]
fn multiline_inline_tags_protect_only_their_own_contents() {
    let cfg = Configuration {
        line_width: 28,
        ..Default::default()
    };
    let input = "/**
 * Résumé for a very long explanation.
 * {@literal
 * @Param  not a real tag
 * keep these words together exactly
 * }
 * @Return A second long explanation of the result.
 * {@code
 * invalid.. example
 * }
 * @Since 1.0
 */
";
    let expected = input
        .replace("long explanation.", "long\n * explanation.")
        .replace(
            "@Return A second long explanation of the result.",
            "@return A second long\n * explanation of the\n * result.",
        )
        .replace("@Since", "@since");
    for src in [input, &expected] {
        assert_eq!(format_text(src, "apex", &cfg).unwrap(), expected);
    }
}

#[test]
fn operator_comments_preserve_case_and_line_boundaries() {
    for op in ["< /* A */ < /* B */ =", ">> /* A */ =", "> // Keep\n>>="] {
        check(&format!("a{op}b;"), "apex", &format!("a {op} b;\n"));
    }
    for op in [
        "</* At Most */=",
        "> // At Least\n=",
        "</* Left */<",
        "> /* Right */ >",
        "> /* A */ > /* B */ >",
        ">> // Keep\n>",
    ] {
        check(
            &format!("return a==b{op}c+1;"),
            "apex",
            &format!("return a == b {op} c + 1;\n"),
        );
    }
    check(
        "return a> // Keep\r\n>b;",
        "apex",
        "return a > // Keep\n> b;\n",
    );
    check(
        "return a</* Comparison */b;",
        "apex",
        "return a < /* Comparison */ b;\n",
    );
}

#[test]
fn equality_operators_cannot_be_split_by_comments() {
    for op in [
        "< /* A */ >",
        "! /* A */ =",
        "= /* A */ =",
        "== /* A */ =",
        "!= /* A */ =",
    ] {
        let src = format!("return a {op} b;");
        assert!(
            format_text(&src, "apex", &Configuration::default()).is_err(),
            "{src}"
        );
    }
}

#[test]
fn sosl_returning_reserves_the_comma_and_wraps_long_sort_keys() {
    let input = "find 'Ada' returning Account(Id,Name,CreatedDate,AnnualRevenue where Name != null order /* sort */ by Name limit 50),Contact(Id,Name order by Name)";
    check(
        input,
        "sosl",
        "FIND 'Ada'
RETURNING
  Account(
    Id, Name, CreatedDate, AnnualRevenue
    WHERE Name != NULL
    ORDER /* sort */ BY Name
    LIMIT 50
  ),
  Contact(Id, Name ORDER BY Name)
",
    );
    let cfg = Configuration {
        line_width: 40,
        ..Default::default()
    };
    let src =
        "find :term returning Contact(Id order /* keys */ by Name desc nulls last,CreatedDate asc)";
    let out = format_text(src, "sosl", &cfg).unwrap();
    assert_eq!(
        out,
        "FIND :term
RETURNING Contact(
  Id
  ORDER /* keys */ BY
    Name DESC NULLS LAST,
    CreatedDate ASC
)
"
    );
    assert_eq!(format_text(&out, "sosl", &cfg).unwrap(), out);
}

#[test]
fn sosl_fields_wrap_at_the_object_indent() {
    check(
        "find 'Ada' returning Account(Id,Name, // address\nBillingCity order by Name)",
        "sosl",
        "FIND 'Ada'\nRETURNING Account(\n  Id,\n  Name, // address\n  BillingCity\n  ORDER BY Name\n)\n",
    );
    let cfg = Configuration {
        line_width: 32,
        ..Default::default()
    };
    let src = "find :q returning Contact(Id,Name,Email,Phone,CreatedDate),Account(Id)";
    let out = format_text(src, "sosl", &cfg).unwrap();
    assert_eq!(
        out,
        "FIND :q
RETURNING
  Contact(
    Id,
    Name,
    Email,
    Phone,
    CreatedDate
  ),
  Account(Id)
"
    );
    assert_eq!(format_text(&out, "sosl", &cfg).unwrap(), out);
}

#[test]
fn trigger_events_wrap_with_comments_and_reserve_the_body_brace() {
    check(
        "trigger T on Account(before insert, // next\nafter update, /* restore */ after undelete){run();}",
        "trigger",
        "trigger T on Account (\n  before insert, // next\n  after update,\n  /* restore */ after undelete\n) {\n  run();\n}\n",
    );
    let src = "trigger T on Account (before insert, after update) {}";
    for width in [src.len(), src.len() - 1] {
        let cfg = Configuration {
            line_width: width as u32,
            ..Default::default()
        };
        let out = format_text(src, "trigger", &cfg).unwrap();
        assert_eq!(out.trim() == src, width == src.len());
        assert!(out.lines().all(|line| line.len() <= width));
        assert_eq!(format_text(&out, "trigger", &cfg).unwrap(), out);
    }
}

#[test]
fn wrapped_apex_lists_keep_block_comments_with_the_next_item() {
    check(
        "run(a, // next\nb, /* size */ c);",
        "apex",
        "run(\n  a, // next\n  b,\n  /* size */ c\n);\n",
    );
    check(
        "return new List<Integer>{1, /* two */ 2};",
        "apex",
        "return new List<Integer>{\n  1,\n  /* two */ 2\n};\n",
    );
}

#[test]
fn parameter_width_includes_braces_or_semicolon() {
    for (owner, signature) in [
        ("class C", "  C(String first, String last) {}"),
        ("class C", "  void run(String first, String last) {}"),
        ("interface I", "  void run(String first, String last);"),
    ] {
        let src = format!("{owner} {{\n{signature}\n}}\n");
        for width in [signature.len(), signature.len() - 1] {
            let cfg = Configuration {
                line_width: width as u32,
                ..Default::default()
            };
            let out = format_text(&src, "cls", &cfg).unwrap();
            assert_eq!(out == src, width == signature.len(), "{out}");
            assert!(out.lines().all(|line| line.len() <= width));
            assert_eq!(format_text(&out, "cls", &cfg).unwrap(), out);
        }
    }
}

#[test]
fn apexdoc_preserves_spacing_inside_group_names() {
    check(
        "/** @Group method  Billing\tAPI */",
        "apex",
        "/** @group Method  Billing\tAPI */\n",
    );
    for gap in [" ", "\n * "] {
        let src =
            format!("/**\n * @group{gap}Résumé  Services\tAPI\n * @param key Lookup key\n */");
        let cfg = Configuration {
            line_width: 20,
            ..Default::default()
        };
        let out = format_text(&src, "apex", &cfg).unwrap();
        let doc = dprint_plugin_apex::apexdoc::ApexDoc::parse(&out).unwrap();
        assert_eq!(doc.tags[0].subject, Some("Résumé  Services\tAPI"));
        assert_eq!(doc.tags[1].subject, Some("key"));
        assert_eq!(format_text(&out, "apex", &cfg).unwrap(), out);
    }
}

#[test]
fn multiline_strings_force_list_breaks_without_reindenting_the_literal() {
    check(
        "run(first,'''\n  hello\n  ''',last);",
        "apex",
        "run(\n  first,\n  '''\n  hello\n  ''',\n  last\n);\n",
    );
    check(
        "return [select Id from Account where Name in (:'''\nhello\n''',:other)];",
        "apex",
        "return [\n  SELECT Id\n  FROM Account\n  WHERE Name IN (\n    :'''\nhello\n''',\n    :other\n  )\n];\n",
    );
    check(
        "return [find :f('''\nhello\n''',b) returning Account(Id)];",
        "apex",
        "return [\n  FIND :f(\n    '''\nhello\n''',\n    b\n  )\n  RETURNING Account(Id)\n];\n",
    );
}

#[test]
fn list_width_accounts_for_breaks_in_and_around_comments() {
    check(
        "run(a, /* note */ b,c);",
        "apex",
        "run(a, /* note */ b, c);\n",
    );
    for src in ["run(a,\n/* note */ b,c);", "run(a,\r/* note */ b,c);"] {
        check(src, "apex", "run(\n  a,\n  /* note */ b,\n  c\n);\n");
    }
    check(
        "run(a, /* note */\nb,c);",
        "apex",
        "run(\n  a,\n  /* note */\n  b,\n  c\n);\n",
    );
    check(
        "run(a, /* first\n  second */ b,c);",
        "apex",
        "run(\n  a,\n  /* first\n  second */ b,\n  c\n);\n",
    );
    check(
        "run(a, /** @author A @since 1 */ b,c);",
        "apex",
        "run(\n  a,\n  /**\n   * @author A\n   * @since 1\n   */ b,\n  c\n);\n",
    );
}
