//! Borrowed views of one syntax tree. All ranges are UTF-8 offsets into the input.
//!
//! ```
//! use dprint_plugin_apex::ast::Ast;
//!
//! let source = "class C { /** @param id Record key */ Account find(Id id) {
//!     return [SELECT Id FROM Account WHERE Id=:id];
//! } }";
//! let tree = Ast::parse(source, "cls")?;
//! let class = tree.declarations().next().unwrap();
//! let method = class.members().next().unwrap();
//! let doc = method.doc().unwrap();
//! assert_eq!(doc.parameter("id").unwrap().description, "Record key");
//! let ret = method.statements().next().unwrap();
//! let query = ret.expression().unwrap().query().unwrap();
//! assert_eq!(query.binds().next().unwrap().text(), "id");
//! # Ok::<(), String>(())
//! ```
use crate::{apexdoc::ApexDoc, syntax};
use std::ops::Range;
use tree_sitter::{Node, Tree};

pub struct Ast<'s> {
    source: &'s str,
    tree: Tree,
}

impl<'s> Ast<'s> {
    pub fn parse(source: &'s str, extension: &str) -> Result<Self, String> {
        let tree = syntax::validated_tree(source, extension)?;
        Ok(Self { source, tree })
    }

    pub fn declarations(&self) -> impl Iterator<Item = Declaration<'_>> {
        self.root().children().filter_map(Syntax::declaration)
    }
    pub fn statements(&self) -> impl Iterator<Item = Statement<'_>> {
        self.root().children().filter_map(Syntax::statement)
    }
    pub fn query(&self) -> Option<Query<'_>> {
        self.root().children().find_map(Syntax::query)
    }
    pub fn root(&self) -> Syntax<'_> {
        Syntax::new(self.tree.root_node(), self.source)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Syntax<'a> {
    node: Node<'a>,
    source: &'a str,
}

impl<'a> Syntax<'a> {
    pub(crate) fn new(node: Node<'a>, source: &'a str) -> Self {
        Self { node, source }
    }
    fn wrap(self, node: Node<'a>) -> Self {
        Self { node, ..self }
    }
    pub fn kind(self) -> &'a str {
        self.node.kind()
    }
    pub fn range(self) -> Range<usize> {
        self.node.byte_range()
    }
    pub fn text(self) -> &'a str {
        &self.source[self.range()]
    }
    pub fn field(self, field: &str) -> Option<Self> {
        self.node.child_by_field_name(field).map(|n| self.wrap(n))
    }
    pub fn parent(self) -> Option<Self> {
        self.node.parent().map(|n| self.wrap(n))
    }
    pub fn children(self) -> impl Iterator<Item = Self> {
        self.named_children(None)
    }
    fn expression_list(self, field: &str) -> impl Iterator<Item = Expression<'a>> + use<'a> {
        self.field(field)
            .into_iter()
            .flat_map(Syntax::children)
            .filter_map(Syntax::expression)
    }
    fn named_children(self, field: Option<&'static str>) -> impl Iterator<Item = Self> {
        let mut cursor = self.node.walk();
        let mut more = cursor.goto_first_child();
        std::iter::from_fn(move || {
            while more {
                let n = cursor.node();
                let matches = field.is_none() || cursor.field_name() == field;
                more = cursor.goto_next_sibling();
                if matches && n.is_named() && !n.is_extra() {
                    return Some(self.wrap(n));
                }
            }
            None
        })
    }
    pub fn child(self, kind: &str) -> Option<Self> {
        self.children().find(|n| n.kind() == kind)
    }
    pub fn visit(self, mut f: impl FnMut(Self)) {
        for n in syntax::nodes(self.node) {
            if n.is_named() && !n.is_extra() {
                f(self.wrap(n))
            }
        }
    }
    pub fn at(self, offset: usize) -> Option<Self> {
        if !self.range().contains(&offset) {
            return None;
        }
        self.node
            .named_descendant_for_byte_range(offset, offset + 1)
            .map(|n| self.wrap(n))
    }
}

