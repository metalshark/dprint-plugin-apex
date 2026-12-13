# ApexDoc formatting and parser review

13 December 2026 · [Initial plugin revision](https://github.com/metalshark/dprint-plugin-apex/commit/3e56e311948857029f9a08164d7be12ec8751026) · [Jorje 68.0](jorje.md) · prettier-plugin-apex-imo at `eea8e014f2d7bbfb8eaef29cbcd46890a5a1f4fb`

## Salesforce guide review

Reviewed the full developer documentation for [Document Your Apex Code](https://developer.salesforce.com/docs/platform/apex-dev/references/apex-dev/apex-doc-intro.html), [Comment Structure and Tags](https://developer.salesforce.com/docs/platform/apex-dev/references/apex-dev/apex-doc-format.html), [Document Apex Constructs and Features](https://developer.salesforce.com/docs/platform/apex-dev/references/apex-dev/apex-doc-constructs.html) and [ApexDoc Examples](https://developer.salesforce.com/docs/platform/apex-dev/references/apex-dev/apex-doc-examples.html). The rendered examples page omitted the code in the text view. The Salesforce Atlas content endpoint returned the examples for Winter ’27, API 68.0, document version 264.0.

Across 28 code blocks I extracted 31 complete documentation comments, removed HTML syntax highlighting and decoded entities. Each isolated comment formatted successfully as an Apex file with default options and remained identical on a second pass. This checks comment stability independently of whether the surrounding sample compiles.

The constructs guide recommends documenting every parameter and non-void return. The current lint rules check supplied tags but do not enforce completeness. Triggers can have standard documentation tags. Apex annotations in examples, such as `@AuraEnabled` or `@IsTest`, belong to the embedded source.

The guide allows block tag content on subsequent lines. Jorje and Rust both recognize a parameter name, exception type, group or reference on the first populated continuation line. Rust keeps byte offsets into the original comment, including after non-ASCII prose and mixed line endings. An empty tag stops at the next block tag. The formatter keeps a continued group name or reference on one line, even when an overload signature exceeds the configured width. Later prose still wraps. For an already split `@see` overload, quoted title or HTML anchor, the AST borrows the complete target including the original line breaks and star margins. The formatter preserves the existing lines through the closing delimiter and resumes wrapping subsequent prose. The description starts after the closing delimiter. Jorje flattens the same signature into its custom tag value.

The guide shows HTML anchors for both `@see` and `{@link}`. It leaves whitespace after `<a` unspecified. Jorje keeps the full anchor when `href` starts on the next line. Rust accepts a line break or tab there too and renders the complete link label. Jorje returns the whole anchor for `{@link}`, including attributes. Rust keeps that source in the target and extracts the label for display. For attributes beyond the guide’s examples, it follows [HTML quoting rules](https://html.spec.whatwg.org/multipage/syntax.html#attributes-2) so a `>` in `title="A > B"` stays in the attribute.

## Continued inline links

The [ApexDoc reference](https://developer.salesforce.com/docs/platform/apex-dev/references/apex-dev/apex-doc-format.html) permits quoted titles and HTML anchors in inline links. It does not specify how to treat a brace inside the label. Jorje 68 ends the link at the first closing brace in `{@link "Using } in Apex"}`, even when the title begins on a continuation line. Rust treats the brace as text until the title or anchor closes. Skipping leading comment margins fixed 36 incorrect display values and source ranges across 96 probes with LF, CRLF and CR.

## Group name spacing

Jorje 68 keeps internal spaces and tabs in group names. Formatting previously collapsed them on the tag line while preserving them on a continuation line. The formatter now preserves both forms and still uses IMO capitalization for standard prefixes such as `Method`. In 12,240 tag and width combinations, 51 group subjects changed spacing before the fix. All subjects in that set survived formatting unchanged afterwards.

## Checking parameter order

Jorje 68 preserves both entries for repeated `@param a` and for `@param a` followed by `@param A`. The linter matches names case-insensitively and reports the second occurrence. It now walks parameters directly until a mismatch requires a lookup table. In a local debug build, counting Rust allocator requests for a 32-parameter method with ordered tags showed four fewer allocations and 1,440 fewer bytes requested per lint call. Reversed tags required the same allocation count as before. This measures allocation traffic, not execution time or peak memory.

## Comments in argument lists

[Salesforce supports both comment forms](https://developer.salesforce.com/docs/platform/apex-dev/references/apex-dev/langcon-apex-expressions-comments.html). In a list, a newline in or beside a block comment now forces a break. With ApexDoc formatting enabled, the printer also breaks lists around compact documentation comments because their tags can expand. This avoids a second formatting pass to measure them. Jorje accepted all 56 formatted probes across calls, declarations, collections, triggers and binds.

## Formatting an embedded example

[Multiline Apex strings](https://developer.salesforce.com/docs/platform/apex-dev/references/apex-dev/langcon-apex-primitives.html) allow unescaped apostrophes. The inline scanner now tracks the opening delimiter so a brace following `don't` stays inside the string. This corrected 12 truncated or unclosed examples in 48 probes covering braces, apparent comments, link text and three line endings. Jorje 68 ended an inline example at the literal closing brace in `don't }`, leaving the real closing brace in the description. Separately, its standalone Apex parser accepted 32 snippets using LF or CRLF and reported internal errors on the 16 CR-only inputs.

The [ApexDoc formatter](../src/apexdoc.rs) extracts each closed, nonempty code tag and formats its contents once as anonymous Apex. A method comment indented two columns at width 80 gives the snippet 75 columns. The other five columns hold the indentation and ` * `. Tabs count by configured indentation width. The snippet printer receives only the reduced width and handles indentation internal to the Apex code. It returns plain Apex. The enclosing formatter saves each replacement with its original byte range, then writes the comment in source order. It owns the comment indentation, star margins, blank lines and final line endings. It can expand the tag delimiters without reformatting its contents.

Recursive documentation formatting is disabled inside snippets. Invalid Apex falls back to the original example with normal comment margin cleanup. Multiline literal text and unparseable examples protect only their own contents from wrapping and tag normalization. The formatter walks those ranges in source order so the surrounding prose can still wrap. An unclosed inline tag leaves the entire comment unchanged. The normal syntax checks still reparse changed output. Only tests and comparison tools format the result again to detect instability. The [regression tests](../tests/format.rs) cover nested tab and space indentation, compact tags, invalid snippets, multiple replacements after UTF-8 prose, and CRLF output.

In the original implementation, the snippet received all 80 columns. Even when the contents fit, adding the comment margin could overflow. The [shared Apex printer](../src/format.rs) now also breaks after a declaration's equals sign when a whole call fits on a continuation line, or when a collection's opening line needs the extra space. This applies to ordinary Apex too.

## Comparison with Prettier IMO

The [fixture runner](../examples/apexdoc_review.rs) compares against saved expected output. It uses LF, width 80 and two spaces, except for the three-space nested class case. The comparisons include comment indentation. Neither Java nor a running Prettier process is required.

| Check | Original | After formatting changes |
| --- | ---: | ---: |
| Format raw input to the expected ApexDoc comments | 33/68 | 44/68 |
| Format raw input to the entire expected class file | 32/68 | 42/68 |
| Preserve ApexDoc comments in already formatted IMO output | 66/68 | 68/68 |
| Match code extracted from wrapped snippet fixtures | 9/9 | 9/9 |
| Match isolated comment repair snapshots | 5/10 | 5/10 |
| Preserve regular line comment control | 1/1 | 1/1 |
| Produce identical output on a second pass | 88/88 | 88/88 |

The two previously changed snapshots were `apexdoc-complex-test-class` and `apexdoc-object-suffix-normalization`. Their longest comment lines went from 92 and 81 columns to 80 and 69. The former includes a test class, nested maps and calls. The latter includes a lengthy custom type constructor. Two files match at the comment level but differ elsewhere. The plugin adds a final newline to `apexdoc-code-block-last-line-semicolon` and prints the empty wrapper class on one line in `apexdoc-member-modifiers-order`.

### Why the original output differed

The [Salesforce tag reference](https://developer.salesforce.com/docs/platform/apex-dev/references/apex-dev/apex-doc-format.html) lists ten block tags and four inline tags. All fourteen already had Rust parser support. The missing behavior was in the printer. The [regression tests](../tests/format.rs) exercise the full inventory together.

* The standard block tags are `@author`, `@deprecated`, `@example`, `@group`, `@param`, `@return`, `@see`, `@since`, `@throws` and `@version`. The formatter normalizes their case and separates metadata runs of `@author`, `@since` and `@version` such as `@Author Ada @Since 1.0`. Salesforce specifies one block tag per line. Jorje reads same-line tags as part of the preceding description, so this repair can change what Jorje extracts. Mentions such as `@param name Used by an @Deprecated method.` stay in the description, as they do in Jorje. Rust retains `@description` and `@exception` as extensions.
* The inline forms are `{@code}`, `{@hidden}`, `{@link}` and `{@literal}`. The formatter preserves references, literal spacing and custom tags. It compacts short examples, separates adjacent examples and puts an example following a colon on its own line in multiline comments.
* Prose and tag descriptions wrap within the margin. Overload signatures and inline markup can exceed the width to keep their contents intact. Class, Enum, Interface, Method, Property and Variable use IMO group casing. These are formatting conventions.
* The shared Apex printer separates consecutive methods when the next method starts with an annotation. It normalizes recognized object type suffixes such as `__c` and `__DataCategorySelection`. Field accesses and strings keep their spelling.

### Remaining recovery cases

All 24 unmatched class comment snapshots require recovery that is outside this change. They remain in the 68-case denominator.

| Input condition | Count | Example |
| --- | ---: | --- |
| An inline tag has no closing delimiter | 13 | In `apexdoc-code-block-last-field-no-next` the only closing brace closes the class inside the example. |
| Extra margin stars or mixed delimiters | 10 | `apexdoc-malformed-asterisk-spacing` has extra stars before parameter tags. |
| Banner opening with inconsistent stars | 1 | `apexdoc-complex-test-class` begins with `/*****`. Its already repaired IMO output is preserved. |

The ten isolated comment repair fixtures are a separate group. Five match. The other five also involve extra stars or mixed margins. The formatter leaves unclosed examples intact and does not strip arbitrary stars, which may represent Markdown or multiplication.

## Where Jorje differs from the guide or the Rust view

Salesforce's [ApexDoc structure and tags](https://developer.salesforce.com/docs/platform/apex-dev/references/apex-dev/apex-doc-format.html) describes block tags, inline markup and attachment to declarations. The compiler does not enforce documentation accuracy. The following results come from Jorje's dedicated ApexDoc parser, separately from its Apex syntax parser. They describe extracted fields, not generated HTML.

**An annotation can disappear from Jorje's example field after formatting.** Try this input and the emitted comment.

```apex
/** @example {@code @IsTest public class T {} } */
```

```apex
/**
 * @example {@code
 * @IsTest
 * public class T {}
 * }
 */
```

Jorje initially reports the entire tagged example. Afterwards it returns only `{@code` in the example field and creates a custom tag named `istest`. Rust keeps the class and annotation together inside the closed code tag. The source still contains the annotation. The same boundary problem can produce a spurious parameter from an example line beginning with `@param`. Keep the code boundary in the Rust AST. Consumers relying on Jorje extraction may need to disable ApexDoc formatting for such input.

Additional observations from inspecting 25 focused comments and follow-up probes follow.

| Input or feature | Jorje fields | Rust and documentation implications |
| --- | --- | --- |
| Two `@see` lines for A and B | Custom map contains only `see=B` | Salesforce defines this tag. Rust keeps both references in order. |
| `@throws` and `@exception` | Only the first is a throws entry | Salesforce lists `@throws`. Rust's alias is an extension. |
| Repeated returns, examples or custom keys | Last value wins in the respective field | Rust keeps source order, allowing duplicate diagnostics. |
| `{@link Math#add(int, int) Add numbers}` | Target and label appear together | Rust displays the label and keeps the target. Salesforce documents overload parameter types. The free-form label here is an extension. |
| Paragraphs and multiline parameter prose | Flattened into spaces | Rust retains paragraph breaks. Display text cannot reconstruct the markup. |
| `@group Utilities Helper methods` | Entire line is the group | Rust agrees. The six IMO group names are style conventions. |
| A single closing brace inside a quoted link title or HTML label | Jorje ended the link early, dropped the brace from the text and left the outer closing brace in the description | Rust treats braces as text until the quote or anchor closes. Salesforce documents both link forms without specifying this edge case. |
| Unclosed link before a parameter | Later parameter recovered | Rust also recovers the parameter and preserves the malformed source. |

## Reproduction

Run from the plugin root with the sibling IMO checkout at the revision above.

```sh
cargo run --locked --example apexdoc_review -- ../prettier-plugin-apex-imo/tests/__fixtures__
```

The columns report the fixture name, expected comment or snippet match, full file match, preservation of expected comments, second-pass stability and comment preservation with formatting disabled. Dashes mark inapplicable comparisons. The 69 class pairs include one regular comment control. The other groups include nine `formatcodeblock-*` pairs wrapped in the IMO test method and ten `block-comment-*` pairs with comment-only expected output. Input-only fixtures and two ordinary block-comment cases with full-class expectations are excluded. The scanner assumes these fixtures contain no ApexDoc opening delimiters in string literals.

For the optional Jorje check, run the following on macOS or Linux. The fields are description, parameters, return, throws, example, group and custom tags.

```sh
python3 -B scripts/jorje/compare.py --apexdoc
printf '%s\n' \
  '["apexdoc","/** @example {@code @IsTest public class T {} } */"]' \
  '["apexdoc","/**\n * @example {@code\n * @IsTest\n * public class T {}\n * }\n */"]' \
  '["apexdoc","/** @see A\n * @see B */"]' |
  java -cp target/jorje:target/jorje/jorje.jar JorjeProbe
```
