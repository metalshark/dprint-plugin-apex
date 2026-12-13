# Jorje 68.0 follow-up review

See the [13 December review](jorje-gaps.md) for subsequent findings, including the [ApexDoc comparison](apexdoc-review.md).

12 December 2026 · [Pinned JAR and original audit](jorje.md) · [Additional probes](../scripts/jorje/review.py)

The [comparison driver](../scripts/jorje/compare.py) checks the input, reparses formatted output with Jorje and checks that a second formatting pass is identical. All 484 operator pairs now have the same grouping. All 1,197 name probes and 44 edge cases agree. The two extra acceptances in the syntax suite exercise the same Data 360 option list in standalone and embedded SOQL.

## Implementation and compatibility

* **Formatting and comments.** Adjacent unary signs retain a separator when joining them would create an increment or decrement. Compound keywords use separate tokens, so comments in `ORDER /*note*/ BY`, trigger events and sharing modifiers stay attached. Modifiers containing comments keep their order. Changed files still pass through the syntax and literal comparison.
* **Contextual names.** The [validator](../src/syntax.rs) checks declaration names, bare query fields, objects and aliases in their own contexts. All 171 names tested after a dot remain available. The stricter rules reject four local and 44 pinned generated stubs that Jorje also rejects, including methods named `delete` and parameters named `null`. Comment-only class fixtures remain eligible for formatting.
* **Expressions and statements.** Equality and relational operators associate left to right at the same precedence. The tree for `a ? b : c = d` has an assignment at its root. This records parser structure without checking the target’s assignability. Comparisons combined with `instanceof` need parentheses. [Rust views](../src/ast.rs) expose both conditional branches, switch labels and bodies, loop iterables, variadic parameters and runAs arguments.
* **Queries.** A single grammar handles all file kinds. Indexing, calls, safe navigation, arithmetic and parenthesized expressions work after a bind colon in standalone files. Use `binds()` for one scope and `all_binds()` to include nested queries. Time literals support compact and colon-separated offsets. The grammar handles field aliases, per-source USING, additional WITH forms and qualified SOSL objects. Relationship subqueries reject locking, ALL ROWS and SET OPTIONS. Semi-joins also reject sorting, grouping and paging. SOSL paging belongs inside RETURNING for object-specific offsets.
* **Apex syntax.** The grammar accepts variadic parameters and decimal double suffixes. It rejects duplicate accessors, qualified annotations, positional boolean annotation arguments, Java-style separators and exponents, raw line breaks in ordinary strings and malformed Unicode escapes. SOQL pattern escapes stay separate from Apex string escapes.
* **ApexDoc.** The [documentation parser](../src/apexdoc.rs) uses leading prose or falls back to `@description`. Link labels are display text. Targets, repeated tags, custom markup and byte ranges remain available. A group name spans the entire first line. Subsequent lines describe the group. Broken links recover at the next inline or block tag. Closed multiline examples retain annotations and tag-like lines. Unclosed examples allow later block tags to be read. The formatter checks surrounding markup independently of formatted Apex examples.

The [reference tests](../tests/references.rs), [AST tests](../tests/ast.rs), [format tests](../tests/format.rs) and [lint tests](../tests/lint.rs) run without Java. Sharing one generated parser reduced the release module from 2,270,207 to 1,424,806 bytes in this build.

## Measurements and reproducibility

The [optional driver](../scripts/jorje/compare.py) now checks a second formatting pass and reports refusals and unstable output as failures. These results use the same verified JAR and default API 68.0 as the original audit. Direct and embedded versions count separately. Repeated snapshots and generated stubs are included.

| Suite | Joint acceptance | Jorje only | Plugin only | Joint rejection | Refused | Inconclusive |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Original 78 | 61 | 0 | 6 | 11 | 0 | 0 |
| Syntax 541 | 355 | 0 | 2 | 179 | 0 | 5 |
| Names 1,197 | 843 | 0 | 0 | 354 | 0 | 0 |
| Edges 44 | 42 | 0 | 0 | 2 | 0 | 0 |
| Sibling fixtures 530 | 499 | 0 | 10 | 17 | 0 | 4 |
| Apex LS samples 30 | 28 | 0 | 0 | 2 | 0 | 0 |
| Pinned library 2,922 | 2,263 | 0 | 581 | 78 | 0 | 0 |
| Local Salesforce stubs 5,643 | 5,638 | 0 | 1 | 4 | 0 | 0 |

Every jointly accepted output reparsed in Jorje. No successful format changed on the second pass. Inconclusive inputs triggered internal Jorje errors. These counts measure parsing and formatting behavior, not deployment success. The 1,782 additional probes are synthetic and deliberately include invalid syntax.

```sh
python3 -B scripts/jorje/compare.py --review syntax
python3 -B scripts/jorje/compare.py --review names
python3 -B scripts/jorje/compare.py --review edges
python3 -B scripts/jorje/compare.py --operators
python3 -B scripts/jorje/compare.py --library
python3 -B scripts/jorje/compare.py ../apex-ls/samples
python3 -B scripts/jorje/compare.py ../prettier-plugin-apex-imo/.sfdx
```

The syntax and sibling fixture runs return a nonzero status for internal Jorje errors. The five syntax cases cover trailing decimal points, a Unicode escape outside a string and a single-line triple-quoted string. Four sibling annotation fixtures also triggered internal errors. The operator command compares three-operand grouping. The `--apexdoc` command prints one sample. The [original audit](jorje.md) includes the sibling fixture command and the pinned JAR digest.

## Isolation and limits

The SHA-256 matched the pinned digest. The ordinary test and release build succeeded offline with cached dependencies, a nonexistent JAVA_HOME and failing java, javac and javap shims. None were invoked. The Wasm imports only `dprint.host_has_cancelled`. The Rust regression suite reads the original static TSV from the audit directory. It does not invoke Java or read the JAR. The added review corpus is opt-in.

Only the pinned Jorje version and new query parser were tested. The script downloads the JAR on first explicit use and runs it locally. ParserEngine uses named mode for both class and trigger files. It does not independently enforce the plugin’s extension policy. The comparison does not resolve types, evaluate permissions, compare every AST field or model Salesforce version gates.