// Each cast checks the grammar kind once. Keep punctuation and less frequent
// fields accessible through syntax without copying the underlying nodes.
macro_rules! view {
    ($view:ident, $kind:ident, $cast:ident, $($variant:ident => $pattern:pat),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $kind { $($variant),+ }
        #[derive(Debug, Clone, Copy)]
        pub struct $view<'a> { pub kind: $kind, pub syntax: Syntax<'a> }
        impl<'a> Syntax<'a> {
            pub fn $cast(self) -> Option<$view<'a>> {
                let kind = match self.kind() {
                    $($pattern => $kind::$variant,)+
                    _ => return None,
                };
                Some($view { kind, syntax: self })
            }
        }
    }
}
view!(TypeRef, TypeKind, type_ref,
    Named => "type_identifier" | "boolean_type" | "scoped_type_identifier",
    Generic => "generic_type",
    Array => "array_type",
    Void => "void_type",
    Java => "java_type",
    Annotated => "annotated_type",
);
impl<'a> TypeRef<'a> {
    pub fn arguments(self) -> impl Iterator<Item = Self> {
        self.syntax
            .child("type_arguments")
            .into_iter()
            .flat_map(Syntax::children)
            .filter_map(Syntax::type_ref)
    }
    /// Number of bracket pairs on this type, excluding generic arguments.
    pub fn array_rank(self) -> usize {
        self.syntax.field("dimensions").map_or(0, bracket_count)
    }
    pub fn element(self) -> Option<Self> {
        self.syntax.field("element")?.type_ref()
    }
}
fn bracket_count(dimensions: Syntax) -> usize {
    dimensions
        .node
        .children(&mut dimensions.node.walk())
        .filter(|child| child.kind() == "[")
        .count()
}

view!(Declaration, DeclarationKind, declaration,
    Class => "class_declaration",
    Interface => "interface_declaration",
    Enum => "enum_declaration",
    EnumConstant => "enum_constant",
    Trigger => "trigger_declaration",
    Method => "method_declaration",
    Constructor => "constructor_declaration",
    Field => "field_declaration" | "constant_declaration",
    Accessor => "accessor_declaration",
    Parameter => "formal_parameter",
    Local => "local_variable_declaration",
    InstanceInitializer => "instance_initializer",
    StaticInitializer => "static_initializer",
    Variable => "variable_declarator",
    Annotation => "annotation",
);
view!(Expression, ExpressionKind, expression,
    Binary => "binary_expression",
    Assignment => "assignment_expression",
    Unary => "unary_expression",
    Update => "update_expression",
    Conditional => "ternary_expression",
    InstanceOf => "instanceof_expression",
    Call => "method_invocation",
    Field => "field_access" | "java_field_access",
    Index => "array_access",
    New => "object_creation_expression" | "array_creation_expression" | "map_creation_expression",
    Name => "identifier" | "this" | "super",
    Literal => "int" | "decimal_floating_point_literal" | "string_literal"
        | "multi_line_string_literal" | "boolean" | "null_literal" | "class_literal" | "version_expression",
    Group => "parenthesized_expression",
    Cast => "cast_expression",
    Query => "query_expression",
    Dml => "dml_expression",
);
view!(Statement, StatementKind, statement,
    Block => "block" | "constructor_body" | "switch_block",
    Local => "local_variable_declaration",
    Expression => "expression_statement",
    ConstructorInvocation => "explicit_constructor_invocation",
    If => "if_statement",
    For => "for_statement",
    ForEach => "enhanced_for_statement",
    While => "while_statement",
    Do => "do_statement",
    Switch => "switch_expression",
    Try => "try_statement",
    Throw => "throw_statement",
    Break => "break_statement",
    Continue => "continue_statement",
    Return => "return_statement",
    RunAs => "run_as_statement",
);
view!(Query, QueryKind, query,
    Soql => "soql_query_body",
    Sosl => "sosl_query_body");
view!(Clause, ClauseKind, clause,
    Select => "select_clause",
    From => "from_clause",
    Where => "where_clause",
    With => "with_clause",
    Using => "using_clause" | "sosl_using_clause",
    GroupBy => "group_by_clause",
    Having => "having_clause",
    OrderBy => "order_by_clause",
    Limit => "limit_clause",
    Offset => "offset_clause",
    Bind => "using_lookup_bind_clause",
    For => "for_clause",
    ForUpdate => "for_update_clause",
    Update => "update_clause",
    AllRows => "all_rows_clause",
    SetOptions => "set_options_clause",
    Find => "find_clause",
    In => "in_clause",
    Returning => "returning_clause",
);

