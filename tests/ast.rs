// Adapted from ts-summit-ast tests/parser/{classMembers,switchParser}.test.ts
// and tests/utils/{apexdocParse,apexdocDetect}.test.ts.
use dprint_plugin_apex::{
    Configuration,
    apexdoc::{ApexDoc, BlockKind, InlineKind},
    ast::{
        AccessMode, Ast, CaseLabel, ClauseKind, DeclarationKind as D, DmlKind, ExpressionKind,
        QueryKind, StatementKind, Syntax, TriggerEventKind, TypeKind,
    },
    format_text,
};

#[test]
fn class_members() {
    let src = "class Test { public Test(){} static { Integer x=1; } public class Inner{} public interface I{} public enum E{A,B} public String name{get;set;} public Integer count=0, size=1; @AuraEnabled public void run(){switch on x {when String s {break;} when else {break;}}} }";
    let ast = Ast::parse(src, "cls").unwrap();
    let class = ast.root().children().next().unwrap().declaration().unwrap();
    let members: Vec<_> = class.members().collect();
    assert_eq!(
        members.iter().map(|d| d.kind).collect::<Vec<_>>(),
        [
            D::Constructor,
            D::StaticInitializer,
            D::Class,
            D::Interface,
            D::Enum,
            D::Field,
            D::Field,
            D::Method
        ]
    );
    assert_eq!(
        members[4].members().last().unwrap().name().unwrap().text(),
        "B"
    );
    assert!(members[5].is_property());
    assert_eq!(
        members[5].members().next().unwrap().name().unwrap().text(),
        "get"
    );
    assert_eq!(
        members[6]
            .variables()
            .map(|v| (
                v.name().unwrap().text(),
                v.initializer().unwrap().syntax.text()
            ))
            .collect::<Vec<_>>(),
        [("count", "0"), ("size", "1")]
    );
    let run = members[7];
    assert_eq!(
        run.annotations().next().unwrap().name().unwrap().text(),
        "AuraEnabled"
    );
    let switch = run
        .body()
        .unwrap()
        .children()
        .next()
        .unwrap()
        .statement()
        .unwrap();
    assert_eq!(switch.kind, StatementKind::Switch);
    assert_eq!(switch.condition().unwrap().syntax.text(), "x");
}

#[test]
fn structured_docs_and_offsets() {
    let src = "/** Utilities */\r\nclass Math {\r\n/** Adds é.\r\n * @param a First\r\n * continued on next line\r\n * @param b Second\r\n * @return Sum\r\n * @throws ArithmeticException Overflow\r\n * @group Utilities Helper methods\r\n * @see Math#add(int, int) See also\r\n * @example {@code Integer result=add(5,3); }\r\n * @custom {@link Math#add(int, int) Add numbers}\r\n */ @AuraEnabled public Integer add(Integer a,Integer b){return a+b*2;} }";
    let ast = Ast::parse(src, "cls").unwrap();
    let class = ast.root().children().find_map(Syntax::declaration).unwrap();
    assert_eq!(class.doc().unwrap().description, "Utilities");
    let add = class.members().next().unwrap();
    assert_eq!(add.ty().unwrap().text(), "Integer");
    assert_eq!(add.parameters().count(), 2);
    let doc = add.doc().unwrap();
    assert_eq!(doc.description, "Adds é.");
    assert_eq!(&src[doc.range], doc.raw);
    assert_eq!(doc.tags.len(), 8);
    assert_eq!(doc.tags[0].description, "First\ncontinued on next line");
    assert_eq!(&src[doc.tags[1].subject_range.clone().unwrap()], "b");
    assert_eq!(doc.tags[3].subject, Some("ArithmeticException"));
    assert_eq!(doc.tags[4].subject, Some("Utilities Helper methods"));
    assert_eq!(doc.tags[5].subject, Some("Math#add(int, int)"));
    assert_eq!(doc.tags[7].kind, BlockKind::Custom);
    assert_eq!(doc.inline[0].code().unwrap().root().children().count(), 1);
    assert_eq!(
        doc.inline[1].link(),
        Some(("Math#add(int, int)", "Add numbers"))
    );
    assert_eq!(
        &src[doc.inline[1].range.clone()],
        "{@link Math#add(int, int) Add numbers}"
    );
    assert_eq!(
        ast.root()
            .at(src.find("Arithmetic").unwrap())
            .unwrap()
            .text(),
        doc.raw
    );
    let result = add
        .body()
        .unwrap()
        .children()
        .next()
        .unwrap()
        .statement()
        .unwrap()
        .expression()
        .unwrap();
    assert_eq!(result.operator(), Some("+"));
    assert_eq!(result.right().unwrap().operator(), Some("*"));
}

#[test]
fn doc_boundaries() {
    assert!(ApexDoc::parse("/* ordinary */").is_none());
    assert_eq!(ApexDoc::parse("/** */").unwrap().description, "");
    let doc=ApexDoc::parse("  /** {@hidden internal} {@literal don't {@code x}}\n * {@code\n * @param fake\n * }\n * @author Jane Doe\n * @since 1.2\n * @version 2\n * @deprecated See {@link \"My Label\"}\n * @param\n */").unwrap();
    assert_eq!(doc.inline.len(), 4);
    assert_eq!(doc.inline[1].kind, InlineKind::Literal);
    assert_eq!(doc.inline[3].link(), Some(("\"My Label\"", "")));
    assert_eq!(
        doc.tags.iter().map(|t| t.kind).collect::<Vec<_>>(),
        [
            BlockKind::Author,
            BlockKind::Since,
            BlockKind::Version,
            BlockKind::Deprecated,
            BlockKind::Param
        ]
    );
    assert!(doc.tags[4].subject.is_none());
    let ast = Ast::parse("class C {/** old */ // intervening\n void f(){} }", "cls").unwrap();
    assert!(
        ast.root()
            .children()
            .next()
            .unwrap()
            .declaration()
            .unwrap()
            .members()
            .next()
            .unwrap()
            .doc()
            .is_none()
    );
}

