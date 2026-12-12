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
    for term in [r"//server/path", r"/*literal*/", r"one \} two", r"end\\"] {
        check(
            &format!("find {{{term}}} returning Contact(Id)"),
            "sosl",
            &format!("FIND {{{term}}}\nRETURNING Contact(Id)\n"),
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
