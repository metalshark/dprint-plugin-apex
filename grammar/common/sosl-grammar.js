"use strict";
const { ci, commaJoined1 } = require("./common");

module.exports = {
  sosl_query_body: ($) =>
    seq(
      $.find_clause,
      optional($.in_clause),
      optional($.returning_clause),
      repeat(alias($.sosl_with_clause, $.with_clause)),
      optional($.sosl_using_clause),
      optional($.limit_clause),
      optional($.update_clause),
    ),
  // FIND
  find_clause: ($) =>
    seq(
      ci("FIND"),
      choice(
        $.bound_apex_expression,
        $.string_literal,
        seq($.term_separator_start, $.term, $.term_separator_end),
      ),
    ),

  in_clause: ($) => seq(ci("IN"), $.in_type, ci("FIELDS")),
  in_type: ($) =>
    choice(
      ci("ALL"),
      ci("EMAIL"),
      ci("NAME"),
      ci("PHONE"),
      ci("SIDEBAR"),
    ),

  term_separator_start: () => "{",
  term_separator_end: () => "}",
  // Slash sequences inside API search terms are text, including // and /*.
  // Pair phrase quotes inside the same token so escaped quotes stay literal.
  term: () =>
    token.immediate(prec(1, /(\\[^\r\n]|[^}"\\]|"(\\[^\r\n]|[^}"\\])*")+/)),

  returning_clause: ($) => seq(ci("RETURNING"), commaJoined1($.sobject_return)),

  sobject_return: ($) =>
    seq(
      field("object", choice($.identifier, $.dotted_identifier)),
      optional(
        seq(
          "(",
          $.selected_fields,
          optional($.using_clause),
          optional($.where_clause),
          optional($.order_by_clause),
          optional($._paging),
          ")",
        ),
      ),
    ),

  selected_fields: ($) =>
    commaJoined1(
      choice(
        $._value_expression,
        $.fields_expression,
        alias($.sosl_field_alias, $.alias_expression),
      ),
    ),
  sosl_field_alias: ($) =>
    seq($.function_expression, field("alias", $.identifier)),

  using_phrase_search: ($) => ci("PHRASE SEARCH"),
  using_advanced_search: ($) => ci("ADVANCED SEARCH"),

  sosl_using_clause: ($) =>
    seq(
      ci("USING"),
      choice(
        $.using_phrase_search,
        $.using_advanced_search,
        seq($.identifier, ci("SEARCH")),
      ),
    ),

  with_division_expression: ($) =>
    seq(ci("DIVISION"), "=", choice($.bound_apex_expression, $.string_literal)),
  with_highlight: ($) => ci("HIGHLIGHT"),
  with_metadata_expression: ($) => seq(ci("METADATA"), "=", $.string_literal),
  with_network_expression: ($) =>
    seq(
      ci("NETWORK"),
      choice(
        seq("=", choice(alias($.query_string, $.string_literal), $.null_literal)),
        seq(ci("IN"), alias($.network_id_list, $.comparable_list)),
      ),
    ),
  network_id_list: ($) =>
    seq("(", commaJoined1(alias($.query_string, $.string_literal)), ")"),
  with_pricebook_expression: ($) =>
    seq(
      ci("PricebookId"),
      choice(
        seq("=", choice($.string_literal, $.null_literal)),
        seq(ci("IN"), $.comparable_list),
      ),
    ),
  with_snippet_expression: ($) =>
    seq(
      ci("SNIPPET"),
      optional(
        seq("(", ci("target_length"), "=", field("length", alias(/-?\d+/, $.int)), ")"),
      ),
    ),
  with_spell_correction_expression: ($) =>
    seq(ci("SPELL_CORRECTION"), "=", $.boolean),

  sosl_with_type: ($) =>
    choice(
      $.with_data_cat_expression,
      $.with_division_expression,
      $.with_highlight,
      $.with_metadata_expression,
      $.with_network_expression,
      $.with_pricebook_expression,
      $.with_snippet_expression,
      $.with_spell_correction_expression,
      seq(
        $.identifier,
        optional(
          choice(
            seq("=", choice($.boolean, $.string_literal, $.null_literal)),
            seq(ci("IN"), $.comparable_list),
            seq("(", $.with_argument, ")"),
          ),
        ),
      ),
    ),

  sosl_with_clause: ($) =>
    seq(ci("WITH"), alias($.sosl_with_type, $.with_type)),

  ...require("./soql-grammar"),
};