impl<'a> Declaration<'a> {
    pub fn name(self) -> Option<Syntax<'a>> {
        self.syntax
            .field("name")
            .or_else(|| self.syntax.field("declarator")?.field("name"))
            .or_else(|| self.syntax.field("accessor"))
    }
    pub fn is_property(self) -> bool {
        self.kind == DeclarationKind::Field && self.body().is_some()
    }
    pub fn initializer(self) -> Option<Expression<'a>> {
        self.syntax.field("value")?.expression()
    }
    pub fn ty(self) -> Option<Syntax<'a>> {
        self.syntax.field("type")
    }
    pub fn body(self) -> Option<Syntax<'a>> {
        self.syntax.field("body")
    }
    pub fn members(self) -> impl Iterator<Item = Self> {
        self.body()
            .into_iter()
            .flat_map(Syntax::children)
            .filter_map(Syntax::declaration)
    }
    pub fn variables(self) -> impl Iterator<Item = Self> {
        self.syntax
            .children()
            .filter(|n| n.kind() == "variable_declarator")
            .filter_map(Syntax::declaration)
    }
    pub fn is_variadic(self) -> bool {
        self.syntax.field("variadic").is_some()
    }
    pub fn parameters(self) -> impl Iterator<Item = Self> {
        self.syntax
            .field("parameters")
            .into_iter()
            .flat_map(Syntax::children)
            .filter_map(Syntax::declaration)
    }
    pub fn annotations(self) -> impl Iterator<Item = Self> {
        self.syntax
            .child("modifiers")
            .into_iter()
            .flat_map(Syntax::children)
            .filter_map(Syntax::declaration)
    }
    pub fn modifiers(self) -> impl Iterator<Item = Syntax<'a>> {
        self.syntax
            .child("modifiers")
            .into_iter()
            .flat_map(Syntax::children)
            .filter(|n| n.kind() == "modifier")
    }
    pub fn annotation_arguments(
        self,
    ) -> impl Iterator<Item = (Option<Syntax<'a>>, Expression<'a>)> {
        self.syntax
            .field("arguments")
            .into_iter()
            .flat_map(Syntax::children)
            .filter_map(|n| Some((n.field("key"), n.field("value").unwrap_or(n).expression()?)))
    }
    pub fn trigger_target(self) -> Option<Syntax<'a>> {
        self.syntax.field("object")
    }
    pub fn events(self) -> impl Iterator<Item = TriggerEvent<'a>> {
        self.syntax
            .children()
            .filter(|n| n.kind() == "trigger_event")
            .filter_map(|n| n.children().find_map(Syntax::trigger_event))
    }
    pub fn statements(self) -> impl Iterator<Item = Statement<'a>> {
        self.body()
            .map(|body| {
                if body.kind() == "trigger_body" {
                    body.child("block").unwrap_or(body)
                } else {
                    body
                }
            })
            .into_iter()
            .flat_map(Syntax::children)
            .filter_map(Syntax::statement)
    }
    pub fn doc(self) -> Option<ApexDoc<'a>> {
        let prev = self.syntax.node.prev_sibling()?;
        if prev.kind() != "block_comment" {
            return None;
        }
        ApexDoc::parse_at(self.syntax.wrap(prev).text(), prev.start_byte())
    }
}
view!(TriggerEvent, TriggerEventKind, trigger_event,
    BeforeInsert => "before_insert", AfterInsert => "after_insert",
    BeforeUpdate => "before_update", AfterUpdate => "after_update",
    BeforeDelete => "before_delete", AfterDelete => "after_delete",
    BeforeUndelete => "before_undelete", AfterUndelete => "after_undelete",
);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DmlKind {
    Insert,
    Update,
    Delete,
    Undelete,
    Merge,
    Upsert,
}
#[derive(Debug, Clone, Copy)]
pub struct Dml<'a> {
    pub kind: DmlKind,
    pub syntax: Syntax<'a>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessMode {
    User,
    System,
}