#[test]
fn query_views() {
    let ast = Ast::parse(
        "return [select Id from Account set options :builder.build()];",
        "apex",
    )
    .unwrap();
    let expr = ast
        .root()
        .children()
        .next()
        .unwrap()
        .statement()
        .unwrap()
        .expression()
        .unwrap();
    let query = expr.query().unwrap();
    assert_eq!(query.kind, QueryKind::Soql);
    let option = query.clauses().last().unwrap();
    assert_eq!(option.kind, ClauseKind::SetOptions);
    assert_eq!(
        option.bind().unwrap().expression().unwrap().kind,
        ExpressionKind::Call
    );
    let ast = Ast::parse(
        "select Id from Data__dll set options (dataspace=:tenant)",
        "soql",
    )
    .unwrap();
    let clause = ast
        .root()
        .children()
        .find_map(Syntax::query)
        .unwrap()
        .clauses()
        .last()
        .unwrap();
    let (key, value) = clause.options().next().unwrap();
    assert_eq!((key.text(), value.text()), ("dataspace", ":tenant"));
    assert!(clause.bind().is_none());
    let ast = Ast::parse("FIND :term RETURNING Account(Id)", "sosl").unwrap();
    let query = ast.root().children().find_map(Syntax::query).unwrap();
    assert_eq!(query.kind, QueryKind::Sosl);
    assert_eq!(
        query.clauses().next().unwrap().bind().unwrap().text(),
        "term"
    );
}

// Based on prettier-plugin-apex-imo/tests/__fixtures__/apexdoc-multiple-blocks.
#[test]
fn separate_examples_and_literal_text() {
    let src = "class Test {/** {@code List<String> a=new List<String>{'x','y'}; } */ void f(){} /** {@literal {@code Integer i=1; }} {@code Map<String,Integer> m=new Map<String,Integer>{'a'=>1,'b'=>2}; } */void g(){} }";
    let cfg = Configuration::default();
    let out = format_text(src, "cls", &cfg).unwrap();
    assert!(
        out.contains("'x',")
            && out.contains("'a' => 1,")
            && out.contains("{@literal {@code Integer i=1; }}"),
        "{out}"
    );
    assert_eq!(format_text(&out, "cls", &cfg).unwrap(), out);
}

