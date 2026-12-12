# Salesforce grammars

These source files are adapted from [tree-sitter-sfapex 3.0.2](https://crates.io/crates/tree-sitter-sfapex/3.0.2), under the [MIT license](../THIRD_PARTY_NOTICES.md#tree-sitter-sfapex). They were copied from the published crate. Keep the upstream attribution when updating them.

[build.rs](../build.rs) evaluates the grammar definitions with Tree-sitter’s embedded JavaScript engine and compiles the generated C parser for the Cargo target. Generated files stay under Cargo’s output directory. The JavaScript engine runs only at build time.

* [SOQL](common/soql-grammar.js) defines clauses, expressions, literals and option lists. Each `query_option` has `name` and `value` fields. Both standalone and embedded binds use the Apex expression grammar, including indexing, method calls and safe navigation. A bound options object and a parenthesized option list are distinct syntax nodes.
* [SOSL](common/sosl-grammar.js) shares the SOQL expression and filtering rules. All three languages share one parser. [File validation](../src/syntax.rs) checks the query kind against the extension after parsing, including files with leading comments.
* [Apex](apex/grammar.js) imports the query rules and supplies Apex expressions. Dynamic precedence resolves ambiguous anonymous generic declarations. Qualified declarations and constructors support Salesforce’s generated class names. Rust checks reserved names in context, duplicate accessors, subquery clauses and file kinds during the existing nesting check.

Other local extensions include aliases on relationship subqueries, compact time-zone offsets, calculated comparisons, repeated WITH flags, trailing BIND clauses, time literals, FORMULA filters, WITH values and tuples and parenthesized list-view IDs. Some of these forms are accepted by development tools even where the Salesforce runtime imposes more restrictions.

Use `cargo test --test references` to check syntax, byte ranges and formatting stability. Rebuild with `./scripts/build.sh` and run `./scripts/smoke.sh` to exercise both hosts. See the [reference guide](../docs/references.md) for the Salesforce syntax sources.