impl<'a> Expression<'a> {
    pub fn dml(self) -> Option<Dml<'a>> {
        let kind = match self.syntax.child("dml_type")?.children().next()?.kind() {
            "insert" => DmlKind::Insert,
            "update" => DmlKind::Update,
            "delete" => DmlKind::Delete,
            "undelete" => DmlKind::Undelete,
            "merge" => DmlKind::Merge,
            "upsert" => DmlKind::Upsert,
            _ => return None,
        };
        Some(Dml {
            kind,
            syntax: self.syntax,
        })
    }
    pub fn is_safe_navigation(self) -> bool {
        self.syntax.child("safe_navigation_operator").is_some()
    }
    pub fn operand(self) -> Option<Self> {
        match self.kind {
            ExpressionKind::Group => self.syntax.children().find_map(Syntax::expression),
            ExpressionKind::Cast => self.syntax.field("value")?.expression(),
            _ => self.syntax.field("operand")?.expression(),
        }
    }
    pub fn type_ref(self) -> Option<TypeRef<'a>> {
        match self.kind {
            ExpressionKind::InstanceOf => self.syntax.field("right")?.type_ref(),
            _ => self.syntax.field("type")?.type_ref(),
        }
    }
    pub fn conditional(self) -> Option<(Self, Self, Self)> {
        Some((
            self.syntax.field("condition")?.expression()?,
            self.syntax.field("consequence")?.expression()?,
            self.syntax.field("alternative")?.expression()?,
        ))
    }
    pub fn indexed(self) -> Option<(Self, Self)> {
        Some((
            self.syntax.field("array")?.expression()?,
            self.syntax.field("index")?.expression()?,
        ))
    }
    /// One entry per array dimension in source order. Empty brackets yield None.
    pub fn array_dimensions(self) -> impl Iterator<Item = Option<Self>> {
        self.syntax
            .named_children(Some("dimensions"))
            .flat_map(|dim| {
                let (size, count) = if dim.kind() == "dimensions_expr" {
                    (dim.children().find_map(Syntax::expression), 1)
                } else {
                    (None, bracket_count(dim))
                };
                std::iter::repeat_n(size, count)
            })
    }
    pub fn entries(self) -> impl Iterator<Item = (Option<Self>, Self)> {
        self.syntax
            .field("value")
            .filter(|n| matches!(n.kind(), "array_initializer" | "map_initializer"))
            .into_iter()
            .flat_map(Syntax::children)
            .filter_map(|n| {
                if n.kind() == "map_key_initializer" {
                    let mut pair = n.children().filter_map(Syntax::expression);
                    Some((Some(pair.next()?), pair.next()?))
                } else {
                    Some((None, n.expression()?))
                }
            })
    }
    pub fn receiver(self) -> Option<Self> {
        self.syntax.field("object")?.expression()
    }
    pub fn name(self) -> Option<Syntax<'a>> {
        self.syntax
            .field("name")
            .or_else(|| self.syntax.field("field"))
    }
    pub fn left(self) -> Option<Self> {
        self.syntax.field("left")?.expression()
    }
    pub fn right(self) -> Option<Self> {
        self.syntax.field("right")?.expression()
    }
    pub fn operator(self) -> Option<&'a str> {
        if self.kind == ExpressionKind::InstanceOf {
            return Some("instanceof");
        }
        Some(self.syntax.field("operator")?.text())
    }
    pub fn arguments(self) -> impl Iterator<Item = Self> {
        self.syntax.expression_list("arguments")
    }
    pub fn query(self) -> Option<Query<'a>> {
        self.syntax.children().find_map(Syntax::query)
    }
}
impl<'a> Dml<'a> {
    pub fn target(self) -> Option<Expression<'a>> {
        self.syntax.field("target")?.expression()
    }
    pub fn access_mode(self) -> Option<AccessMode> {
        match self
            .syntax
            .child("dml_security_mode")?
            .children()
            .next()?
            .kind()
        {
            "user" => Some(AccessMode::User),
            "system" => Some(AccessMode::System),
            _ => None,
        }
    }
    pub fn upsert_key(self) -> Option<Syntax<'a>> {
        self.syntax.field("upsert_key")
    }
    pub fn merge_with(self) -> Option<Expression<'a>> {
        self.syntax.field("merge_with")?.expression()
    }
}

