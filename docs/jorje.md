# Jorje compatibility audit

See the [13 December review](jorje-gaps.md) for subsequent findings, including the [ApexDoc comparison](apexdoc-review.md).

12 December 2026 · Apex API 68.0 · plugin 0.1.0

See the [expanded compatibility review](jorje-review.md) for additional probes, formatter refusals, AST differences and ApexDoc findings.

## Follow-up

The tables below describe the original audit. The updated grammar accepts all 61 positive cases in the pinned sample, including the 23 previously missed forms. It rejects 11 negative cases. The six intentional extensions cover qualified Salesforce stubs, Data 360 option lists and brace-delimited API searches. The plugin now matches Jorje on all 484 operator pairs, grouping equality and relational operators at the same level. Explicit parentheses are preserved.

[Regression tests](../tests/references.rs) check acceptance and formatting stability using the recorded results without running Java. The [expanded replay](jorje-review.md) reparsed the formatted output with Jorje, including all 499 jointly accepted sibling fixtures and 2,263 jointly accepted standard-library stubs.

The [typed syntax views](../src/ast.rs) attach [structured ApexDoc](../src/apexdoc.rs) to declarations. Lint reports documentation mismatches, before-undelete triggers and price-book lists. The latter two forms remain parseable for formatting.

## What was compared

