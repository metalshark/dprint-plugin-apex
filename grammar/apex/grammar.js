"use strict";
// Adapted from https://github.com/tree-sitter/tree-sitter-java/blob/master/grammar.js
const { ci, commaJoined, commaJoined1 } = require("../common/common.js");

const LANG = "apex";

// SOSL includes SOQL as a sub-type
const soslGrammar = require("../common/sosl-grammar.js");
// At the start of a script FIND may also be an Apex name.
const apexName = ($) => choice($.identifier, alias(ci("FIND"), $.identifier));

const stringEscape = /\\(?:[nNrRtTbBfFsS"'\\]|[uU][a-fA-F0-9]{4})/;
const blockComment = seq("/*", /[^*]*\*+([^/*][^*]*\*+)*/, "/");
const lineComment = seq("//", /[^\r\n]*/);
// A single token disambiguates shifts from lower-precedence comparisons.
const operatorGap = repeat(choice(/\s/, blockComment, seq(lineComment, /[\r\n]/)));
const compound = ([first, ...rest]) =>
  token(seq(first, ...rest.flatMap((sign) => [operatorGap, sign])));

const PREC = {
  // https://developer.salesforce.com/docs/atlas.en-us.apexcode.meta/apexcode/langCon_apex_expressions_operators_precedence.htm
  COMMENT: 0, // //  /*  */
  ASSIGN: 1, // =  += -=  *=  /=  &=  ^=  |=  <<=  >>=  >>>=
  TERNARY: 3, // ? :
  NULL_COALESCE: 4, // ??
  OR: 5, // ||
  AND: 6, // &&
  BIT_OR: 7, // |
  BIT_XOR: 8, // ^
  BIT_AND: 9, // &
  REL: 11, // Jorje groups equality and relational comparisons left to right
  SHIFT: 12, // <<  >>  >>>
  ADD: 13, // +  -
  MULT: 14, // *  /
  CAST: 15, // (Type)
  OBJ_INST: 15, // new
  UNARY: 16, // ++a  --a  a++  a--  +  -  !  ~
  ARRAY: 17, // [Index]
  OBJ_ACCESS: 17, // .
  PARENS: 18, // (Expression)
};

module.exports = grammar({
  name: LANG,

  extras: ($) => [$.line_comment, $.block_comment, /\s/],

  supertypes: ($) => [
    $.expression,
    $.declaration,
    $.statement,
    $.primary_expression,
    $._literal,
    $._type,
    $._simple_type,
    $._unannotated_type,
    $.comment,
  ],

  inline: ($) => [$._simple_type, $._class_body_declaration],

  word: ($) => $.identifier,

  conflicts: ($) => [
    [$._unannotated_type, $.primary_expression],
    [$._unannotated_type, $.primary_expression, $.scoped_type_identifier],
    [$._unannotated_type, $.scoped_type_identifier],
    [$._unannotated_type, $.generic_type],
    [$._unannotated_type, $.type_parameter],
    [$.generic_type, $.primary_expression],
    [$._property_navigation, $.explicit_constructor_invocation],
    [$.map_initializer, $.array_initializer],
    [$.primary_expression, $.java_field_access],
    [$._unannotated_type, $.java_type],
    [$._unannotated_type, $.java_type, $.scoped_type_identifier],
    [$.generic_type, $.java_type],
    [$.from_clause],
    // The next token distinguishes source aliases from ORDER BY, OFFSET and ALL ROWS.
    [$._source, $.storage_alias],
    [$.type_of_clause, $.field_identifier],
  ],

  rules: {
    //////////////////////////
    parser_output: ($) =>
      choice(repeat($.statement), $.soql_query_body, $.sosl_query_body),

    // Expressions

    expression: ($) =>
      choice(
        $.assignment_expression,
        $.binary_expression,
        $.instanceof_expression,
        $.ternary_expression,
        $.update_expression,
        $.primary_expression,
        $.unary_expression,
        $.cast_expression,
        $.dml_expression,
      ),

    query_expression: ($) =>
      seq("[", choice($.soql_query_body, $.sosl_query_body), "]"),

    dml_expression: ($) =>
      prec.right(
        choice(
          seq(
            $.dml_type,
            optional(
              field("security_mode", seq(ci("as"), $.dml_security_mode)),
            ),
            field("target", $.expression),
          ),
          seq(
            alias($.upsert_dml_type, $.dml_type),
            optional(
              field("security_mode", seq(ci("as"), $.dml_security_mode)),
            ),
            field("target", $.expression),
            optional(field("upsert_key", $._unannotated_type)),
          ),
          seq(
            alias($.merge_dml_type, $.dml_type),
            optional(
              field("security_mode", seq(ci("as"), $.dml_security_mode)),
            ),
            field("target", $.expression),
            " ",
            field("merge_with", $.expression),
          ),
        ),
      ),

    dml_type: ($) => choice($.insert, $.update, $.delete, $.undelete),

    merge_dml_type: ($) => $.merge,
    upsert_dml_type: ($) => $.upsert,

    insert: ($) => ci("insert"),
    update: ($) => ci("update"),
    delete: ($) => ci("delete"),
    merge: ($) => ci("merge"),
    undelete: ($) => ci("undelete"),
    upsert: ($) => ci("upsert"),

    dml_security_mode: ($) => choice($.user, $.system),

    user: ($) => ci("user"),
    system: ($) => ci("system"),

    cast_expression: ($) =>
      prec(
        PREC.CAST,
        seq("(", field("type", $._type), ")", field("value", $.expression)),
      ),

    assignment_expression: ($) =>
      prec.right(
        PREC.ASSIGN,
        seq(
          field("left", $.expression),
          field(
            "operator",
            alias(
              choice(
                "=",
                "+=",
                "-=",
                "*=",
                "/=",
                "&=",
                "|=",
                "^=",
                compound("<<="),
                compound(">>="),
                compound(">>>="),
              ),
              $.assignment_operator,
            ),
          ),
          field("right", $.expression),
        ),
      ),

    binary_expression: ($) =>
      choice(
        ...[
          [">", PREC.REL],
          ["<", PREC.REL],
          [alias(compound(">="), ">="), PREC.REL],
          [alias(compound("<="), "<="), PREC.REL],
          ["==", PREC.REL],
          ["===", PREC.REL],
          ["!=", PREC.REL],
          ["<>", PREC.REL],
          ["!==", PREC.REL],
          ["&&", PREC.AND],
          ["||", PREC.OR],
          ["??", PREC.NULL_COALESCE],
          ["+", PREC.ADD],
          ["-", PREC.ADD],
          ["*", PREC.MULT],
          ["/", PREC.MULT],
          ["&", PREC.BIT_AND],
          ["|", PREC.BIT_OR],
          ["^", PREC.BIT_XOR],
          [alias(compound("<<"), "<<"), PREC.SHIFT],
          [alias(compound(">>"), ">>"), PREC.SHIFT],
          [alias(compound(">>>"), ">>>"), PREC.SHIFT],
        ].map(([operator, precedence]) =>
          prec.left(
            precedence,
            seq(
              field("left", $.expression),
              field("operator", operator),
              field("right", $.expression),
            ),
          ),
        ),
      ),

    instanceof_expression: ($) =>
      prec(
        PREC.REL,
        seq(
          field("left", $.expression),
          ci("instanceof"),
          field("right", $._type),
        ),
      ),

    inferred_parameters: ($) => seq("(", commaJoined1($.identifier), ")"),

    ternary_expression: ($) =>
      prec.right(
        PREC.TERNARY,
        seq(
          field("condition", $.expression),
          "?",
          field("consequence", $.expression),
          ":",
          field("alternative", $.expression),
        ),
      ),

    unary_expression: ($) =>
      prec.left(
        PREC.UNARY,
        seq(
          field("operator", choice("+", "-", "!", "~")),
          field("operand", $.expression),
        ),
      ),

    update_expression: ($) =>
      prec.left(
        PREC.UNARY,
        choice(
          // Post (in|de)crement is evaluated before pre (in|de)crement
          seq(
            field("operand", $.expression),
            field("operator", $.update_operator),
          ),
          seq(
            field("operator", $.update_operator),
            field("operand", $.expression),
          ),
        ),
      ),

    update_operator: ($) => choice("++", "--"),

    primary_expression: ($) =>
      choice(
        $._literal,
        $.class_literal,
        $.this,
        apexName($),
        $.parenthesized_expression,
        $.object_creation_expression,
        $.field_access,
        $.java_field_access,
        $.array_access,
        $.method_invocation,
        $.array_creation_expression,
        $.map_creation_expression,
        $.query_expression,
        $.version_expression,
      ),

    array_creation_expression: ($) =>
      prec.right(
        seq(
          ci("new"),
          field("type", $._simple_type),
          choice(
            // A following subscript indexes the newly created list.
            field("dimensions", $.dimensions_expr),
            seq(
              field("dimensions", $.dimensions),
              field("value", $.array_initializer),
            ),
            seq(field("value", $.array_initializer)),
          ),
        ),
      ),

    map_creation_expression: ($) =>
      prec.right(
        seq(
          ci("new"),
          field("type", $._simple_type),
          seq(field("value", $.map_initializer)),
        ),
      ),

    dimensions_expr: ($) => seq("[", $.expression, "]"),

    parenthesized_expression: ($) => seq("(", $.expression, ")"),

    // Prefer a type literal when Name.class also parses as member access.
    class_literal: ($) =>
      prec.dynamic(1, seq(field("type", $._unannotated_type), ".", ci("class"))),

    object_creation_expression: ($) =>
      prec.right(
        seq(
          ci("new"),
          field("type_arguments", optional($.type_arguments)),
          field("type", $._simple_type),
          field("arguments", $.argument_list),
          optional($.class_body),
        ),
      ),

    field_access: ($) =>
      seq(
        field("object", choice($.primary_expression, $.super)),
        $._property_navigation,
        field("field", choice($.identifier, $.this)),
      ),

    java_field_access: ($) =>
      seq(token(seq(ci("java"), /[\s\n]*/, ":")), $.field_access),

    _property_navigation: ($) => choice($.safe_navigation_operator, "."),

    safe_navigation_operator: ($) => "?.",

    array_access: ($) =>
      seq(
        field("array", $.primary_expression),
        "[",
        field("index", $.expression),
        "]",
      ),

    method_invocation: ($) =>
      seq(
        choice(
          field("name", apexName($)),
          seq(
            field("object", choice($.primary_expression, $.super)),
            $._property_navigation,
            field("type_arguments", optional($.type_arguments)),
            field(
              "name",
              choice($.identifier, alias(ci("this"), $.identifier)),
            ),
          ),
        ),
        field("arguments", $.argument_list),
      ),

    argument_list: ($) => seq("(", commaJoined($.expression), ")"),

    type_arguments: ($) => seq("<", commaJoined($._type), ">"),

    dimensions: ($) => prec.right(repeat1(seq("[", "]"))),

    version_expression: ($) =>
      seq(
        ci("Package"),
        ".",
        ci("Version"),
        ".",
        choice(ci("Request"), field("version_num", $.version_number)),
      ),

    version_number: ($) => seq(/\d+/, ".", /\d+/),

    switch_expression: ($) =>
      seq(
        ci("switch"),
        ci("on"),
        field("condition", $.expression),
        field("body", $.switch_block),
      ),

    switch_block: ($) => seq("{", repeat($.switch_rule), "}"),

    switch_rule: ($) => seq($.switch_label, $.block),

    switch_label: ($) =>
      seq(
        ci("when"),
        choice(
          // SObject type var syntax
          $.when_sobject_type,
          commaJoined1($.expression),
          ci("else"),
        ),
      ),

    when_sobject_type: ($) =>
      seq(
        field("type", $._unannotated_type),
        // Query keywords can win tokenization after an unqualified type.
        field(
          "name",
          choice(
            $.identifier,
            ...["set", "with", "bind", "returning"].map((word) =>
              alias(ci(word), $.identifier),
            ),
          ),
        ),
      ),

    // Statements

    statement: ($) =>
      choice(
        $.declaration,
        $.expression_statement,
        $.if_statement,
        $.while_statement,
        $.for_statement,
        $.enhanced_for_statement,
        $.block,
        $.do_statement,
        $.break_statement,
        $.continue_statement,
        $.return_statement,
        $.switch_expression,
        $.local_variable_declaration,
        $.throw_statement,
        $.try_statement,
        $.run_as_statement,
        $.explicit_constructor_invocation,
      ),

    block: ($) => seq("{", repeat($.statement), "}"),

    expression_statement: ($) => seq($.expression, ";"),

    do_statement: ($) =>
      seq(
        ci("do"),
        field("body", $.block),
        ci("while"),
        field("condition", $.parenthesized_expression),
        ";",
      ),

    break_statement: ($) => seq(ci("break"), optional($.identifier), ";"),

    continue_statement: ($) => seq(ci("continue"), optional($.identifier), ";"),

    return_statement: ($) => seq(ci("return"), optional($.expression), ";"),

    throw_statement: ($) => seq(ci("throw"), $.expression, ";"),

    try_statement: ($) =>
      seq(
        ci("try"),
        field("body", $.block),
        choice(
          seq(repeat1($.catch_clause), optional($.finally_clause)),
          $.finally_clause,
        ),
      ),

    catch_clause: ($) =>
      seq(ci("catch"), "(", field("parameter", $.formal_parameter), ")", field("body", $.block)),

    finally_clause: ($) => seq(ci("finally"), $.block),

    if_statement: ($) =>
      prec.right(
        seq(
          ci("if"),
          field("condition", $.parenthesized_expression),
          field("consequence", $.statement),
          optional(seq(ci("else"), field("alternative", $.statement))),
        ),
      ),

    while_statement: ($) =>
      seq(
        ci("while"),
        field("condition", $.parenthesized_expression),
        field("body", choice($.statement, ";")),
      ),

    for_statement: ($) =>
      seq(
        ci("for"),
        "(",
        choice(
          field("init", $.local_variable_declaration),
          seq(commaJoined(field("init", $.expression)), ";"),
        ),
        field("condition", optional($.expression)),
        ";",
        optional(field("update", $.expression)),
        ")",
        field("body", choice($.statement, ";")),
      ),

    enhanced_for_statement: ($) =>
      seq(
        ci("for"),
        "(",
        field("type", $._unannotated_type),
        $._variable_declarator_id,
        ":",
        field("value", $.expression),
        ")",
        field("body", choice($.statement, ";")),
      ),

    run_as_statement: ($) =>
      seq(
        field("object", $.primary_expression),
        $._property_navigation,
        field("name", $.identifier),
        field("user", $.argument_list),
        $.block,
      ),

    annotation: ($) =>
      seq(
        "@",
        field("name", $.identifier),
        optional(field("arguments", $.annotation_argument_list)),
      ),

    annotation_argument_list: ($) =>
      seq(
        "(",
        choice(
          field("value", choice($.string_literal, $.multi_line_string_literal)),
          repeat($.annotation_key_value),
        ),
        ")",
      ),
    annotation_key_value: ($) =>
      seq(
        field("key", $.identifier),
        alias("=", $.assignment_operator),
        field("value", $._element_value),
      ),

    _element_value: ($) =>
      choice($.string_literal, $.multi_line_string_literal, $.boolean),

    // Declarations

    declaration: ($) =>
      choice(
        $.class_declaration,
        $.trigger_declaration,
        $.interface_declaration,
        $.enum_declaration,
        $.method_declaration,
      ),

    enum_declaration: ($) =>
      seq(
        optional($.modifiers),
        ci("enum"),
        field("name", $.identifier),
        field("interfaces", optional($.interfaces)),
        field("body", $.enum_body),
      ),

    enum_body: ($) => seq("{", commaJoined($.enum_constant), "}"),

    enum_constant: ($) =>
      choice(
        seq(optional($.modifiers), field("name", $.identifier)),
        // These contextual names can also start a modifier.
        field("name", choice(
          ...["with", "without", "inherited", "transient"].map((word) =>
            alias(ci(word), $.identifier),
          ),
        )),
      ),

    class_declaration: ($) =>
      seq(
        optional($.modifiers),
        ci("class"),
        // The Salesforce standard library ships qualified inner-class stubs.
        field("name", choice($.identifier, $.dotted_identifier)),
        optional(field("type_parameters", $.type_parameters)),
        optional(field("superclass", $.superclass)),
        optional(field("interfaces", $.interfaces)),
        field("body", $.class_body),
      ),

    trigger_declaration: ($) =>
      seq(
        ci("trigger"),
        field("name", $.identifier),
        ci("on"),
        field("object", choice($.identifier, $.dotted_identifier)),
        optional(ci("bulk")),
        field("events", $.trigger_event_list),
        field("body", $.trigger_body),
      ),

    trigger_event_list: ($) => seq("(", commaJoined1($._trigger_event), ")"),

    _trigger_event: ($) =>
      choice(
        $.before_insert,
        $.before_update,
        $.before_delete,
        $.after_insert,
        $.after_update,
        $.after_delete,
        $.before_undelete,
        $.after_undelete,
      ),

    before_insert: ($) => ci("before insert"),
    before_update: ($) => ci("before update"),
    before_delete: ($) => ci("before delete"),
    after_insert: ($) => ci("after insert"),
    after_update: ($) => ci("after update"),
    after_delete: ($) => ci("after delete"),
    before_undelete: ($) => ci("before undelete"),
    after_undelete: ($) => ci("after undelete"),

    trigger_body: ($) => $.block,

    modifiers: ($) => repeat1(choice($.annotation, $.modifier)),

    modifier: ($) =>
      choice(
        $.global,
        $.public,
        $.testMethod,
        $.webservice,
        $.protected,
        $.override,
        $.private,
        $.virtual,
        $.abstract,
        $.static,
        $.final,
        $.transient,
        $.with_sharing,
        $.without_sharing,
        $.inherited_sharing,
      ),

    global: ($) => ci("global"),
    public: ($) => ci("public"),
    testMethod: ($) => ci("testMethod"),
    webservice: ($) => ci("webservice"),
    protected: ($) => ci("protected"),
    override: ($) => ci("override"),
    private: ($) => ci("private"),
    virtual: ($) => ci("virtual"),
    abstract: ($) => ci("abstract"),
    static: ($) => ci("static"),
    final: ($) => ci("final"),
    transient: ($) => ci("transient"),
    with_sharing: ($) => ci("with sharing"),
    without_sharing: ($) => ci("without sharing"),
    inherited_sharing: ($) => ci("inherited sharing"),

    type_parameters: ($) => seq("<", commaJoined1($.type_parameter), ">"),

    type_parameter: ($) =>
      alias(choice($.identifier, ci("FIND")), $.type_identifier),

    superclass: ($) => seq(ci("extends"), $._type),

    interfaces: ($) => seq(ci("implements"), $.type_list),

    type_list: ($) => seq($._type, repeat(seq(",", $._type))),

    class_body: ($) => seq("{", repeat($._class_body_declaration), "}"),

    _class_body_declaration: ($) =>
      choice(
        $.field_declaration,
        $.method_declaration,
        $.class_declaration,
        $.interface_declaration,
        $.enum_declaration,
        $.instance_initializer,
        $.static_initializer,
        $.constructor_declaration,
      ),

    instance_initializer: ($) => field("body", $.block),

    static_initializer: ($) => seq(ci("static"), field("body", $.block)),

    constructor_declaration: ($) =>
      seq(
        optional($.modifiers),
        $._constructor_declarator,
        field("body", $.constructor_body),
      ),

    _constructor_declarator: ($) =>
      seq(
        field("type_parameters", optional($.type_parameters)),
        field("name", choice($.identifier, $.scoped_type_identifier)),
        field("parameters", $.formal_parameters),
      ),

    constructor_body: ($) => seq("{", repeat($.statement), "}"),

    explicit_constructor_invocation: ($) =>
      seq(
        choice(
          seq(
            field("type_arguments", optional($.type_arguments)),
            field("constructor", choice($.this, $.super)),
          ),
          seq(
            field("object", choice($.primary_expression)),
            ".",
            field("type_arguments", optional($.type_arguments)),
            field("constructor", $.super),
          ),
        ),
        field("arguments", $.argument_list),
        ";",
      ),

    field_declaration: ($) =>
      seq(
        optional($.modifiers),
        field("type", $._unannotated_type),
        choice(
          seq($._variable_declarator_list, ";"),
          seq(
            field("declarator", alias($._variable_declarator_id, $.variable_declarator)),
            field("body", $.accessor_list),
          ),
        ),
      ),

    interface_declaration: ($) =>
      seq(
        optional($.modifiers),
        ci("interface"),
        field("name", $.identifier),
        field("type_parameters", optional($.type_parameters)),
        optional($.extends_interfaces),
        field("body", $.interface_body),
      ),

    extends_interfaces: ($) => seq(ci("extends"), $._type),

    interface_body: ($) =>
      seq(
        "{",
        repeat(
          choice(
            $.constant_declaration,
            $.enum_declaration,
            $.method_declaration,
            $.class_declaration,
            $.interface_declaration,
            ";",
          ),
        ),
        "}",
      ),

    constant_declaration: ($) =>
      seq(
        optional($.modifiers),
        field("type", $._unannotated_type),
        $._variable_declarator_list,
        ";",
      ),

    _variable_declarator_list: ($) =>
      commaJoined1(field("declarator", $.variable_declarator)),

    variable_declarator: ($) =>
      seq(
        $._variable_declarator_id,
        optional(
          seq(alias("=", $.assignment_operator), field("value", $.expression)),
        ),
      ),

    _variable_declarator_id: ($) => field("name", $.identifier),

    map_key_initializer: ($) => seq($.expression, "=>", $.expression),

    array_initializer: ($) => seq("{", commaJoined($.expression), "}"),

    map_initializer: ($) => seq("{", commaJoined($.map_key_initializer), "}"),

    // Types

    _type: ($) => choice($._unannotated_type, $.annotated_type),

    _unannotated_type: ($) => choice($._simple_type, $.array_type),

    void_type: ($) => ci("void"),

    _simple_type: ($) =>
      choice(
        $.void_type,
        $.boolean_type,
        alias(choice($.identifier, ci("FIND")), $.type_identifier),
        $.scoped_type_identifier,
        $.java_type,
        $.generic_type,
      ),

    annotated_type: ($) => seq(repeat1($.annotation), $._unannotated_type),

    scoped_type_identifier: ($) =>
      seq(
        choice(
          alias(choice($.identifier, ci("FIND")), $.type_identifier),
          $.scoped_type_identifier,
          $.generic_type,
        ),
        ".",
        repeat($.annotation),
        alias(choice($.identifier, ci("FIND")), $.type_identifier),
      ),

    generic_type: ($) =>
      seq(
        choice(
          alias(choice($.identifier, ci("FIND")), $.type_identifier),
          $.scoped_type_identifier,
        ),
        $.type_arguments,
      ),

    array_type: ($) =>
      seq(
        field("element", $._unannotated_type),
        field("dimensions", $.dimensions),
      ),

    java_type: ($) =>
      seq(token(seq(ci("java"), /[\s\n]*/, ":")), $.scoped_type_identifier),

    boolean_type: ($) => "boolean",

    formal_parameters: ($) => seq("(", commaJoined($.formal_parameter), ")"),

    formal_parameter: ($) =>
      seq(
        optional($.modifiers),
        field("type", $._unannotated_type),
        optional(field("variadic", "...")),
        $._variable_declarator_id,
      ),

    // Prefer declarations over the ambiguous pair of comparisons in List<T> x.
    local_variable_declaration: ($) =>
      prec.dynamic(
        1,
        seq(
          optional($.modifiers),
          field("type", $._unannotated_type),
          $._variable_declarator_list,
          ";",
        ),
      ),

    method_declaration: ($) =>
      seq(
        optional($.modifiers),
        field("type", $._unannotated_type),
        field("name", $.identifier),
        field("parameters", $.formal_parameters),
        choice(field("body", $.block), ";"),
      ),

    this: ($) => ci("this"),

    super: ($) => ci("super"),

    // http://stackoverflow.com/questions/13014947/regex-to-match-a-c-style-multiline-comment/36328890#36328890
    comment: ($) => choice($.line_comment, $.block_comment),

    line_comment: ($) => token(prec(PREC.COMMENT, lineComment)),

    block_comment: ($) => token(prec(PREC.COMMENT, blockComment)),

    accessor_list: ($) => seq("{", repeat1($.accessor_declaration), "}"),

    accessor_declaration: ($) =>
      seq(
        optional($.modifiers),
        field("accessor", choice(ci("get"), ci("set"))),
        choice(field("body", $.block), ";"),
      ),

    ...soslGrammar,
    // https://docs.oracle.com/javase/specs/jls/se8/html/jls-3.html#jls-IdentifierChars
    identifier: ($) => /[\p{L}_$][\p{L}\p{Nd}_$]*/,

    // Literals

    _literal: ($) =>
      choice(
        $.int,
        alias(/\d+[lL]/, $.int),
        $.decimal_floating_point_literal,
        $.boolean,
        $.string_literal,
        $.multi_line_string_literal,
        $.null_literal,
      ),

    int: () => /\d+/,
    decimal_floating_point_literal: () => /(?:\d+\.\d+|\.\d+)[dD]?/,
    string_literal: () =>
      token(seq("'", repeat(choice(stringEscape, /[^\\'\r\n]/)), "'")),

    // Allow one or two apostrophes before each non-quote or escape. A quote
    // immediately before the closing delimiter must itself be escaped.
    multi_line_string_literal: () =>
      token(seq(
        "'''",
        /\r\n?|\n/,
        repeat(seq(optional(/''?/), choice(/[^'\\]/, stringEscape, /\\(\r\n?|\n)/))),
        "'''",
      )),
  },
});