#[derive(Clone, Copy, Debug)]
pub enum CaseLabel<'a> {
    Else,
    Pattern { ty: TypeRef<'a>, name: Syntax<'a> },
    Values(Syntax<'a>),
}
#[derive(Clone, Copy, Debug)]
pub struct SwitchCase<'a> {
    pub label: CaseLabel<'a>,
    pub body: Statement<'a>,
}
impl<'a> SwitchCase<'a> {
    pub fn values(self) -> impl Iterator<Item = Expression<'a>> {
        let label = match self.label {
            CaseLabel::Values(n) => Some(n),
            _ => None,
        };
        label
            .into_iter()
            .flat_map(Syntax::children)
            .filter_map(Syntax::expression)
    }
}
impl<'a> Statement<'a> {
    pub fn condition(self) -> Option<Expression<'a>> {
        self.syntax.field("condition")?.expression()
    }
    pub fn body(self) -> Option<Self> {
        match self.kind {
            StatementKind::If => self.syntax.field("consequence")?.statement(),
            StatementKind::RunAs => self.syntax.child("block")?.statement(),
            _ => self.syntax.field("body")?.statement(),
        }
    }
    pub fn alternative(self) -> Option<Self> {
        self.syntax.field("alternative")?.statement()
    }
    pub fn statements(self) -> impl Iterator<Item = Self> {
        self.syntax.children().filter_map(Syntax::statement)
    }
    /// A local declaration or one or more expressions in a C-style for loop.
    pub fn initializers(self) -> impl Iterator<Item = Syntax<'a>> {
        self.syntax.named_children(Some("init"))
    }
    pub fn updates(self) -> impl Iterator<Item = Expression<'a>> {
        self.syntax
            .named_children(Some("update"))
            .filter_map(Syntax::expression)
    }
    pub fn iterable(self) -> Option<Expression<'a>> {
        self.syntax.field("value")?.expression()
    }
    pub fn loop_variable(self) -> Option<(TypeRef<'a>, Syntax<'a>)> {
        Some((
            self.syntax.field("type")?.type_ref()?,
            self.syntax.field("name")?,
        ))
    }
    pub fn expression(self) -> Option<Expression<'a>> {
        match self.kind {
            StatementKind::ForEach => self.iterable(),
            StatementKind::RunAs => self.run_as_arguments().next(),
            StatementKind::Expression | StatementKind::Return | StatementKind::Throw => {
                self.syntax.children().find_map(Syntax::expression)
            }
            _ => self.condition(),
        }
    }
    /// The explicit `this` or `super` target of a constructor invocation.
    pub fn constructor_target(self) -> Option<Expression<'a>> {
        self.syntax.field("constructor")?.expression()
    }
    pub fn constructor_arguments(self) -> impl Iterator<Item = Expression<'a>> {
        self.syntax.expression_list("arguments")
    }
    pub fn run_as_arguments(self) -> impl Iterator<Item = Expression<'a>> {
        self.syntax.expression_list("user")
    }
    pub fn cases(self) -> impl Iterator<Item = SwitchCase<'a>> {
        self.syntax
            .child("switch_block")
            .into_iter()
            .flat_map(Syntax::children)
            .filter_map(|rule| {
                let label = rule.child("switch_label")?;
                let label = if let Some(p) = label.child("when_sobject_type") {
                    CaseLabel::Pattern {
                        ty: p.children().find_map(Syntax::type_ref)?,
                        name: p.child("identifier")?,
                    }
                } else if label.children().next().is_none() {
                    CaseLabel::Else
                } else {
                    CaseLabel::Values(label)
                };
                Some(SwitchCase {
                    label,
                    body: rule.child("block")?.statement()?,
                })
            })
    }
    pub fn catches(self) -> impl Iterator<Item = (Declaration<'a>, Self)> {
        self.syntax
            .children()
            .filter(|n| n.kind() == "catch_clause")
            .filter_map(|n| {
                Some((
                    n.child("formal_parameter")?.declaration()?,
                    n.field("body")?.statement()?,
                ))
            })
    }
    pub fn finally(self) -> Option<Self> {
        self.syntax
            .child("finally_clause")?
            .child("block")?
            .statement()
    }
}

