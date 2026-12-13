# Apex and Jorje gap review

13 December 2026 · [Plugin 3e56e31](https://github.com/metalshark/dprint-plugin-apex/commit/3e56e311948857029f9a08164d7be12ec8751026) · [Salesforce Jorje 68.0](jorje.md)

The pinned JAR matched the installed Salesforce Apex extension 68.18.1 byte for byte. The comparison used the new query parser, named mode for classes and triggers, anonymous mode for scripts and direct entry points for standalone queries. It ran locally without an org. Jorje acceptance establishes parser behavior only. The official guides below distinguish documented language features from incidental parser behavior.

## Changes verified after the initial review

* The grammar now separates the receiver, member name and argument list of a runAs block. The validator requires the exact compound spelling for the statement. The formatter keeps a space before the dot in `System .runAs(u)`, leaving Jorje in ordinary member access. Longer names such as `System.runAsUser` stay intact.
* Ordinary strings now accept the documented `\s` escape and Jorje's uppercase variant. The separate query string rule is unchanged.
* Enum constants now use the existing declaration-name check. The grammar also accepts `with`, `without`, `inherited` and `transient` in that position without treating them as incomplete modifiers.
* The [ApexDoc review](apexdoc-review.md) covers comment rendering, the published examples and Jorje extraction differences.

All 38 former post-format failures now parse in Jorje. All 85 former refusals now format stably, including 42 inputs Jorje rejected before formatting. The two former Jorje-only boundary cases with comments inside shifts now parse and format. The 530 external fixtures retained the same classification, including four internal Jorje errors.

## Where the operator references disagree

The [Salesforce operator table](https://developer.salesforce.com/docs/platform/apex-dev/references/apex-dev/langcon-apex-expressions-operators-precedence.html) places relational comparisons above equality. For `a == b < c`, the table implies `a == (b < c)`. Jorje and the current plugin both parse `(a == b) < c`. See the [earlier operator investigation](jorje.md) for the affected pairs.

The operator table lists `<<`, `>>` and `>>>` without specifying where comments can appear. Jorje 68 accepts block and line comments between signs, including `a > /* A */ > /* B */ > b`. Rust keeps the entire operator as one token so the parser can distinguish a shift from a comparison before selecting precedence. The comments are preserved in the operator text and have no separate syntax nodes. Both parsers also accept comments in shift assignments, including `a > /* A */ >= b` and `a >> /* A */ = b`.

The same rule applies to `<=` and `>=`. Jorje 68 and Rust accept `a < /* At Most */ = b` and a line comment followed by a newline before the equals sign. Both reject splitting `<>`, `!=`, `==`, `===` or `!==` with a comment. The guide lists operator spellings and precedence but leaves these comment boundaries unspecified.

The [null coalescing guide](https://developer.salesforce.com/docs/platform/apex-dev/references/apex-dev/langcon-apex-nullcoalescingoperator.html) describes left associativity, but one example illustrates right grouping. On the published expression `top ?? 100 - bottom ?? 0`, Jorje and the plugin both build `(top ?? (100 - bottom)) ?? 0`. The example puts the final coalescing operation inside the right operand. The parser follows the stated associativity. The formatter preserves explicit parentheses. This comparison examines syntax trees only.

## Initial findings at 3e56e31

### 1. Formatting can turn ordinary member access into the special runAs token

The original [formatter](../src/format.rs) removes spaces around a dot. The original [grammar](../grammar/apex/grammar.js#L516) recognized a compound runAs token in statement context. In expression context the plugin accepts both spellings as member access. Jorje reads the spaced input below as a method call and rejects the compact output.

```apex
// Input accepted by both parsers
return System . runAs(u);
// Output rejected by Jorje
return System.runAs(u);
```

All 38 observed post-format failures were variations of this collision, including member reads, assignments, case variants and class methods. These are repeated manifestations of one problem. The plugin's own tree comparison misses it. In statement context it instead refused 85 inputs, 43 of which Jorje accepted. The plugin also rejects longer statement names such as `System.runAsUser(u);` that Jorje tokenizes as normal calls.

Salesforce's [Using the runAs Method](https://developer.salesforce.com/docs/platform/apex-dev/references/apex-dev/apex-testing-tools-runas.html) describes test blocks. The [System Class reference](https://developer.salesforce.com/docs/platform/apex-ref/references/apex-ref/apex-methods-system-system.html) lists user and version overloads returning Void. The documented test-block control passed. The example above tests lexical preservation, with no claim that returning a Void result compiles. Preserve a separator in ambiguous member access and require an exact name boundary for the special statement. Test both forms through Jorje after formatting.

### 2. Array creation and indexing

The [Lists guide](https://developer.salesforce.com/docs/platform/apex-dev/references/apex-dev/langcon-apex-collections-lists.html) describes array notation for one-dimensional lists and nested collections for multiple dimensions. The original grammar interpreted every subscript in `new Integer[2][3][4]` as an allocation size. The [grammar](../grammar/apex/grammar.js) now matches Jorje’s tree with one allocation of size 2 followed by indexes 3 and 4. This comparison concerns syntax only. The example would index past the end of the list.

Both parsers reject empty brackets after a size, including `new Integer[5][]` and `new Integer[5][][]`. Both accept the literal `new Integer[][]{1,2}`. The [AST tests](../tests/ast.rs) cover the distinction. One difference remains in type names. Jorje 68 accepts `new Foo<Id>[2]` but rejects `new List<Integer>[2]` and `new Map<String,Id>[2]`. Rust accepts all three. The guide does not specify that parser distinction.

### 3. Escapes and numeric boundaries

* The [Primitive Data Types guide](https://developer.salesforce.com/docs/platform/apex-dev/references/apex-dev/langcon-apex-primitives.html) lists `\s` for a space. Jorje accepts `String s='a\sb';` in scripts and classes. The original [ordinary string rule](../grammar/apex/grammar.js) rejected it. Both accepted the multiline control. Jorje also accepts uppercase `\S`, which the guide does not establish.
* Rust and Jorje 68 check Apex integer tokens before applying unary minus. Both reject `2147483648` and `9223372036854775808L`, even when preceded by `-`. The guide’s minimum values describe the range of the types. Both parsers accept `-2147483647 - 1` and `-9223372036854775807L - 1L`. A Long suffix allows `2147483648L`, as in the guide.
* These checks also apply inside Apex binds. In standalone SOQL, Jorje rejects both `X = 2147483648` and `X = :2147483648` and accepts `X = 2147483648.0`. Rust still accepts the unbound whole number. The Apex primitive ranges alone do not establish a limit for SOQL field comparisons.
* The [SOQL escape table](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-soql-select-quotedstringescapes.html) limits escaped percent and underscore to LIKE. Both parsers also accepted them with equality. Jorje accepted additional escapes such as `\q` that the table excludes. The Apex guide includes `\s` while the SOQL table omits it. Keep the two contexts separate.

### 4. Identifiers, statements and type positions

* [Reserved Keywords](https://developer.salesforce.com/docs/platform/apex-dev/references/apex-dev/apex-reserved-words.html) allows `with` as an identifier. Jorje accepts `enum E { with }` and the plugin rejects it. Conversely the plugin accepts `enum E { break }`, `return abstract;` and `return new class();`. The original [validator](../src/syntax.rs) missed those positions. The updated one checks enum constants. Keep qualified member names independent.
* Jorje also accepts `return package;`, `return delete.class;` and `return super();`. The first two use documented reserved words. These acceptances alone do not justify broadening the grammar. Jorje represents `Package.Version.1.2.3` as a dotted variable, so its acceptance does not prove a new package-version literal form.
* [Apex Properties](https://developer.salesforce.com/docs/platform/apex-dev/references/apex-dev/apex-classes-properties.html) describes a single property name followed by one or two accessors. Rust and Jorje 68 both reject `Integer x,y {get;set;}`, `Integer x=1 {get;}` and `Integer x {set;} = 1;`. Ordinary fields still accept multiple names and initializers. Read-only and write-only properties remain valid.
* [Class Methods](https://developer.salesforce.com/docs/platform/apex-dev/references/apex-dev/apex-classes-defining-methods.html) places the return type before the method name. The old grammar allowed trailing brackets in `Integer f()[]` that were absent from the typed return value. Rust and Jorje 68 now agree on class and interface methods. Both accept `Integer[] f()` and reject brackets after the parameter list.
* Jorje rejects labeled break and continue, anonymous construction bodies and a comment between the parameter type and ellipsis in the tested variadic form. The plugin accepts them. These are parser differences pending language-level validation.

### 5. SOQL and SOSL

* [Alias Notation](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-soql-alias.html) lists 21 forbidden aliases. Rust enforces these for object and field aliases, including [aggregate aliases](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-soql-select-groupby-alias.html). Jorje 68 allows `GROUP` as an alias despite the guide. Rust follows the guide while allowing `FROM Group` and `GROUP BY`. Across 368 standalone and embedded probes, the eight remaining differences all involved `GROUP` aliases.
* Like Jorje, Rust rejects bare query identifiers `first`, `includes`, `excludes`, `bind` and `java` but accepts qualified names such as `a.First`. The last two words are absent from the guide’s alias list.
* `ORDER`, `OFFSET` and `ALL` are absent from Salesforce’s forbidden alias list. Rust and Jorje now accept them as source aliases. In `FROM Account offSet OFFSET :page`, the first occurrence retains its spelling as an identifier and the second starts the [OFFSET clause](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-soql-select-offset.html). Across 256 source alias probes the 16 remaining disagreements involved `GROUP`. Jorje accepted all 64 queries formatted by Rust.
* The [SELECT guide](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-soql-select-fields.html) uses `FIELDS()` for field groups. In `SELECT fields.Name, FIELDS(STANDARD) FROM Account fields`, only the call is a keyword. Rust now preserves the leading identifier in paths starting with `fields`, `distance`, `typeof`, `formula`, `cube` or `rollup`. In 208 probes, the two remaining differences involved `GROUP` aliases. Jorje accepted all 194 formatted outputs.
* The [SOQL ordering guide](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-soql-select-orderby.html) and [SOSL ordering guide](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-sosl-select-order-by-with-limit.html) specify ascending order and nulls first by default. Jorje 68 supplies these values with synthetic locations when omitted. Rust’s `sort_keys()` returns `None` for each omitted modifier and keeps explicit defaults distinguishable. A comment in `NULLS /* placement */ FIRST` remains in the source range.
* The [TYPEOF guide](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-soql-select-typeof.html) distinguishes the relationship, the object after `WHEN`, and the fields after `THEN` and `ELSE`. In Jorje 68, the object name follows Apex declaration keyword rules. For example, `First` parses as a branch type and as part of `Account.First`, but fails as a bare field. Rust now uses `field_identifier` for the relationship and branch fields. The 224 keyword probes and 120 branch-shape probes matched Jorje in standalone and embedded SOQL. Object and field existence still depend on the org.
* The [semi-join and anti-join restrictions](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-soql-select-comparisonoperators.html) require a single selected field without relationship traversal. The TYPEOF guide also excludes that expression from semi-join projections. In 80 probes, Jorje 68 accepted 32 forms that Rust now rejects in `IN` and `NOT IN` subqueries, including multiple columns, dotted paths, functions and `TYPEOF`. All 48 formatted outputs passed Jorje. Rust permits a single field alias and checks the underlying expression. It does not infer field types from an org schema. Outer and child relationship projections remain independent.
* The same restrictions require a direct ID or reference field on the left of a join. Rust rejects relationship paths and functions there, even though Jorje 68 accepted them in 16 of 108 probes. Following the [alias guide](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-soql-alias.html), Rust treats `c.Id` as a direct field when the current query declares `FROM Contact c`. This interpretation has not been verified against an org.
* Salesforce also excludes semi-joins and anti-joins from subquery filters, `HAVING`, and conditions governed by `OR` or unary `NOT`. Jorje 68 accepted all 64 standalone and embedded probes. Rust follows the [join restrictions](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-soql-select-comparisonoperators.html) and rejects 32 of them. The 32 controls include `NOT IN`, an independent `OR` group alongside a join, ordinary list binds, and a separate query inside an Apex bind. All formatted controls passed Jorje.
* The [two-join limit](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-soql-select-comparisonoperators.html) appears under semi-join and anti-join restrictions. Rust counts `IN` and `NOT IN` with a subquery together per `WHERE`, excluding literal lists and collection binds. A query inside an Apex bind has its own limit. Jorje 68 parsed all 240 standalone and embedded combinations of one to four joins. Rust rejected the 192 with more than two joins. All 48 formatted controls passed Jorje.
* Salesforce [forbids self semi-joins and anti-joins](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-soql-select-comparisonoperators.html). Rust compares the two primary object names case-insensitively, ignoring aliases, comments and secondary relationship sources. It leaves dotted paths unresolved without an org schema. Jorje 68 accepted all 96 standalone and embedded probes, including 48 self-joins. Rust rejected those 48 and Jorje parsed all 48 formatted controls.
* The [WHERE guide](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-soql-select-conditionexpression.html) describes a field on the left and excludes calculations on the right. Jorje 68 also accepts two fields added or subtracted on the left of equality and ordering comparisons. Rust retains this extension, including qualified fields, and rejects function operands, `LIKE` and set operators in this form. This resolves eight differences in the join controls, including `X__c-Y__c IN :ids`. In 168 standalone and embedded probes, disagreements fell from 52 to zero. Jorje accepted all 44 formatted outputs. Apex arithmetic inside binds remains independent.
* Salesforce limits [ROLLUP](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-soql-select-groupby-rollup.html) and [CUBE](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-soql-select-groupby-cube.html) to three grouping fields, all inside the parentheses. Jorje 68 accepts four fields and some mixed lists, including `GROUP BY Name, ROLLUP(Id)`. Rust follows the guide and represents either subtotal form as a `subtotal_expression` in the syntax tree. This keeps the grouping keyword outside the function nesting limit for `ROLLUP(CALENDAR_YEAR(convertTimezone(CreatedDate)))`. Like Jorje’s `GroupByClause`, the Rust `grouping()` accessor separates the grouping mode from the ordered expressions and excludes `HAVING`. The plugin does not check whether a field is groupable in an org.
* Salesforce’s [COUNT reference](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-soql-select-count.html) allows `LIMIT` and forbids `ORDER BY` with `COUNT()`. Jorje 68 accepts both. Rust rejects ordering in the same query as `COUNT()`, while allowing an outer query to sort independently and allowing `ORDER BY COUNT(Id)` in grouped queries. The two differences in 128 comparison cases were the standalone and embedded forms of `SELECT COUNT() FROM Account ORDER BY Name`.
* The [location query guide](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-soql-geolocate.html) explicitly allows two location fields in `DISTANCE`. Rust accepts this form even though Jorje 68 rejects a second field. Both accept a second-argument bind or `GEOLOCATION` and reject a first-argument bind. Rust follows the [documented restrictions](https://developer.salesforce.com/docs/platform/object-reference/guide/compound-fields-limitations.html) on grouping and direct comparisons. In 110 probes, 32 differences remained. Six involved two fields. The other 26 came from Jorje accepting a single argument, an unsupported unit (`'yd'`) or equality. No query was executed against an org.
* The [Salesforce date format guide](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-soql-select-dateformats.html) specifies four-digit years. Jorje 68 explicitly reports 0001–9999 when given year 0000. The [query grammar](../grammar/common/soql-grammar.js) now uses this range for dates and datetimes in standalone and embedded queries. The previous range was 1000–4999. These probes establish parser behavior only. They do not establish the storage limits of Salesforce fields.
* Jorje 68 accepts `2023-02-29` and reports February 28 in its tree, including for the datetime at midnight UTC. The formatter preserves the original digits. It checks day and month ranges without silently correcting calendar values.
* The same guide lists 23 fixed relative dates and 21 that take a count. All 44 formatted successfully in standalone and embedded SOQL. Jorje also accepted every fixed name with a count and every parameterized name without one. Rust follows the published forms and rejects these 88 variants, including `TODAY:2` and bare `LAST_N_DAYS`. This is a deliberate difference from Jorje’s syntax parser.
* The guide shows whole seconds. Jorje 68’s diagnostic describes optional three-digit milliseconds, but its parser also accepts four or five digits. Rust preserves all accepted digits without rounding. Both parsers reject fractions of one, two or six through eleven digits in the tested cases. The comparison covered 144 combinations of time and datetime, fraction widths zero through eleven, three zone spellings (`Z`, `+01:00`, `-0800`), and standalone and embedded SOQL. The original grammar disagreed on 60 cases. The shared time rule agrees on all 144. This does not establish the precision stored by Salesforce.
* The guide shows uppercase `T` and `Z` and signed offsets with a colon. Jorje 68 also accepts lowercase markers and compact offsets. For datetimes, and for times with a colon in the offset, the maximum magnitude is `18:00`. Time-only values with compact offsets extend to `2359`. The Jorje tree for `12:34:56-2359` reports `12:34:56Z`. Rust preserves the input spelling without inferring an equivalent UTC value. Across 1,600 probes (both signs, hours 00–24, minutes 00/01/30/59, both offset styles, time and datetime, standalone and embedded), parser disagreements fell from 148 to zero.
* All 30 standalone SOSL Jorje-only results in the expanded suite involve generic WITH arguments, repeated in embedded form. Salesforce describes [SNIPPET](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-sosl-with-snippet.html) with target_length, [SPELL_CORRECTION](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-sosl-with-spell-correction.html) with a boolean and [PricebookId](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-sosl-with-pricebook-id.html) with a single ID. Jorje accepting `WITH PricebookId=false` is weak evidence for changing the plugin. Its [HIGHLIGHT reference](https://developer.salesforce.com/docs/platform/salesforce-soql-sosl/guide/sforce-api-calls-sosl-with-highlight.html) lists SOAP and REST support. Track API availability separately from parsing.
* The earlier qualified stubs, comment-only class files, brace-delimited searches and Data 360 option lists remain separate compatibility choices. No new discrepancy appeared in the generated clause-order, subquery, DML or complex-bind combinations tested here.

### 6. ApexDoc

See the [ApexDoc fixture comparison](apexdoc-review.md) for the annotation extraction conflict and formatting results.

A side-by-side inspection of 25 comments confirmed differences in representation. Jorje retained target and label in link text, flattened paragraphs, kept the last repeated return or custom value, treated `@exception` and `@see` as custom tags, and extracted a tag-like line inside a multiline code example. Rust kept repeated tags, source ranges, paragraphs and example boundaries, displayed link labels and treated `@exception` as a throws alias. The [official tag guide](https://developer.salesforce.com/docs/platform/apex-dev/references/apex-dev/apex-doc-format.html) defines `@see`, `@throws`, overloaded member references and code examples. Preserve structured source information. Jorje display strings are unsuitable as a lossless serialization oracle.

## Measurements

Each row counts test executions. Direct and bracketed queries count separately. Mutations, snapshots and stubs repeat similar inputs. These deliberately adversarial counts do not estimate production failure rates. Refusals and regressions have their own columns and are excluded from the acceptance columns.

| Suite | Cases | Both accepted and stable | Both rejected | Jorje only | Plugin only | Format refused | Jorje rejected output | Inconclusive |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [Previous suites](jorje-review.md) rerun | 10,985 | 9,729 | 647 | 0 | 600 | 0 | 0 | 9 |
| Expanded contexts, baseline | 5,067 | 3,119 | 1,429 | 192 | 327 | 0 | 0 | 0 |
| Token boundaries, baseline | 2,169 | 1,246 | 461 | 18 | 321 | 85 | 38 | 0 |
| Expanded contexts, updated | 5,067 | 3,127 | 1,481 | 184 | 275 | 0 | 0 | 0 |
| Token boundaries, updated | 2,169 | 1,343 | 479 | 2 | 345 | 0 | 0 | 0 |

No output changed on the second pass. The nine inconclusive results were Jorje internal errors in five synthetic cases and four annotation fixtures. The earlier 10,907-case replay measured changes against a saved baseline. It did not check these new boundaries.

All 484 binary operator pairs matched. A separate local check recursively compared the parenthesization of all 10,648 four-operand expressions over the same 22 operators. All matched. This checks binary grouping only. The array discrepancy illustrates why successful parsing and grouping do not establish full AST equivalence.

## Reproduction

Run the [previous commands](jorje-review.md#measurements-and-reproducibility) and the [fixture and original probe commands](jorje.md#reproduce), then run the two new opt-in suites. Redirect stdout for JSON Lines results. The driver flags refusals, instability, internal errors and post-format failures. It reports one-sided acceptances without making them fatal.

```sh
python3 -B scripts/jorje/compare.py --review expanded > target/expanded.jsonl
python3 -B scripts/jorje/compare.py --review boundaries > target/boundaries.jsonl
```

After the comparison tool builds its local adapters, inspect the two trees directly on macOS or Linux.

```sh
printf '%s\n' '["apex","return new Integer[2][3];"]' | java -DshowTree=true -cp target/jorje:target/jorje/jorje.jar JorjeProbe
cargo run --locked --example tree -- 'return new Integer[2][3];' apex
```

The extra four-operand and Salesforce documentation checks were exploratory local runs. The two checked-in generators cover syntax, reparse and stability. No Java code is loaded by the normal plugin build or runtime.