I downloaded the [Salesforce Apex extension JAR at revision 929e233](https://github.com/forcedotcom/salesforcedx-vscode/blob/929e233fddfda74ce532eacfe2b6f465df37af40/packages/salesforcedx-vscode-apex/jars/apex-jorje-lsp.jar). Its SHA-256 matched the locally installed Salesforce Apex extension 68.18.1. Maven metadata identifies the parser as `264.0-SNAPSHOT`. The default source version reported by Jorje was 68.0.

```text
4477f6c5e4c79bb7fe13e77cbcd77b25e0d4f5b730a7b4036b1031c274221d55
```

I inspected the Java signatures, generated ANTLR rule references and bytecode with `javap`. Then I ran the parser against the same source as the native plugin. The Java adapter collects lexer and parser failures, including internal errors. It uses these modes.

| Input | Salesforce entry point |
| --- | --- |
| Classes and triggers | ParserEngine NAMED with comment collection and the new query parser |
| Anonymous Apex | ParserEngine ANONYMOUS with the same settings |
| SOQL and SOSL | ApexLexer in query mode, ApexParser with the new SOQL parser enabled, then soqlQueryEOF or soslEOF |
| Operator pairs | ApexParser.expression with end-of-input verification |
| Documentation | ApexDocParser.parse with a sample comment |

Jorje’s query entry points implement its own dialect. API queries can use different syntax. The tests run locally and do not perform type checking, execute queries or deploy Apex.

## Original findings by priority

### 1. Support both query option forms

Jorje’s `soqlSetOptionsClause` consumes SET, an identifier and a colon expression. Its result has an identifier and one bound expression. The plugin’s [query grammar](../grammar/common/soql-grammar.js) expects a parenthesised list of assignments instead.

| Input after FROM | Jorje | Plugin |
| --- | --- | --- |
| `Sample__dll SET OPTIONS :opts` | Accept | Reject |
| `Sample__dll SET OPTIONS :builder.build()` inside Apex | Accept | Reject |
| `Sample__dll SET OPTIONS (dataspace = 'default')` | Reject | Accept |
| `Sample__dll SET OPTIONS (dataspace = :tenant)` inside Apex | Reject | Accept |
| `Sample__dll SET OPTIONS ()` | Reject | Reject |

Salesforce’s [Database.QueryOptions reference](https://developer.salesforce.com/docs/platform/apex-ref/references/apex-ref/apex-class-database-queryoptions.html) documents the bound object. The [SOQL SET OPTIONS reference](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-soql-select-set-options.html) covers the Data 360 options. Keep the assignment list and add a separate bound expression after OPTIONS. Distinguish a bind for the whole clause from a bind for an individual value.

### 2. Cover more query expressions

The [targeted cases](../scripts/jorje/cases.tsv) include exact inputs for these Jorje-only parses.

| Construct | Smallest useful example or case label |
| --- | --- |
| Time literals without a date | `WHERE Start__c = 12:30:00.000Z` and `12:30:00Z` |
| Formula predicate | `WHERE FORMULA('AnnualRevenue > 0') = true`. Salesforce describes this as a [pilot feature](https://developer.salesforce.com/blogs/2026/06/simplify-your-soql-queries-using-soql-formula-in-where). |
| TYPEOF alias | `TYPEOF What WHEN Account THEN Name END target` |
| Standalone binds | `WHERE Id IN :ids`, `LIMIT :numRows`, `OFFSET :startAt` |
| Additional clauses | `ALL ROWS` in the direct SOQL parser, trailing BIND, WITH values and tuples |
| SOSL | Quoted terms in the direct parser, additional WITH flags and BIND after a returning-object limit |

Keep brace-delimited SOSL for [API searches](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-sosl-find.html). The direct Jorje parser accepts quoted search terms and rejects braces. An embedded quoted search already works in both parsers.

### 3. Separate parser permissiveness from deployability

* Jorje accepts `before undelete`, a qualified trigger target and a legacy `bulk` trigger form. It also accepts `WITH PricebookId IN (...)`. Salesforce’s [PricebookId reference](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-sosl-with-pricebook-id.html) describes a single price book. Decide separately which forms the formatter should preserve and which deserve diagnostics.
* The plugin accepts multiple top-level classes, loose statements and bare methods in `.cls` files. Jorje’s named parser rejects them. Consider validating the top-level unit by extension while retaining anonymous scripts and partial examples.
* The plugin accepts `10 % 3` and nonliteral annotation values such as `@IsTest(SeeAllData=FLAG)`. Jorje rejected both. Qualified declarations such as `global class Outer.Inner {}` are a deliberate plugin extension for generated stubs.

### 4. Protect operator grouping

I tested all 484 ordered pairs of 22 binary operators using `a op1 b op2 c`. Both parsers consumed all expressions. **464 grouped alike and 20 differed.** Every difference has an equality operator (`==`, `!=`, `===`, `!==`, `<>`) followed by a relational operator (`<`, `>`, `<=`, `>=`).

For `a == b < c`, Jorje returned `(a == b) < c` and the plugin returned `a == (b < c)`. The original plugin followed the precedence published for `==` and `<` in Salesforce’s [operator table](https://developer.salesforce.com/docs/platform/apex-dev/references/apex-dev/langcon-apex-expressions-operators-precedence.html). Treat this as a difference to investigate before implementing any parenthesis-removal rule. The test compares structure, without assuming these synthetic operands are well typed.

### 5. Model ApexDoc separately

Jorje has a dedicated documentation parser. The sample produced a description with the link resolved to display text, a named parameter with its description, a return description, a typed throws entry, a group and a custom tag. Inspection also found getters for examples, author, version, deprecation and introduction version.

[Our ApexDoc code](../src/apexdoc.rs) extracts parameter names with byte ranges and formats code examples. Other tags remain text. A useful extension would be a separate documentation tree attached to declaration ranges, preserving raw text as well as parsed tags. This would support checks for parameter order, duplicate entries, inappropriate returns and malformed inline links. See [Salesforce’s tag specification](https://developer.salesforce.com/docs/platform/apex-dev/references/apex-dev/apex-doc-format.html).

## Results and limits

| Sample | Both accept | Jorje only | Plugin only | Both reject | Inconclusive |
| --- | ---: | ---: | ---: | ---: | ---: |
| 78 deliberately selected probes | 38 | 23 | 14 | 3 | 0 |
| 530 local fixture files | 495 | 4 | 24 | 3 | 4 |
| 2,922 standard-library stubs in the JAR | 2,263 | 0 | 625 | 34 | 0 |

**All 2,796 jointly accepted inputs still parsed in Jorje after formatting.** This checks syntax acceptance. It cannot establish semantic equivalence. The plugin also reparses its own output and checks its own tree structure and literals. The operator experiment above independently compares grouping.

The counts include snapshots, partial files and generated stubs. They are unsuitable as a percentage estimate of real-world language coverage. The four Jorje-only fixture files are two source/snapshot pairs containing `before undelete` and a price-book list. Four malformed annotation examples triggered internal Jorje errors. Some samples labelled `.cls` contain anonymous code. The harness respects the filename, which explains part of the plugin-only column.

## Reproduce

Use a JDK 17 or newer, Python 3 and the normal Rust development toolchain. The [driver](../scripts/jorje/compare.py) downloads the pinned JAR to the ignored `target/jorje` directory, verifies its digest, and compiles the [Java adapter](../scripts/jorje/JorjeProbe.java) and [native probe](../examples/probe.rs). No samples are uploaded. The JAR is excluded from the plugin and its normal build.

```sh
python3 scripts/jorje/compare.py
python3 scripts/jorje/compare.py --operators
python3 scripts/jorje/compare.py --apexdoc
python3 scripts/jorje/compare.py --library
python3 scripts/jorje/compare.py path/to/classes path/to/triggers
```

The comparison commands emit one JSON record per case on stdout and a summary on stderr. A Jorje parse regression or an inconclusive file yields a nonzero exit code. The fixture run used these optional sibling directories and produced four inconclusive files.

```sh
python3 scripts/jorje/compare.py \
  ../prettier-plugin-apex/packages/prettier-plugin-apex/tests \
  ../prettier-plugin-apex-imo/tests/__fixtures__ \
  ../ts-summit-ast/tests
```

## Why embed Tree-sitter?

[Tree-sitter](https://tree-sitter.github.io/tree-sitter/) generates parsers from grammar rules and supplies a small runtime to run them. Here [build.rs](../build.rs) generates one C parser from [the local grammars](../grammar/README.md). It is linked with the runtime and Rust plugin into one Wasm file. The JavaScript engine that evaluates the grammar definitions stays on the build machine.

For `WHERE Id IN :ids`, the tree has a field, an operator and a bind whose children include the colon and the Apex identifier. A formatter can therefore print `:ids` differently from the colon in `LAST_N_DAYS:7`. The tree retains punctuation and comments, and byte ranges let the printer recover exact spellings and intervening whitespace from the original text. The formatter and lint rules live in this project.

The module imports only `dprint.host_has_cancelled`. It can run in either host with no JVM, parser subprocess or network access. The trade-off is maintaining the grammar and carrying the parsing tables inside the Wasm. Tree-sitter can update a tree incrementally, but the current plugin parses fresh on each request and reparses changed output as a safeguard.
