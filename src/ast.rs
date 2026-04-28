use crate::token::Span;

#[derive(Debug, Clone, PartialEq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    NotEq,
    Lt,
    Gt,
    LtEq,
    GtEq,
    And,
    Or,
    Intersect, // &
    Xor,       // ^
}

#[derive(Debug, Clone, PartialEq)]
pub enum UnaryOp {
    Neg,
    Not,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Pattern {
    Wildcard(Span),
    Literal(Expr),
    Ident(String, Span),
    EnumVariant {
        enum_name: String,
        variant: String,
        fields: Vec<(String, Pattern)>,
        span: Span,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum BindingPattern {
    Name(String),
    List(Vec<BindingPattern>),
    Map(Vec<String>), // { x, y } — field names become bindings
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    IntLit(i64, Span),
    FloatLit(f64, Span),
    StringLit(String, Span),
    BoolLit(bool, Span),

    Ident(String, Span),

    BinaryOp {
        left: Box<Expr>,
        op: BinOp,
        right: Box<Expr>,
        span: Span,
    },
    UnaryOp {
        op: UnaryOp,
        expr: Box<Expr>,
        span: Span,
    },

    Let {
        name: String,
        mutable: bool,
        value: Box<Expr>,
        span: Span,
    },
    LetDestructure {
        pattern: BindingPattern,
        value: Box<Expr>,
        span: Span,
    },

    Assign {
        name: String,
        value: Box<Expr>,
        span: Span,
    },

    FieldAssign {
        object: Box<Expr>,
        field: String,
        value: Box<Expr>,
        span: Span,
    },

    IndexAssign {
        object: Box<Expr>,
        index: Box<Expr>,
        value: Box<Expr>,
        span: Span,
    },

    Block(Vec<Expr>, Span),

    If {
        cond: Box<Expr>,
        then_block: Box<Expr>,
        else_block: Option<Box<Expr>>,
        span: Span,
    },

    For {
        binding: String,
        iter: Box<Expr>,
        body: Box<Expr>,
        span: Span,
    },

    ForDestructure {
        pattern: BindingPattern,
        iter: Box<Expr>,
        body: Box<Expr>,
        span: Span,
    },

    Loop {
        body: Box<Expr>,
        span: Span,
    },

    Break(Option<Box<Expr>>, Span),
    Continue(Span),
    Return(Box<Expr>, Span),

    While {
        cond: Box<Expr>,
        body: Box<Expr>,
        span: Span,
    },

    Fn {
        params: Vec<String>,
        body: Box<Expr>,
        span: Span,
    },

    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
        span: Span,
    },

    ListLit(Vec<Expr>, Span),

    // Object literal: { key: expr, ... }
    MapLit(Vec<(String, Expr)>, Span),

    // Set literal: #{expr, ...}
    SetLit(Vec<Expr>, Span),

    // Named struct construction: Name { key: expr, ... }
    StructLit {
        name: String,
        fields: Vec<(String, Expr)>,
        span: Span,
    },

    // Struct declaration: struct Name { field1, field2 }
    StructDef {
        name: String,
        fields: Vec<String>,
        span: Span,
    },

    // Enum declaration: enum Name { Variant1, Variant2 { field } }
    EnumDef {
        name: String,
        variants: Vec<EnumVariantDef>,
        span: Span,
    },

    // Enum variant construction: Name::Variant or Name::Variant { ... }
    EnumVariantLit {
        enum_name: String,
        variant: String,
        fields: Vec<(String, Expr)>,
        span: Span,
    },

    // Field access: expr.field
    FieldAccess {
        object: Box<Expr>,
        field: String,
        span: Span,
    },

    // Index access: expr[index] or expr[a, b] for multi-index
    IndexAccess {
        object: Box<Expr>,
        indices: Vec<Expr>,
        span: Span,
    },

    // Slice access: expr[start:end]
    SliceAccess {
        object: Box<Expr>,
        start: Option<Box<Expr>>,
        end: Option<Box<Expr>>,
        span: Span,
    },

    // Match expression
    Match {
        scrutinee: Box<Expr>,
        arms: Vec<(Pattern, Expr)>,
        span: Span,
    },

    // Cond expression (match without scrutinee)
    Cond {
        arms: Vec<(Expr, Expr)>, // (condition, body)
        span: Span,
    },

    Print(Box<Expr>, Span),

    // Placeholder for implicit lambda: ? becomes __q__ after wrapping
    Placeholder(Span),

    // Grid construction: grid expr\n\t"char" => value\n\t...
    GridLit {
        source: Box<Expr>,
        mappings: Vec<(Pattern, Expr)>, // char pattern => value
        span: Span,
    },

    // Range: 1..10, 1..=10, 1..
    Range {
        start: Box<Expr>,
        end: Option<Box<Expr>>,
        inclusive: bool,
        span: Span,
    },

    // String interpolation: "hello {expr} world"
    StringInterp(Vec<StringInterpPart>, Span),
}

#[derive(Debug, Clone, PartialEq)]
pub enum StringInterpPart {
    Lit(String),
    Expr(Box<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnumVariantDef {
    pub name: String,
    pub fields: Vec<String>, // empty for bare variants
}

impl Expr {
    pub fn span(&self) -> Span {
        match self {
            Expr::IntLit(_, s) | Expr::FloatLit(_, s) | Expr::StringLit(_, s)
            | Expr::BoolLit(_, s) | Expr::Ident(_, s) | Expr::Block(_, s)
            | Expr::ListLit(_, s) | Expr::SetLit(_, s) | Expr::MapLit(_, s)
            | Expr::Print(_, s) | Expr::Break(_, s) | Expr::Continue(s) | Expr::Return(_, s)
            | Expr::StringInterp(_, s) | Expr::Placeholder(s) => *s,
            Expr::BinaryOp { span, .. } | Expr::UnaryOp { span, .. }
            | Expr::Let { span, .. } | Expr::LetDestructure { span, .. }
            | Expr::Assign { span, .. } | Expr::FieldAssign { span, .. }
            | Expr::IndexAssign { span, .. }
            | Expr::If { span, .. } | Expr::For { span, .. }
            | Expr::ForDestructure { span, .. }
            | Expr::Loop { span, .. } | Expr::While { span, .. } | Expr::Fn { span, .. }
            | Expr::Call { span, .. } | Expr::StructLit { span, .. }
            | Expr::StructDef { span, .. } | Expr::EnumDef { span, .. }
            | Expr::EnumVariantLit { span, .. } | Expr::FieldAccess { span, .. }
            | Expr::IndexAccess { span, .. } | Expr::SliceAccess { span, .. }
            | Expr::Match { span, .. }
            | Expr::Cond { span, .. }
            | Expr::Range { span, .. }
            | Expr::GridLit { span, .. } => *span,
        }
    }
}
