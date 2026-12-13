# dprint-plugin-apex

A standalone Salesforce Apex language plugin for the [Biome language-plugin fork](https://github.com/metalshark/biome) and [dprint](https://dprint.dev). Copy one `plugin.wasm` into a project. Biome provides formatting, syntax diagnostics, lint and syntax-tree inspection. dprint provides formatting. The module implements dprint schema 4 and Biome lint extension v1.

| Extension | Input |
| --- | --- |
| `.cls` | Classes, interfaces and enums |
| `.trigger` | Triggers |
| `.apex` | Anonymous Apex |
| `.soql` | Standalone SOQL |
| `.sosl` | Standalone SOSL with braced, quoted or bound search terms |

Apex files can contain bracketed SOQL and SOSL, including Apex bind expressions. The [local Salesforce grammars](grammar/README.md) and parser run inside the module. No Jorje service, JVM, Node process, Salesforce connection or sibling checkout is needed.

See the [language reference guide](docs/references.md) for Apex, ApexDoc, SOQL and SOSL syntax, official Salesforce links and a searchable reference lookup.

## Build

Install Rust via rustup, Clang with a WebAssembly backend and `shasum`. From the project root run

```sh
./scripts/build.sh
```

Cargo generates a single Tree-sitter parser for Apex, SOQL and SOSL from the bundled grammars. The script uses the Rust toolchain’s LLVM archiver and prints the SHA-256 of the resulting `plugin.wasm`. Cargo fetches the pinned [Biome plugin SDK](https://github.com/metalshark/biome-plugin-sdk) and dependencies on first build. Only the Wasm file is needed at runtime.

## Biome

Build the Biome fork with `cargo build --locked -p biome_cli --features language_plugin` or use an existing build with WebAssembly language-plugin support. A Biome installation limited to GritQL lint plugins cannot load this module. Put `plugin.wasm` next to `biome.json` and replace the checksum below with the 64 hexadecimal characters printed by the build.

```json
{
  "plugins": [
    {
      "path": "./plugin.wasm",
      "checksum": "<sha256>",
      "options": { "indentWidth": 2, "lineWidth": 100 }
    }
  ]
}
```

```sh
biome format --write force-app
biome lint force-app
biome lint --only=apex/performance/noQueryInLoop force-app
```

The following rules report warnings. They inspect syntax and do not resolve symbols against an org. No automatic edits are offered.

| Rule | Checks |
| --- | --- |
| `performance/noQueryInLoop` | Embedded queries, dynamic Search calls and Database queries, cursors and query locators in repeated code. A query supplying a for-each loop is evaluated outside that loop. |
| `performance/noDmlInLoop` | DML statements and Database writes in loops, including async and immediate operations |
| `suspicious/noDebug` | Calls to System.debug |
| `correctness/noUnknownApexDocParam` | ApexDoc @param names against the next method or constructor signature |
| `correctness/noInvalidApexDoc` | Duplicate or out-of-order parameters, inappropriate returns, missing subjects and malformed inline tags |
| `correctness/noUnsupportedSyntax` | Methods with more than 32 parameters, before-undelete events, static declarations in triggers, out-of-range query offsets and SOSL limits, null network IDs, unsupported price book filters, missing Apex SOSL `RETURNING`, embedded highlighting, metadata values and data category restrictions |

## dprint

Place this in `dprint.json` and run `dprint fmt` or `dprint check`.

```json
{
  "plugins": ["./plugin.wasm"],
  "apex": { "indentWidth": 2, "lineWidth": 100 }
}
```

## Formatting

The style builds on [prettier-plugin-apex-imo](https://github.com/starch-uk/prettier-plugin-apex-imo). It orders modifiers, normalises common types and annotations, preserves custom qualified type names, expands multi-entry collections and separates query clauses. For example,

```apex
@AuraEnabled(Cacheable=true)
public static List<Account> accounts(Set<Id> ids) {
  return [
    SELECT Id, Name
    FROM Account
    WHERE Id IN :ids
    ORDER BY Name
  ];
}
```

ApexDoc comments get consistent leading stars. Valid Apex inside `{@code ...}` uses the same formatter, with the indentation and comment prefix deducted from the available width. See the [ApexDoc fixture comparison](docs/apexdoc-review.md) for compatibility with Prettier IMO and Jorje. Unparseable examples retain their code. Standard block tags use lowercase names. Prose wraps within the comment margin. Unknown tags, literal text and references retain their spelling. Put `// dprint-ignore`, `// prettier-ignore` or `// biome-ignore format` before a syntax node to preserve its internal layout. The directive also preserves intervening comments, including ApexDoc, and stops after that node.

Both hosts use the same [options](schema.json). Plugin values override host globals.

| Option | Default | Meaning |
| --- | --- | --- |
| `lineWidth` | 100 | Soft wrapping target for arguments, collections, field lists and conditions |
| `indentWidth` | 2 | Spaces per level, capped at 24 |
| `useTabs` | false | Indent with tabs |
| `newLineKind` | lf | lf, crlf or auto |
| `formatApexDoc` | true | Format documentation and embedded examples |

## SOQL options

Standalone and embedded queries support aliased subqueries and `SET OPTIONS`. Option lists wrap at the configured line width.

```soql
SELECT Id, Name
FROM Sample__dll
WHERE Name != ''
SET OPTIONS (dataspace = 'default', honorEmptyStrings = TRUE)
```

A whole options object can be bound with `SET OPTIONS :opts`. Standalone and embedded queries support Apex expressions such as `SET OPTIONS :builder.build()`. In standalone SOQL, option values also accept named placeholders such as `:flag` for dynamic query templates. Apex string literals containing dynamic queries are preserved verbatim.

## Typed syntax and documentation

The [Rust AST and runnable example](src/ast.rs) use borrowed views over one Tree-sitter tree. Start with `Ast::parse(source, extension)`. Use `declarations()` for Apex types and triggers, `statements()` for scripts and `query()` for standalone SOQL or SOSL. The views expose generic and array types, annotations, loop fields, branches, switch patterns, exceptions, collection entries and DML modes.

For arrays, `TypeRef::array_rank()` counts declared dimensions. In `new Integer[2][0]`, `indexed()` returns the allocation and index `0`. On the allocation, `array_dimensions()` yields the size `2`. For literals such as `new Integer[]{1,2}`, it yields `None` for each empty bracket pair. Use `entries()` for initializer values.

Constructor statements include explicit `this(...)` and `super(...)` calls in source order. Use `constructor_target()` and `constructor_arguments()` to inspect them.

For a query, clause or predicate, `binds()` returns expressions in source order within the current query scope. Visit `subqueries()` for child scopes or use `all_binds()` to include every nested bind in source order. A clause’s `bind()` returns only a direct argument such as `SET OPTIONS :opts` or `WITH DIVISION = :settings.division`. Use `predicate()` for filter trees and `returning()` for object-specific SOSL fields and clauses.

On a `GROUP BY` clause, `grouping()` returns the mode (plain, rollup or cube) and an iterator over grouping expressions in source order. Use `having()` for the separate group filter. On an `ORDER BY` clause, `sort_keys()` yields each expression with its explicit direction and null placement. Omitted modifiers are `None`. For SOQL and SOSL, `category_filters()` returns the group and operator of each data category filter. Its `categories()` iterator yields the original names in order. For Knowledge queries, `updates()` yields each `TRACKING` or `VIEWSTAT` option with its original syntax in source order.

A declaration’s `doc()` parses its immediately preceding [ApexDoc](src/apexdoc.rs). The description uses leading prose or falls back to `@description`. Display text resolves link labels and removes inline code and literal delimiters. The first nonempty line after `@group` supplies the full group name. The original markup, repeated tags, unknown tags and absolute UTF-8 ranges remain available. Use `tags_of()`, `parameter()` and `inline_in()` to inspect documentation. An inline code tag’s `code()` parses the snippet on demand with positions relative to the snippet. See the [AST tests](tests/ast.rs) for examples.

Use `.apex` for anonymous statements and snippets. A `.cls` file accepts a single type or trigger, and a `.trigger` file accepts a trigger.

## Current limits

Experimental. This is a syntax formatter, not an Apex compiler. It formats entire UTF-8 files up to 4 MiB and limits syntax nesting to 160 levels. A range request leaves the file unchanged. The formatter reparses changed output and rejects unexpected structural or literal changes. The parser accepts syntax used by the Salesforce standard library and Jorje fixtures, including qualified class names and extension flags. Reserved declaration names in some generated stubs are rejected. Member access such as `Database.delete(records)` remains valid. It does not validate object permissions, clause availability or option types for a particular org or API version.

## Parser compatibility

The [Jorje audit](docs/jorje.md) records the original differences and their resolution. The 78 original probes run in the Rust test suite. The [expanded review](docs/jorje-review.md) covers 1,782 additional opt-in cases and the intentional differences. The [cross-context audit](docs/jorje-gaps.md) covers 7,236 more cases, including known formatting and AST discrepancies. The optional comparison tool uses Java during development. Neither Java nor Jorje is part of the plugin build or runtime.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
./scripts/build.sh
BIOME=/path/to/biome DPRINT=/path/to/dprint ./scripts/smoke.sh
```

The smoke test uses disposable files to verify both hosts agree on all five extensions and Biome reports lint warnings. The executables default to `biome` and `dprint` on PATH. For native inspection, run `cargo run --example tree -- 'SELECT Id FROM Account' soql` to print a parse tree.

`cargo run --example format -- Demo.cls` prints formatted source after checking that a second pass leaves it unchanged. With multiple paths, the command checks every file silently on success. It leaves files untouched and exits with a nonzero status if any file cannot be read, fails formatting or changes on the second pass.