#[test]
fn summit_link_labels_and_trailing_example_comment() {
    let doc=ApexDoc::parse(r#"/** See {@link Math#add(int, int) Add} and {@link "MyType"} or {@link <a href="https://x">Doc</a>}.
 * @example {@code Integer result = add(5, 3); // returns 8}
 */"#).unwrap();
    assert_eq!(doc.description, "See Add and MyType or Doc.");
    assert!(doc.inline.last().unwrap().code().is_some());
}

#[test]
fn named_units_and_anonymous_map() {
    // ts-summit-ast/tests/fixtures/vardecl.cls is a script.
    let src = "Map<String, String> MyStrings = new Map<String, String>{'a' => 'b', 'c' => 'd'.toUpperCase()};";
    assert!(Ast::parse(src, "cls").is_err());
    let ast = Ast::parse(src, "apex").unwrap();
    let var = ast.root().children().find_map(Syntax::declaration).unwrap();
    assert_eq!(var.name().unwrap().text(), "MyStrings");
    assert_eq!(var.ty().unwrap().text(), "Map<String, String>");
    assert!(Ast::parse("class Test{}", "trigger").is_err());
}

// The documented precedence puts relational comparisons above equality.
// Check every ordered pair in the audit, including the 20 Jorje differences.
#[test]
fn operator_grouping() {
    let levels = [
        "??",
        "||",
        "&&",
        "|",
        "^",
        "&",
        "== != === !== <> < > <= >=",
        "<< >> >>>",
        "+ -",
        "* /",
    ];
    let ops: Vec<_> = levels
        .iter()
        .enumerate()
        .flat_map(|(level, ops)| ops.split_whitespace().map(move |op| (level, op)))
        .collect();
    for &(i, first) in &ops {
        for &(j, second) in &ops {
            let src = format!("return a {first} b {second} c;");
            let ast = Ast::parse(&src, "apex").unwrap();
            let expr = ast
                .root()
                .children()
                .find_map(Syntax::statement)
                .unwrap()
                .expression()
                .unwrap();
            assert_eq!(
                expr.left().unwrap().kind == ExpressionKind::Binary,
                i >= j,
                "{src}"
            );
        }
    }
}

#[test]
fn branch_loop_and_exception_scopes() {
    let ast=Ast::parse("for (Account a : accounts) if(ok) update as user a; else delete a; try{run();}catch(DmlException e){throw e;}finally{cleanup();}","apex").unwrap();
    let mut stmts = ast.statements();
    let foreach = stmts.next().unwrap();
    let (ty, name) = foreach.loop_variable().unwrap();
    assert_eq!((ty.syntax.text(), name.text()), ("Account", "a"));
    assert_eq!(foreach.expression().unwrap().syntax.text(), "accounts");
    let branch = foreach.body().unwrap();
    assert_eq!(
        branch.condition().unwrap().operand().unwrap().syntax.text(),
        "ok"
    );
    let update = branch.body().unwrap().expression().unwrap().dml().unwrap();
    assert_eq!(update.target().unwrap().syntax.text(), "a");
    assert_eq!(update.access_mode(), Some(AccessMode::User));
    assert_eq!(
        branch
            .alternative()
            .unwrap()
            .expression()
            .unwrap()
            .dml()
            .unwrap()
            .kind,
        DmlKind::Delete
    );
    let attempt = stmts.next().unwrap();
    let (param, body) = attempt.catches().next().unwrap();
    assert_eq!(param.ty().unwrap().text(), "DmlException");
    assert_eq!(body.statements().next().unwrap().kind, StatementKind::Throw);
    assert_eq!(attempt.finally().unwrap().syntax.text(), "{cleanup();}");
}

#[test]
fn trigger_switch_patterns_and_dml() {
    let ast=Ast::parse("trigger T on Account(before insert,after update){switch on x {when Account a{upsert as system a Account.Id;} when 1,2{} when null{} when else{}}}","trigger").unwrap();
    let trigger = ast.declarations().next().unwrap();
    assert_eq!(trigger.trigger_target().unwrap().text(), "Account");
    assert_eq!(
        trigger.events().map(|e| e.kind).collect::<Vec<_>>(),
        [
            TriggerEventKind::BeforeInsert,
            TriggerEventKind::AfterUpdate
        ]
    );
    let switch = trigger.statements().next().unwrap();
    assert_eq!(switch.body().unwrap().kind, StatementKind::Block);
    let cases = switch.cases().collect::<Vec<_>>();
    let CaseLabel::Pattern { ty, name } = cases[0].label else {
        panic!()
    };
    assert_eq!((ty.syntax.text(), name.text()), ("Account", "a"));
    let upsert = cases[0]
        .body
        .statements()
        .next()
        .unwrap()
        .expression()
        .unwrap()
        .dml()
        .unwrap();
    assert_eq!(upsert.kind, DmlKind::Upsert);
    assert_eq!(upsert.upsert_key().unwrap().text(), "Account.Id");
    assert_eq!(upsert.access_mode(), Some(AccessMode::System));
    assert_eq!(
        cases[1]
            .values()
            .map(|e| e.syntax.text())
            .collect::<Vec<_>>(),
        ["1", "2"]
    );
    assert_eq!(cases[2].values().next().unwrap().syntax.text(), "null");
    assert!(matches!(cases[3].label, CaseLabel::Else));
}

#[test]
fn types_annotations_and_expressions() {
    let ast=Ast::parse("class C{@AuraEnabled(cacheable=true) public static Map<String,List<Account[]>> get(){return ok ? data?.values[0] : (Account)other;}}","cls").unwrap();
    let member = ast.declarations().next().unwrap().members().next().unwrap();
    let (key, val) = member
        .annotations()
        .next()
        .unwrap()
        .annotation_arguments()
        .next()
        .unwrap();
    assert_eq!(
        (key.unwrap().text(), val.syntax.text()),
        ("cacheable", "true")
    );
    assert_eq!(
        member.modifiers().map(Syntax::text).collect::<Vec<_>>(),
        ["public", "static"]
    );
    let ty = member.ty().unwrap().type_ref().unwrap();
    assert_eq!(ty.kind, TypeKind::Generic);
    let array = ty.arguments().last().unwrap().arguments().next().unwrap();
    assert_eq!(array.element().unwrap().syntax.text(), "Account");
    let (cond, yes, no) = member
        .statements()
        .next()
        .unwrap()
        .expression()
        .unwrap()
        .conditional()
        .unwrap();
    assert_eq!(cond.syntax.text(), "ok");
    let (field, index) = yes.indexed().unwrap();
    assert!(field.is_safe_navigation());
    assert_eq!(index.syntax.text(), "0");
    assert_eq!(no.type_ref().unwrap().syntax.text(), "Account");
    assert_eq!(no.operand().unwrap().syntax.text(), "other");
    let ast = Ast::parse("return new Map<String,Integer>{'a'=>1,'b'=>2};", "apex").unwrap();
    let map = ast.statements().next().unwrap().expression().unwrap();
    let (key, value) = map.entries().last().unwrap();
    assert_eq!(
        (key.unwrap().syntax.text(), value.syntax.text()),
        ("'b'", "2")
    );
}

#[test]
fn query_binds_stay_in_their_own_scope() {
    let src = "return [SELECT Id,(SELECT Id FROM Contacts WHERE Name=:term) FROM Account WHERE Id IN :ids AND OwnerId=:user.Id LIMIT :n SET OPTIONS :opts];";
    let ast = Ast::parse(src, "apex").unwrap();
    let query = ast
        .statements()
        .next()
        .unwrap()
        .expression()
        .unwrap()
        .query()
        .unwrap();
    assert_eq!(
        query.binds().map(Syntax::text).collect::<Vec<_>>(),
        ["ids", "user.Id", "n", "opts"]
    );
    let child = query.subqueries().next().unwrap();
    assert_eq!(
        child.binds().map(Syntax::text).collect::<Vec<_>>(),
        ["term"]
    );
    let filter = query
        .clauses()
        .find(|c| c.kind == ClauseKind::Where)
        .unwrap();
    assert_eq!(
        filter.binds().map(Syntax::text).collect::<Vec<_>>(),
        ["ids", "user.Id"]
    );
    assert!(filter.bind().is_none());
    let sosl = Ast::parse(
        "FIND :term RETURNING Account(Id WHERE Name=:key LIMIT :cap) WITH DIVISION=:/* name */settings.division",
        "sosl",
    )
    .unwrap();
    assert_eq!(
        sosl.query()
            .unwrap()
            .binds()
            .map(Syntax::text)
            .collect::<Vec<_>>(),
        ["term", "key", "cap", "settings.division"]
    );
    assert!(
        sosl.query()
            .unwrap()
            .clauses()
            .filter_map(|c| c.bind())
            .map(Syntax::text)
            .eq(["term", "settings.division"])
    );
}

#[test]
fn apexdoc_display_and_malformed_link_recovery() {
    let src = "class C {/**\r\n * @description Résumé of {@link C#go(String) go} with {@literal <T>}.\r\n * @param key See {@link Account Name} or {@code null}\r\n * @custom {@link broken\r\n * @return {@link Result valid result}\r\n * @custom Other\r\n */ String go(String key){return key;} }";
    let ast = Ast::parse(src, "cls").unwrap();
    let doc = ast
        .declarations()
        .next()
        .unwrap()
        .members()
        .next()
        .unwrap()
        .doc()
        .unwrap();
    assert_eq!(doc.description, "Résumé of go with <T>.");
    let param = doc.parameter("KEY").unwrap();
    assert_eq!(param.description, "See Name or null");
    assert_eq!(doc.inline_in(param.range.clone()).len(), 2);
    assert_eq!(doc.tags_of(BlockKind::Custom).count(), 2);
    let bad = doc.inline.iter().find(|t| !t.closed).unwrap();
    assert_eq!(&src[bad.range.clone()], "{@link broken");
    assert_eq!(
        doc.tags_of(BlockKind::Return).next().unwrap().description,
        "valid result"
    );
    let out = format_text(src, "cls", &Configuration::default()).unwrap();
    assert!(out.contains("{@link broken\n * @return"));
}

#[test]
fn query_predicates_and_search_results() {
    use dprint_plugin_apex::ast::PredicateKind;
    let ast=Ast::parse("SELECT Name, COUNT(Id) total FROM Account WHERE (Id IN :ids OR Name LIKE :prefix) AND Active__c=true GROUP BY Name HAVING COUNT(Id)>1","soql").unwrap();
    let q = ast.query().unwrap();
    let filter = q.clauses().find_map(|c| c.predicate()).unwrap();
    assert_eq!(filter.kind, PredicateKind::And);
    let nested = filter.terms().next().unwrap();
    assert_eq!(nested.kind, PredicateKind::Or);
    let (left, op, right) = nested.terms().last().unwrap().comparison().unwrap();
    assert_eq!(
        (left.text(), op.text(), right.text()),
        ("Name", "LIKE", ":prefix")
    );
    let having = q.clauses().find_map(|c| c.having()).unwrap();
    assert_eq!(
        having.predicate().unwrap().comparison().unwrap().0.text(),
        "COUNT(Id)"
    );
    let ast = Ast::parse(
        "FIND :term RETURNING Account(Id,Name,FORMAT(CreatedDate) shown WHERE Name=:key LIMIT :cap),Contact(Id)",
        "sosl",
    )
    .unwrap();
    let results = ast
        .query()
        .unwrap()
        .clauses()
        .flat_map(|c| c.returning())
        .collect::<Vec<_>>();
    assert_eq!(results[0].object.text(), "Account");
    assert_eq!(
        results[0].fields().map(Syntax::text).collect::<Vec<_>>(),
        ["Id", "Name", "FORMAT(CreatedDate) shown"]
    );
    assert_eq!(
        results[0]
            .fields()
            .last()
            .unwrap()
            .field("alias")
            .unwrap()
            .text(),
        "shown"
    );
    assert_eq!(
        results[0]
            .clauses()
            .flat_map(|c| c.binds())
            .map(Syntax::text)
            .collect::<Vec<_>>(),
        ["key", "cap"]
    );
    assert_eq!(results[1].object.text(), "Contact");
}

#[test]
fn loop_fields_and_positioned_errors() {
    let ast = Ast::parse("for (Integer i=0; i<10; i++) {run();}", "apex").unwrap();
    let loop_stmt = ast.statements().next().unwrap();
    assert_eq!(
        loop_stmt
            .initializers()
            .next()
            .unwrap()
            .declaration()
            .unwrap()
            .name()
            .unwrap()
            .text(),
        "i"
    );
    assert_eq!(
        loop_stmt
            .updates()
            .map(|e| e.syntax.text())
            .collect::<Vec<_>>(),
        ["i++"]
    );
    let invalid = "class Broken {";
    assert_eq!(
        Ast::parse(invalid, "cls").err(),
        format_text(invalid, "cls", &Configuration::default()).err()
    );
}

#[test]
fn assignment_variadics_and_nested_binds() {
    let ast = Ast::parse(
        "class A{void f(String... args){System.runAs(user,other){} return a ? b : c = d;}}",
        "cls",
    )
    .unwrap();
    let method = ast.declarations().next().unwrap().members().next().unwrap();
    assert!(method.parameters().next().unwrap().is_variadic());
    let mut body = method.statements();
    assert_eq!(body.next().unwrap().run_as_arguments().count(), 2);
    let assignment = body.next().unwrap().expression().unwrap();
    assert_eq!(assignment.kind, ExpressionKind::Assignment);
    assert!(assignment.left().unwrap().conditional().is_some());

    let ast=Ast::parse("SELECT Id,(SELECT Id FROM Contacts WHERE Id=:ids[0]) FROM Account WHERE Name LIKE :prefix+'%' LIMIT :limits.getMax()","soql").unwrap();
    let query = ast.query().unwrap();
    assert_eq!(query.binds().count(), 2);
    assert_eq!(
        query.all_binds().map(Syntax::text).collect::<Vec<_>>(),
        ["ids[0]", "prefix+'%'", "limits.getMax()"]
    );
    let ast = Ast::parse("FIND 'Ada' RETURNING ns.Account(Id)", "sosl").unwrap();
    assert_eq!(
        ast.query()
            .unwrap()
            .clauses()
            .flat_map(|c| c.returning())
            .next()
            .unwrap()
            .object
            .text(),
        "ns.Account"
    );
}

#[test]
fn apexdoc_group_and_inline_recovery() {
    let src = "/** See {@link broken then {@link Account Name}.\n * @group Account Query Helpers\n * Continued notes\n * @example {@code\n *   // } is text\n *   @isTest class Sample { String key='}'; }\n * }\n * @return Done\n */";
    let doc = ApexDoc::parse(src).unwrap();
    assert!(!doc.inline[0].closed);
    assert_eq!(doc.description, "See {@link broken then Name.");
    assert_eq!(doc.tags[0].subject, Some("Account Query Helpers"));
    assert_eq!(doc.tags[0].description, "Continued notes");
    assert_eq!(doc.tags.len(), 3);
    assert!(
        doc.inline
            .last()
            .unwrap()
            .content
            .contains("@isTest class Sample")
    );
}

#[test]
fn unclosed_examples_leave_following_block_tags_visible() {
    for kind in ["code", "literal", "link"] {
        let raw = format!("/** {{@{kind} broken\n * @param id Record\n * @return Done\n */");
        let doc = ApexDoc::parse(&raw).unwrap();
        assert!(!doc.inline[0].closed);
        assert_eq!(doc.parameter("id").unwrap().description, "Record");
        assert_eq!(doc.tags.last().unwrap().kind, BlockKind::Return);
    }
}

#[test]
fn multiline_example_ends_before_documented_braces() {
    for sample in [
        "Integer i=1; // result",
        "@IsTest class Sample {} // result",
    ] {
        let raw =
            format!("/** @example {{@code\n *   {sample}}}\n * @return The }} character\n */");
        let doc = ApexDoc::parse(&raw).unwrap();
        assert_eq!(doc.inline[0].content, sample);
        assert_eq!(doc.tags[1].kind, BlockKind::Return);
        assert_eq!(doc.tags[1].description, "The } character");
    }
}

#[test]
fn annotation_after_a_brace_in_a_comment_stays_inside_code() {
    let raw = "/** {@code // } is text\n * @IsTest class Sample {}\n * }\n * @see Sample\n */";
    let doc = ApexDoc::parse(raw).unwrap();
    assert!(doc.inline[0].content.contains("@IsTest class Sample"));
    assert_eq!(doc.tags.len(), 1);
    assert_eq!(doc.tags[0].kind, BlockKind::See);
}

#[test]
fn constructor_delegation_preserves_statement_order() {
    let src = "class Demo extends Base { Demo(){ this(1); } Demo(Integer n){ super(n, /*arg*/ f(n)); this.n=n; } }";
    let ast = Ast::parse(src, "cls").unwrap();
    let mut constructors = ast.declarations().next().unwrap().members();
    let first = constructors.next().unwrap();
    let mut second = constructors.next().unwrap().statements();
    let delegate = first.statements().next().unwrap();
    assert_eq!(delegate.kind, StatementKind::ConstructorInvocation);
    assert_eq!(delegate.constructor_target().unwrap().syntax.text(), "this");
    assert_eq!(
        delegate
            .constructor_arguments()
            .next()
            .unwrap()
            .syntax
            .text(),
        "1"
    );
    let parent = second.next().unwrap();
    assert_eq!(parent.constructor_target().unwrap().syntax.text(), "super");
    assert_eq!(
        parent
            .constructor_arguments()
            .map(|arg| arg.syntax.text())
            .collect::<Vec<_>>(),
        ["n", "f(n)"]
    );
    assert_eq!(second.next().unwrap().syntax.text(), "this.n=n;");
}

#[test]
fn predicate_binds_respect_query_and_apex_boundaries() {
    let src = "SELECT Id FROM Account WHERE Id IN (SELECT OwnerId FROM Contact WHERE Name=:child) AND Name=:/* note */f([SELECT Name FROM User WHERE Id=:uid]) LIMIT :/* cap */n";
    let ast = Ast::parse(src, "soql").unwrap();
    let query = ast.query().unwrap();
    let predicate = query.clauses().find_map(|c| c.predicate()).unwrap();
    let call = "f([SELECT Name FROM User WHERE Id=:uid])";
    assert_eq!(
        predicate.binds().map(Syntax::text).collect::<Vec<_>>(),
        [call]
    );
    assert_eq!(predicate.terms().next().unwrap().binds().count(), 0);
    assert_eq!(
        query.binds().map(Syntax::text).collect::<Vec<_>>(),
        [call, "n"]
    );
    assert_eq!(
        query.all_binds().map(Syntax::text).collect::<Vec<_>>(),
        ["child", call, "uid", "n"]
    );
    assert_eq!(query.subqueries().count(), 1);
    assert_eq!(query.clauses().last().unwrap().bind().unwrap().text(), "n");
}

#[test]
fn class_initializers_and_property_bodies() {
    let src = "class C { { x = 1; } static { y = 2; } Integer x { get { return z; } set { z = value; } } }";
    let ast = Ast::parse(src, "cls").unwrap();
    let class = ast.declarations().next().unwrap();
    let members: Vec<_> = class.members().collect();
    assert_eq!(members.len(), 3);
    assert_eq!(members[0].kind, D::InstanceInitializer);
    assert_eq!(
        members[0].statements().next().unwrap().syntax.text(),
        "x = 1;"
    );
    assert_eq!(members[1].kind, D::StaticInitializer);
    assert_eq!(
        members[1].statements().next().unwrap().syntax.text(),
        "y = 2;"
    );
    assert_eq!(
        members[2]
            .members()
            .map(|a| a.statements().next().unwrap().syntax.text())
            .collect::<Vec<_>>(),
        ["return z;", "z = value;"]
    );
}

#[test]
fn visit_stays_within_the_selected_subtree_in_preorder() {
    let ast = Ast::parse("f(1, /* skip */ g(2)); h();", "apex").unwrap();
    let call = ast.statements().next().unwrap().expression().unwrap();
    let mut visited = Vec::new();
    call.syntax.visit(|node| visited.push(node.text()));
    assert_eq!(
        visited,
        [
            "f(1, /* skip */ g(2))",
            "f",
            "(1, /* skip */ g(2))",
            "1",
            "g(2)",
            "g",
            "(2)",
            "2"
        ]
    );
}

#[test]
fn apexdoc_mixed_line_endings_preserve_source_ranges() {
    let raw = "/** Résumé\r * @group API Helpers\r * More\r\n * @example {@code // note\r * Integer n=1; }\r * @param key Record\n * @return Done\r */";
    let doc = ApexDoc::parse(raw).unwrap();
    assert_eq!(doc.description, "Résumé");
    assert_eq!(doc.tags[0].subject, Some("API Helpers"));
    assert_eq!(doc.tags[0].description, "More");
    assert_eq!(doc.inline[0].content, "// note\nInteger n=1;");
    assert!(doc.inline[0].closed);
    let key = doc.parameter("key").unwrap();
    assert_eq!(&raw[key.subject_range.clone().unwrap()], "key");
    assert_eq!(&raw[key.range.clone()], "@param key Record");
    assert_eq!(doc.tags.last().unwrap().description, "Done");
}

#[test]
fn class_literals_expose_their_referenced_types() {
    let src = "useType(Account.class, ns.Outer.Inner.CLASS, List<String>.class, Integer[].class, obj.className);";
    let ast = Ast::parse(src, "apex").unwrap();
    let call = ast.statements().next().unwrap().expression().unwrap();
    let mut args = call.arguments();
    for name in ["Account", "ns.Outer.Inner", "List<String>", "Integer[]"] {
        let literal = args.next().unwrap();
        assert_eq!(literal.kind, ExpressionKind::Literal);
        assert_eq!(literal.type_ref().unwrap().syntax.text(), name);
    }
    assert_eq!(args.next().unwrap().kind, ExpressionKind::Field);
}

#[test]
fn subscripts_after_array_creation_are_indexes() {
    let src = "return new Foo<Id>[rows.size()][/* index */ cols + 1][0];";
    let ast = Ast::parse(src, "apex").unwrap();
    let expr = ast.statements().next().unwrap().expression().unwrap();
    let (row, col) = expr.indexed().unwrap();
    assert_eq!(col.syntax.text(), "0");
    let (list, index) = row.indexed().unwrap();
    assert_eq!(index.syntax.text(), "cols + 1");
    let mut sizes = list.array_dimensions();
    assert_eq!(sizes.next().flatten().unwrap().syntax.text(), "rows.size()");
    assert!(sizes.next().is_none());

    for invalid in ["return new Integer[5][];", "return new Integer[5][][];"] {
        assert!(Ast::parse(invalid, "apex").is_err(), "{invalid}");
    }
}

#[test]
fn array_dimensions_and_values_are_distinct() {
    let src = "Integer[] a = new Integer[rows.size()]; Integer[] b = new Integer[]{1,2,3}; Integer[/* [ */][] c = new Integer[][]{1,2};";
    let ast = Ast::parse(src, "apex").unwrap();
    let mut locals = ast.statements().map(|s| s.syntax.declaration().unwrap());
    for (expected, values) in [
        (vec![Some("rows.size()")], 0),
        (vec![None], 3),
        (vec![None, None], 2),
    ] {
        let local = locals.next().unwrap();
        assert_eq!(
            local.ty().unwrap().type_ref().unwrap().array_rank(),
            expected.len()
        );
        let new = local.variables().next().unwrap().initializer().unwrap();
        assert_eq!(
            new.array_dimensions()
                .map(|size| size.map(|e| e.syntax.text()))
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(new.entries().count(), values);
    }
}

#[test]
fn apexdoc_subjects_can_start_on_continuation_lines() {
    let raw = "  /** Résumé\r\n * @param\r\n *\r\n *   key Lookup\n * @throws\r * QueryException Missing\n * @group\n * Account Helpers\n * Notes\n * @see\n * C#run(String, Integer) Details\n * @param\n * @return Done\n */";
    let doc = ApexDoc::parse(raw).unwrap();
    for (tag, (subject, description)) in doc.tags.iter().zip([
        ("key", "Lookup"),
        ("QueryException", "Missing"),
        ("Account Helpers", "Notes"),
        ("C#run(String, Integer)", "Details"),
    ]) {
        assert_eq!(tag.subject, Some(subject));
        assert_eq!(&raw[tag.subject_range.clone().unwrap()], subject);
        assert_eq!(tag.description, description);
    }
    assert_eq!(doc.tags[4].subject, None);
    assert_eq!(doc.tags[5].description, "Done");
}

#[test]
fn multiline_see_targets_keep_source_ranges_and_stop_at_the_next_tag() {
    let raw = "  /** Résumé\r\n * @see\r\n * Api#run(Map<Id,\r\n * String>, Integer) Details\r\n * @see <a href=\"https://example.org\">More\n * info</a> Notes\n * @see Bad#run(\n * @return Later)\n */";
    let doc = ApexDoc::parse(raw).unwrap();
    for (tag, (target, description)) in doc.tags.iter().zip([
        ("Api#run(Map<Id,\r\n * String>, Integer)", "Details"),
        ("<a href=\"https://example.org\">More\n * info</a>", "Notes"),
    ]) {
        assert_eq!(tag.subject, Some(target));
        assert_eq!(&raw[tag.subject_range.clone().unwrap()], target);
        assert_eq!(tag.description, description);
    }
    assert_eq!(doc.tags[2].subject, None);
    assert_eq!(doc.tags[3].description, "Later)");
}

#[test]
fn apexdoc_link_text_can_describe_braces() {
    let raw = r#"/** Résumé {@link "Close } here"} or {@link <a href="https://example.org">Open { here</a>}.
 * @see Other
 */"#;
    let doc = ApexDoc::parse(raw).unwrap();
    assert_eq!(doc.description, "Résumé Close } here or Open { here.");
    assert_eq!(
        &raw[doc.inline[0].range.clone()],
        r#"{@link "Close } here"}"#
    );
    assert_eq!(doc.inline[1].display_text(), Some("Open { here"));
    assert_eq!(doc.tags[0].subject, Some("Other"));
}

#[test]
fn apexdoc_anchor_attributes_can_start_after_a_line_break_or_tab() {
    let raw = "/** See {@link <a\r\n * href=\"https://example.org\">Read more</a>}.\n * @see <a\thref=\"https://example.org\">Other page</a> Details\n */";
    let doc = ApexDoc::parse(raw).unwrap();
    assert_eq!(doc.description, "See Read more.");
    assert_eq!(
        doc.tags[0].subject,
        Some("<a\thref=\"https://example.org\">Other page</a>")
    );
    assert_eq!(doc.tags[0].description, "Details");
}

#[test]
fn apexdoc_links_skip_quoted_angle_brackets_when_finding_the_label() {
    let raw = r#"/** {@link <a href="https://example.org" title="A > B">Read more</a>}
 * {@link <a title='A "quote" > B' href="/docs">Résumé <b>here</b></a>} */"#;
    let doc = ApexDoc::parse(raw).unwrap();
    assert_eq!(doc.inline[0].display_text(), Some("Read more"));
    assert_eq!(doc.inline[1].display_text(), Some("Résumé <b>here</b>"));
}

#[test]
fn properties_have_one_uninitialized_declarator() {
    let src = "class C { Integer a, b=1; public Integer[] items /* values */ {get; private set;} Integer x {set;} Integer y {get;} }";
    let ast = Ast::parse(src, "cls").unwrap();
    let mut members = ast.declarations().next().unwrap().members();
    let field = members.next().unwrap();
    assert_eq!(field.variables().count(), 2);
    assert!(field.variables().last().unwrap().initializer().is_some());
    for name in ["items", "x", "y"] {
        let property = members.next().unwrap();
        assert!(property.is_property());
        assert_eq!(property.name().unwrap().text(), name);
        assert_eq!(property.variables().count(), 1);
    }
    for invalid in [
        "Integer x, y {get;set;}",
        "Integer x=1 {get;}",
        "Integer x {set;} = 1;",
    ] {
        let src = format!("class C {{ {invalid} }}");
        assert!(Ast::parse(&src, "cls").is_err(), "{src}");
    }
}

#[test]
fn array_brackets_belong_to_method_types() {
    for src in [
        "class C { Integer[][] f(Integer[] a) {return null;} }",
        "interface I { Integer[][] f(Integer[] a); }",
    ] {
        let ast = Ast::parse(src, "cls").unwrap();
        let method = ast.declarations().next().unwrap().members().next().unwrap();
        assert_eq!(method.ty().unwrap().type_ref().unwrap().array_rank(), 2);
        let arg = method.parameters().next().unwrap();
        assert_eq!(arg.ty().unwrap().type_ref().unwrap().array_rank(), 1);
    }
    for src in [
        "class C { Integer f()[] {return null;} }",
        "interface I { Integer f()[]; }",
        "class C { Integer[] f() /* extra */ [] {return null;} }",
        "class C { Integer f(Integer a[]) {return null;} }",
    ] {
        assert!(Ast::parse(src, "cls").is_err(), "{src}");
    }
}

#[test]
fn soql_grouping_preserves_expression_order_and_excludes_having() {
    use dprint_plugin_apex::ast::GroupingKind;
    let fields = "a.Industry, /* year */ CALENDAR_YEAR(convertTimezone(CreatedDate))";
    for (body, expected) in [
        (fields.to_owned(), GroupingKind::Plain),
        (format!("rollup({fields})"), GroupingKind::Rollup),
        (format!("CuBe({fields})"), GroupingKind::Cube),
    ] {
        let src = format!(
            "SELECT COUNT(Id) FROM Account a GROUP BY /* keys */ {body} HAVING COUNT(Id)>:min"
        );
        let ast = Ast::parse(&src, "soql").unwrap();
        let mut clauses = ast.query().unwrap().clauses();
        assert!(clauses.next().unwrap().grouping().is_none());
        let group = clauses.find(|c| c.kind == ClauseKind::GroupBy).unwrap();
        let (kind, items) = group.grouping().unwrap();
        assert_eq!(kind, expected);
        assert!(
            items
                .map(Syntax::text)
                .eq(["a.Industry", "CALENDAR_YEAR(convertTimezone(CreatedDate))"])
        );
        assert_eq!(
            group.having().unwrap().binds().next().unwrap().text(),
            "min"
        );
    }
}

#[test]
fn order_by_keys_keep_explicit_modifiers_and_query_scope() {
    use dprint_plugin_apex::ast::{
        NullPlacement::{First, Last},
        SortDirection::{Asc, Desc},
    };
    let src = "select Id,(select Id from Contacts order by Email) from Account a order by a.Name dEsC nulls /* placement */ first, CreatedDate, Id nulls last, CALENDAR_YEAR(CreatedDate) asc";
    let ast = Ast::parse(src, "soql").unwrap();
    let mut keys = ast
        .query()
        .unwrap()
        .clauses()
        .flat_map(|c| c.sort_keys())
        .peekable();
    assert_eq!(
        keys.peek().unwrap().syntax.text(),
        "a.Name dEsC nulls /* placement */ first"
    );
    assert!(
        keys.map(|k| (k.expression.text(), k.direction, k.nulls))
            .eq([
                ("a.Name", Some(Desc), Some(First)),
                ("CreatedDate", None, None),
                ("Id", None, Some(Last)),
                ("CALENDAR_YEAR(CreatedDate)", Some(Asc), None),
            ])
    );
    let ast = Ast::parse(
        "FIND 'a' RETURNING Account(Id ORDER BY Id DESC NULLS LAST)",
        "sosl",
    )
    .unwrap();
    let key = ast
        .query()
        .unwrap()
        .clauses()
        .flat_map(|c| c.returning())
        .flat_map(|r| r.clauses())
        .flat_map(|c| c.sort_keys())
        .next()
        .unwrap();
    assert_eq!((key.direction, key.nulls), (Some(Desc), Some(Last)));
}

#[test]
fn knowledge_updates_preserve_order_and_ranges() {
    use dprint_plugin_apex::ast::QueryUpdate::{Tracking, ViewStat};
    for (ext, base) in [
        ("sosl", "FIND 'é' RETURNING Knowledge__kav(Id)"),
        ("soql", "SELECT Id FROM Knowledge__kav"),
    ] {
        let src = format!("{base} LIMIT 10 UPDATE viewStat, /* note */ TRACKING, tracking");
        let ast = Ast::parse(&src, ext).unwrap();
        let updates = ast.query().unwrap().clauses().flat_map(|c| c.updates());
        assert!(updates.map(|(kind, item)| (kind, &src[item.range()])).eq([
            (ViewStat, "viewStat"),
            (Tracking, "TRACKING"),
            (Tracking, "tracking")
        ]));
    }
}

#[test]
fn category_filters_keep_groups_and_lists_separate() {
    use dprint_plugin_apex::ast::CategoryOperator::*;
    for (ext, query) in [
        ("soql", "SELECT Id FROM FAQ__kav"),
        ("sosl", "FIND 'é' RETURNING FAQ__kav(Id)"),
    ] {
        let src = format!(
            "{query} WITH DATA /* note */ CATEGORY Geo__c aT (US__c, /* next */ UK__c) AND Topic__c ABOVE FAQ__c AND Geo__c BELOW EU__c AND Team__c ABOVE_OR_BELOW All__c"
        );
        let ast = Ast::parse(&src, ext).unwrap();
        let mut filters = ast
            .query()
            .unwrap()
            .clauses()
            .flat_map(|c| c.category_filters());
        let first = filters.next().unwrap();
        assert_eq!((first.group.text(), first.operator), ("Geo__c", At));
        assert!(
            first
                .categories()
                .map(|c| &src[c.range()])
                .eq(["US__c", "UK__c"])
        );
        assert!(
            filters
                .map(|f| (
                    f.group.text(),
                    f.operator,
                    f.categories().next().unwrap().text()
                ))
                .eq([
                    ("Topic__c", Above, "FAQ__c"),
                    ("Geo__c", Below, "EU__c"),
                    ("Team__c", AboveOrBelow, "All__c")
                ])
        );
    }
}

#[test]
fn with_bind_skips_list_members_and_literals() {
    for (ext, query, expected) in [
        (
            "soql",
            "SELECT Id FROM Account WITH Division=:div",
            Some("div"),
        ),
        (
            "soql",
            "SELECT Id FROM Account WITH UserId=:users[0]",
            Some("users[0]"),
        ),
        ("sosl", "FIND :term WITH DIVISION='West'", None),
        ("sosl", "FIND :term WITH Foo IN (:member)", None),
    ] {
        let ast = Ast::parse(query, ext).unwrap();
        let clause = ast
            .query()
            .unwrap()
            .clauses()
            .find(|c| c.kind == ClauseKind::With)
            .unwrap();
        assert_eq!(clause.bind().map(Syntax::text), expected, "{query}");
    }
}

#[test]
fn switch_pattern_bindings_follow_apex_declaration_rules() {
    for ty in ["Account", "Schema.Account"] {
        for binding in ["set", "WITH", "bind", "returning", "class", "select"] {
            let source = format!("switch on x {{ when {ty} /* bind */ {binding} {{}} }}");
            let parsed = Ast::parse(&source, "apex");
            if matches!(binding, "class" | "select") {
                assert!(parsed.is_err(), "{source}");
                continue;
            }
            let ast = parsed.unwrap();
            let case = ast.statements().next().unwrap().cases().next().unwrap();
            let CaseLabel::Pattern { ty: pattern, name } = case.label else {
                panic!("{source}");
            };
            assert_eq!((pattern.syntax.text(), name.text()), (ty, binding));
        }
    }
}

#[test]
fn continued_apexdoc_links_preserve_braces_and_source_offsets() {
    for (target, label) in [
        (r#""Close } here""#, "Close } here"),
        (r#"<a href="/docs">Open { here</a>"#, "Open { here"),
    ] {
        let link = format!("{{@link\r\n *\r\n * {target}}}");
        let raw = format!("/** Résumé {link}.\n * @see Other\n */");
        let doc = ApexDoc::parse(&raw).unwrap();
        assert_eq!(&raw[doc.inline[0].range.clone()], link);
        assert_eq!(doc.inline[0].display_text(), Some(label));
        assert_eq!(doc.tags[0].subject, Some("Other"));
        let cfg = Configuration::default();
        let out = format_text(&raw, "apex", &cfg).unwrap();
        assert_eq!(format_text(&out, "apex", &cfg).unwrap(), out);
    }
}

#[test]
fn apexdoc_examples_keep_multiline_string_contents_inside_code() {
    for line in [
        "don't close }",
        "don't open {",
        "don't parse {@link Other}",
        "don't // }",
    ] {
        let raw = format!(
            "/** Example\n * {{@code\n * String s='''\n * {line}\n * @param literal\n * ''';\n * }}\n * @return Done\n */"
        );
        let doc = ApexDoc::parse(&raw).unwrap();
        assert_eq!(doc.inline.len(), 1);
        assert!(doc.inline[0].closed);
        assert_eq!(
            doc.inline[0].content,
            format!("String s='''\n{line}\n@param literal\n''';")
        );
        assert_eq!(doc.tags.len(), 1);
        assert_eq!(doc.tags[0].kind, BlockKind::Return);
        let cfg = Configuration::default();
        let out = format_text(&raw, "apex", &cfg).unwrap();
        assert!(out.contains(line));
        assert_eq!(format_text(&out, "apex", &cfg).unwrap(), out);
    }
}