// Only binds and query bodies can start a new scope. Yield those nodes in
// source order and skip their contents unless nested binds were requested.
impl<'a> Syntax<'a> {
    fn query_boundaries(self, nested: bool) -> impl Iterator<Item = Self> {
        let mut cursor = self.node.walk();
        let mut more = cursor.goto_first_child();
        std::iter::from_fn(move || {
            while more {
                let node = self.wrap(cursor.node());
                let boundary = matches!(
                    node.kind(),
                    "bound_apex_expression" | "soql_query_body" | "sosl_query_body"
                );
                if (boundary && !nested) || !cursor.goto_first_child() {
                    while !cursor.goto_next_sibling() {
                        if !cursor.goto_parent() || cursor.node() == self.node {
                            more = false;
                            break;
                        }
                    }
                }
                if boundary {
                    return Some(node);
                }
            }
            None
        })
    }
    fn bind_value(self) -> Option<Self> {
        // The colon is anonymous. Comments between it and the expression are named.
        let first = self.node.named_child(0)?;
        if first.is_extra() {
            self.children().next()
        } else {
            Some(self.wrap(first))
        }
    }
    fn query_binds(self, nested: bool) -> impl Iterator<Item = Self> {
        self.query_boundaries(nested)
            .filter(|n| n.kind() == "bound_apex_expression")
            .filter_map(Self::bind_value)
    }
}
impl<'a> Query<'a> {
    pub fn binds(self) -> impl Iterator<Item = Syntax<'a>> {
        self.syntax.query_binds(false)
    }
    /// Include binds inside child queries and queries embedded in Apex binds.
    pub fn all_binds(self) -> impl Iterator<Item = Syntax<'a>> {
        self.syntax.query_binds(true)
    }
    pub fn subqueries(self) -> impl Iterator<Item = Self> {
        self.syntax
            .query_boundaries(false)
            .filter_map(Syntax::query)
    }
    pub fn clauses(self) -> impl Iterator<Item = Clause<'a>> {
        self.syntax.children().filter_map(Syntax::clause)
    }
}
view!(Predicate, PredicateKind, predicate,
    And => "and_expression",
    Or => "or_expression",
    Not => "not_expression",
    Comparison => "comparison_expression",
);
impl<'a> Predicate<'a> {
    /// Bind expressions in this predicate, excluding child query scopes.
    pub fn binds(self) -> impl Iterator<Item = Syntax<'a>> {
        self.syntax.query_binds(false)
    }
    pub fn terms(self) -> impl Iterator<Item = Self> {
        self.syntax.children().filter_map(Syntax::predicate)
    }
    pub fn comparison(self) -> Option<(Syntax<'a>, Syntax<'a>, Syntax<'a>)> {
        if self.kind != PredicateKind::Comparison {
            return None;
        }
        let mut parts = self.syntax.children();
        Some((parts.next()?, parts.next()?, parts.next()?))
    }
}
#[derive(Debug, Clone, Copy)]
pub struct SearchResult<'a> {
    pub syntax: Syntax<'a>,
    pub object: Syntax<'a>,
}
impl<'a> SearchResult<'a> {
    pub fn fields(self) -> impl Iterator<Item = Syntax<'a>> {
        self.syntax
            .child("selected_fields")
            .into_iter()
            .flat_map(Syntax::children)
    }
    pub fn clauses(self) -> impl Iterator<Item = Clause<'a>> {
        self.syntax.children().filter_map(Syntax::clause)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CategoryOperator {
    At,
    Above,
    Below,
    AboveOrBelow,
}

#[derive(Debug, Clone, Copy)]
pub struct CategoryFilter<'a> {
    pub syntax: Syntax<'a>,
    pub group: Syntax<'a>,
    pub operator: CategoryOperator,
}

