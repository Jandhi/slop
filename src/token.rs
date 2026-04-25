#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum InterpPart {
    Lit(String),
    Expr(String), // raw source text to be parsed
}

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Literals
    Int(i64),
    Float(f64),
    StringLit(String),
    True,
    False,

    // Identifiers
    Ident(String),

    // Keywords
    Let,
    Mut,
    If,
    Else,
    For,
    In,
    Loop,
    Break,
    Match,
    Fn,
    Part,
    Input,
    Struct,
    Enum,
    Grid,
    Return,

    // Operators
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Eq,
    EqEq,
    BangEq,
    Lt,
    Gt,
    LtEq,
    GtEq,
    And,
    Or,
    Bang,
    Pipe,
    Ampersand,  // & (single, for set intersection)
    Caret,      // ^ (for set xor)
    Dot,
    DotDot,
    DotDotEq,

    // Punctuation
    Comma,
    Colon,
    ColonColon,
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Hash,
    Arrow,      // =>
    ThinArrow,  // ->
    Question,   // ?

    // Interpolated string
    InterpString(Vec<InterpPart>),

    // Special
    Newline,
    Indent,
    Dedent,
    Eof,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
    pub after_space: bool, // true if preceded by whitespace
}