impl<'a> CategoryFilter<'a> {
    pub fn categories(self) -> impl Iterator<Item = Syntax<'a>> {
        // The first two named children are the group and operator.
        self.syntax.children().skip(2)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryUpdate {
    Tracking,
    ViewStat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupingKind {
    Plain,
    Rollup,
    Cube,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDirection {
    Asc,
    Desc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NullPlacement {
    First,
    Last,
}

/// A written ORDER BY term. Omitted modifiers remain absent.
#[derive(Debug, Clone, Copy)]
pub struct SortKey<'a> {
    pub syntax: Syntax<'a>,
    pub expression: Syntax<'a>,
    pub direction: Option<SortDirection>,
    pub nulls: Option<NullPlacement>,
}

impl<'a> Clause<'a> {
    /// Grouping mode and ordered expressions, excluding the HAVING predicate.
    pub fn grouping(self) -> Option<(GroupingKind, impl Iterator<Item = Syntax<'a>>)> {
        if self.kind != ClauseKind::GroupBy {
            return None;
        }
        let mut items = self.syntax.children().peekable();
        let first = *items.peek()?;
        let kind = if first.kind() == "subtotal_expression" {
            items = first.children().peekable();
            match first.field("function_name")?.kind() {
                "ROLLUP" => GroupingKind::Rollup,
                "CUBE" => GroupingKind::Cube,
                _ => return None,
            }
        } else {
            GroupingKind::Plain
        };
        Some((
            kind,
            items.take_while(|item| item.kind() != "having_clause"),
        ))
    }

    fn data_category(self) -> Option<Syntax<'a>> {
        if self.kind != ClauseKind::With {
            return None;
        }
        self.syntax
            .child("with_type")?
            .child("with_data_cat_expression")
    }

    /// Direct WITH DATA CATEGORY filters in source order.
    pub fn category_filters(self) -> impl Iterator<Item = CategoryFilter<'a>> {
        self.data_category()
            .into_iter()
            .flat_map(Syntax::children)
            .filter_map(|syntax| {
                let mut parts = syntax.children();
                let group = parts.next()?;
                let operator = match parts.next()?.node.child(0)?.kind() {
                    "AT" => CategoryOperator::At,
                    "ABOVE" => CategoryOperator::Above,
                    "BELOW" => CategoryOperator::Below,
                    "ABOVE_OR_BELOW" => CategoryOperator::AboveOrBelow,
                    _ => return None,
                };
                Some(CategoryFilter {
                    syntax,
                    group,
                    operator,
                })
            })
    }

    /// Written Knowledge UPDATE options, including repeated entries in source order.
    pub fn updates(self) -> impl Iterator<Item = (QueryUpdate, Syntax<'a>)> {
        (self.kind == ClauseKind::Update)
            .then_some(self.syntax)
            .into_iter()
            .flat_map(Syntax::children)
            .filter_map(|item| {
                let kind = match item.node.child(0)?.kind() {
                    "TRACKING" => QueryUpdate::Tracking,
                    "VIEWSTAT" => QueryUpdate::ViewStat,
                    _ => return None,
                };
                Some((kind, item))
            })
    }

    /// Direct sort keys in source order, including for SOSL RETURNING objects.
    pub fn sort_keys(self) -> impl Iterator<Item = SortKey<'a>> {
        (self.kind == ClauseKind::OrderBy)
            .then_some(self.syntax)
            .into_iter()
            .flat_map(Syntax::children)
            .filter_map(|syntax| {
                let mut parts = syntax.children();
                let mut key = SortKey {
                    syntax,
                    expression: parts.next()?,
                    direction: None,
                    nulls: None,
                };
                for part in parts {
                    // The final token skips any comments between NULLS and FIRST/LAST.
                    let last = part.node.child_count().checked_sub(1)?;
                    match part.node.child(last)?.kind() {
                        "ASC" => key.direction = Some(SortDirection::Asc),
                        "DESC" => key.direction = Some(SortDirection::Desc),
                        "FIRST" => key.nulls = Some(NullPlacement::First),
                        "LAST" => key.nulls = Some(NullPlacement::Last),
                        _ => return None,
                    }
                }
                Some(key)
            })
    }

    pub fn predicate(self) -> Option<Predicate<'a>> {
        self.syntax.children().find_map(Syntax::predicate)
    }
    pub fn having(self) -> Option<Self> {
        self.syntax.child("having_clause")?.clause()
    }
    pub fn returning(self) -> impl Iterator<Item = SearchResult<'a>> {
        self.syntax
            .children()
            .filter(|n| n.kind() == "sobject_return")
            .filter_map(|syntax| {
                Some(SearchResult {
                    object: syntax.field("object")?,
                    syntax,
                })
            })
    }
    pub fn binds(self) -> impl Iterator<Item = Syntax<'a>> {
        self.syntax.query_binds(false)
    }
    /// A direct clause argument, e.g. LIMIT :n or SET OPTIONS :opts.
    pub fn bind(self) -> Option<Syntax<'a>> {
        let bind = match self.kind {
            ClauseKind::With => {
                self.syntax
                    .child("with_type")?
                    .children()
                    .find_map(|part| match part.kind() {
                        "bound_apex_expression" => Some(part),
                        "with_division_expression" | "with_user_id_type" => {
                            part.child("bound_apex_expression")
                        }
                        _ => None,
                    })
            }
            ClauseKind::Limit | ClauseKind::Offset => self
                .syntax
                .field("value")
                .filter(|value| value.kind() == "bound_apex_expression"),
            ClauseKind::Find | ClauseKind::SetOptions => self.syntax.child("bound_apex_expression"),
            _ => None,
        };
        bind?.bind_value()
    }
    pub fn options(self) -> impl Iterator<Item = (Syntax<'a>, Syntax<'a>)> {
        self.syntax
            .child("query_option_list")
            .into_iter()
            .flat_map(Syntax::children)
            .filter_map(|o| Some((o.field("name")?, o.field("value")?)))
    }
}
