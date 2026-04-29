use crate::error::SlopError;
use crate::token::{Span, Token, TokenKind};

pub struct Lexer {
    source: Vec<char>,
    pos: usize,
    line: u32,
    had_space: bool,
    indent_stack: Vec<usize>,
    at_line_start: bool,
}

impl Lexer {
    pub fn new(source: &str) -> Self {
        // Preprocess: convert 4-space indentation to tabs
        let source = source.replace("    ", "\t");
        Lexer {
            source: source.chars().collect(),
            pos: 0,
            line: 1,
            had_space: true,
            indent_stack: vec![0],
            at_line_start: true,
        }
    }

    pub fn tokenize(&mut self) -> Result<Vec<Token>, SlopError> {
        let mut tokens = Vec::new();

        while self.pos < self.source.len() {
            // At the start of a line, handle indentation
            if self.at_line_start {
                self.handle_indentation(&mut tokens)?;
                self.at_line_start = false;
                continue;
            }

            let ch = self.source[self.pos];

            match ch {
                // Spaces (not at line start — already handled)
                ' ' | '\t' | '\r' => {
                    self.had_space = true;
                    self.pos += 1;
                }

                '\n' => {
                    tokens.push(self.make_token(TokenKind::Newline, self.pos, self.pos + 1));
                    self.pos += 1;
                    self.line += 1;
                    self.had_space = true;
                    self.at_line_start = true;
                }

                // Comments
                '-' if self.peek(1) == Some('-') && self.peek(2) == Some('-') => {
                    // Block comment: --- ... ---
                    self.had_space = true;
                    self.pos += 3; // skip opening ---
                    while self.pos + 2 < self.source.len() {
                        if self.source[self.pos] == '-' && self.source[self.pos + 1] == '-' && self.source[self.pos + 2] == '-' {
                            self.pos += 3; // skip closing ---
                            break;
                        }
                        if self.source[self.pos] == '\n' {
                            self.line += 1;
                        }
                        self.pos += 1;
                    }
                }
                '-' if self.peek(1) == Some('-') => {
                    // Line comment: -- to end of line
                    self.had_space = true;
                    while self.pos < self.source.len() && self.source[self.pos] != '\n' {
                        self.pos += 1;
                    }
                }

                // Numbers
                '0'..='9' => {
                    let tok = self.read_number()?;
                    tokens.push(tok);
                }

                // Strings
                '"' | '\'' => {
                    let q = self.source[self.pos];
                    if self.peek(1) == Some(q) && self.peek(2) == Some(q) {
                        let tok = self.read_multiline_string(q)?;
                        tokens.push(tok);
                    } else {
                        let tok = self.read_string(q)?;
                        tokens.push(tok);
                    }
                }

                // Identifiers and keywords
                'a'..='z' | 'A'..='Z' | '_' => {
                    let tok = self.read_ident();
                    tokens.push(tok);
                }

                // Operators and punctuation
                '+' => { tokens.push(self.make_token(TokenKind::Plus, self.pos, self.pos + 1)); self.pos += 1; }
                '*' => { tokens.push(self.make_token(TokenKind::Star, self.pos, self.pos + 1)); self.pos += 1; }
                '/' => { tokens.push(self.make_token(TokenKind::Slash, self.pos, self.pos + 1)); self.pos += 1; }
                '%' => { tokens.push(self.make_token(TokenKind::Percent, self.pos, self.pos + 1)); self.pos += 1; }
                '|' => {
                    tokens.push(self.make_token(TokenKind::Pipe, self.pos, self.pos + 1));
                    self.pos += 1;
                }
                '&' => {
                    tokens.push(self.make_token(TokenKind::Ampersand, self.pos, self.pos + 1));
                    self.pos += 1;
                }
                '^' => { tokens.push(self.make_token(TokenKind::Caret, self.pos, self.pos + 1)); self.pos += 1; }
                '=' => {
                    if self.peek(1) == Some('=') {
                        tokens.push(self.make_token(TokenKind::EqEq, self.pos, self.pos + 2));
                        self.pos += 2;
                    } else if self.peek(1) == Some('>') {
                        tokens.push(self.make_token(TokenKind::Arrow, self.pos, self.pos + 2));
                        self.pos += 2;
                    } else {
                        tokens.push(self.make_token(TokenKind::Eq, self.pos, self.pos + 1));
                        self.pos += 1;
                    }
                }
                '!' => {
                    if self.peek(1) == Some('=') {
                        tokens.push(self.make_token(TokenKind::BangEq, self.pos, self.pos + 2));
                        self.pos += 2;
                    } else {
                        tokens.push(self.make_token(TokenKind::Bang, self.pos, self.pos + 1));
                        self.pos += 1;
                    }
                }
                '<' => {
                    if self.peek(1) == Some('=') {
                        tokens.push(self.make_token(TokenKind::LtEq, self.pos, self.pos + 2));
                        self.pos += 2;
                    } else {
                        tokens.push(self.make_token(TokenKind::Lt, self.pos, self.pos + 1));
                        self.pos += 1;
                    }
                }
                '>' => {
                    if self.peek(1) == Some('=') {
                        tokens.push(self.make_token(TokenKind::GtEq, self.pos, self.pos + 2));
                        self.pos += 2;
                    } else {
                        tokens.push(self.make_token(TokenKind::Gt, self.pos, self.pos + 1));
                        self.pos += 1;
                    }
                }
                '-' => {
                    if self.peek(1) == Some('>') {
                        tokens.push(self.make_token(TokenKind::ThinArrow, self.pos, self.pos + 2));
                        self.pos += 2;
                    } else {
                        tokens.push(self.make_token(TokenKind::Minus, self.pos, self.pos + 1));
                        self.pos += 1;
                    }
                }
                '.' => {
                    if self.peek(1) == Some('.') {
                        if self.peek(2) == Some('=') {
                            tokens.push(self.make_token(TokenKind::DotDotEq, self.pos, self.pos + 3));
                            self.pos += 3;
                        } else {
                            tokens.push(self.make_token(TokenKind::DotDot, self.pos, self.pos + 2));
                            self.pos += 2;
                        }
                    } else {
                        tokens.push(self.make_token(TokenKind::Dot, self.pos, self.pos + 1));
                        self.pos += 1;
                    }
                }
                ':' => {
                    if self.peek(1) == Some(':') {
                        tokens.push(self.make_token(TokenKind::ColonColon, self.pos, self.pos + 2));
                        self.pos += 2;
                    } else {
                        tokens.push(self.make_token(TokenKind::Colon, self.pos, self.pos + 1));
                        self.pos += 1;
                    }
                }
                ',' => { tokens.push(self.make_token(TokenKind::Comma, self.pos, self.pos + 1)); self.pos += 1; }
                '(' => { tokens.push(self.make_token(TokenKind::LParen, self.pos, self.pos + 1)); self.pos += 1; }
                ')' => { tokens.push(self.make_token(TokenKind::RParen, self.pos, self.pos + 1)); self.pos += 1; }
                '{' => { tokens.push(self.make_token(TokenKind::LBrace, self.pos, self.pos + 1)); self.pos += 1; }
                '}' => { tokens.push(self.make_token(TokenKind::RBrace, self.pos, self.pos + 1)); self.pos += 1; }
                '[' => { tokens.push(self.make_token(TokenKind::LBracket, self.pos, self.pos + 1)); self.pos += 1; }
                ']' => { tokens.push(self.make_token(TokenKind::RBracket, self.pos, self.pos + 1)); self.pos += 1; }
                '#' => { tokens.push(self.make_token(TokenKind::Hash, self.pos, self.pos + 1)); self.pos += 1; }
                '?' => { tokens.push(self.make_token(TokenKind::Question, self.pos, self.pos + 1)); self.pos += 1; }

                _ => {
                    let span = Span { start: self.pos, end: self.pos + 1, line: self.line };
                    return Err(SlopError::Lexer(format!("unexpected character '{}'", ch), span));
                }
            }
        }

        // Emit dedents for any remaining indent levels
        while self.indent_stack.len() > 1 {
            self.indent_stack.pop();
            tokens.push(self.make_token(TokenKind::Dedent, self.pos, self.pos));
        }

        tokens.push(self.make_token(TokenKind::Eof, self.pos, self.pos));
        Ok(tokens)
    }

    fn handle_indentation(&mut self, tokens: &mut Vec<Token>) -> Result<(), SlopError> {
        let mut indent = 0;
        while self.pos < self.source.len() {
            match self.source[self.pos] {
                '\t' => { indent += 1; self.pos += 1; }
                ' ' => { self.pos += 1; } // skip spaces at line start (tabs are the indent unit)
                '\n' => {
                    // Blank line — skip it entirely
                    self.pos += 1;
                    self.line += 1;
                    indent = 0;
                    continue;
                }
                '-' if self.peek(1) == Some('-') && self.peek(2) == Some('-') => {
                    // Block comment at line start — skip until closing ---
                    self.pos += 3;
                    while self.pos + 2 < self.source.len() {
                        if self.source[self.pos] == '-' && self.source[self.pos + 1] == '-' && self.source[self.pos + 2] == '-' {
                            self.pos += 3;
                            break;
                        }
                        if self.source[self.pos] == '\n' { self.line += 1; }
                        self.pos += 1;
                    }
                    indent = 0;
                    continue;
                }
                '-' if self.peek(1) == Some('-') => {
                    // Comment-only line — skip to end of line
                    while self.pos < self.source.len() && self.source[self.pos] != '\n' {
                        self.pos += 1;
                    }
                    indent = 0;
                    continue;
                }
                _ => break,
            }
        }

        // If we hit EOF while counting indent, just return
        if self.pos >= self.source.len() {
            return Ok(());
        }

        let current = *self.indent_stack.last().unwrap();
        if indent > current {
            self.indent_stack.push(indent);
            tokens.push(self.make_token(TokenKind::Indent, self.pos, self.pos));
        } else if indent < current {
            while self.indent_stack.len() > 1 && *self.indent_stack.last().unwrap() > indent {
                self.indent_stack.pop();
                tokens.push(self.make_token(TokenKind::Dedent, self.pos, self.pos));
            }
            if *self.indent_stack.last().unwrap() != indent {
                let span = Span { start: self.pos, end: self.pos, line: self.line };
                return Err(SlopError::Lexer("inconsistent indentation".to_string(), span));
            }
        }

        self.had_space = true;
        Ok(())
    }

    fn peek(&self, offset: usize) -> Option<char> {
        self.source.get(self.pos + offset).copied()
    }

    fn make_token(&mut self, kind: TokenKind, start: usize, end: usize) -> Token {
        let after_space = self.had_space;
        self.had_space = false;
        Token {
            kind,
            span: Span { start, end, line: self.line },
            after_space,
        }
    }

    fn read_number(&mut self) -> Result<Token, SlopError> {
        let start = self.pos;
        let mut is_float = false;

        while self.pos < self.source.len() && self.source[self.pos].is_ascii_digit() {
            self.pos += 1;
        }

        if self.pos < self.source.len() && self.source[self.pos] == '.'
            && self.peek(1).is_some_and(|c| c.is_ascii_digit())
        {
            is_float = true;
            self.pos += 1;
            while self.pos < self.source.len() && self.source[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
        }

        let text: String = self.source[start..self.pos].iter().collect();

        if is_float {
            let n: f64 = text.parse().map_err(|_| {
                SlopError::Lexer("invalid float".to_string(), Span { start, end: self.pos, line: self.line })
            })?;
            Ok(self.make_token(TokenKind::Float(n), start, self.pos))
        } else {
            let n: i64 = text.parse().map_err(|_| {
                SlopError::Lexer("invalid integer".to_string(), Span { start, end: self.pos, line: self.line })
            })?;
            Ok(self.make_token(TokenKind::Int(n), start, self.pos))
        }
    }

    fn read_string(&mut self, quote: char) -> Result<Token, SlopError> {
        use crate::token::InterpPart;

        let start = self.pos;
        self.pos += 1;
        let mut current = String::new();
        let mut parts: Vec<InterpPart> = Vec::new();
        let mut has_interp = false;

        while self.pos < self.source.len() && self.source[self.pos] != quote {
            if self.source[self.pos] == '\\' {
                self.pos += 1;
                if self.pos >= self.source.len() {
                    let span = Span { start, end: self.pos, line: self.line };
                    return Err(SlopError::Lexer("unterminated string".to_string(), span));
                }
                match self.source[self.pos] {
                    'n' => current.push('\n'),
                    't' => current.push('\t'),
                    '\\' => current.push('\\'),
                    '"' => current.push('"'),
                    '\'' => current.push('\''),
                    '{' => current.push('{'),
                    '}' => current.push('}'),
                    c => {
                        let span = Span { start, end: self.pos + 1, line: self.line };
                        return Err(SlopError::Lexer(format!("invalid escape '\\{}'", c), span));
                    }
                }
            } else if self.source[self.pos] == '{' {
                has_interp = true;
                // Push current literal part
                if !current.is_empty() {
                    parts.push(InterpPart::Lit(std::mem::take(&mut current)));
                }
                // Read expression until matching }
                self.pos += 1;
                let mut expr_src = String::new();
                let mut depth = 1;
                while self.pos < self.source.len() && depth > 0 {
                    match self.source[self.pos] {
                        '{' => { depth += 1; expr_src.push('{'); }
                        '}' => {
                            depth -= 1;
                            if depth > 0 { expr_src.push('}'); }
                        }
                        '\n' => { self.line += 1; expr_src.push('\n'); }
                        // Escaped quote from the outer string: \", \'
                        // Emit the quote directly into the expression source
                        '\\' if self.pos + 1 < self.source.len()
                            && (self.source[self.pos + 1] == quote
                                || self.source[self.pos + 1] == '{'
                                || self.source[self.pos + 1] == '}') => {
                            self.pos += 1;
                            expr_src.push(self.source[self.pos]);
                        }
                        // Handle string literals inside interpolation so that
                        // quotes and braces within them don't confuse the extractor
                        q @ ('"' | '\'') if q != quote => {
                            expr_src.push(q);
                            self.pos += 1;
                            while self.pos < self.source.len() && self.source[self.pos] != q {
                                if self.source[self.pos] == '\\' {
                                    expr_src.push('\\');
                                    self.pos += 1;
                                    if self.pos < self.source.len() {
                                        expr_src.push(self.source[self.pos]);
                                    }
                                } else {
                                    expr_src.push(self.source[self.pos]);
                                }
                                self.pos += 1;
                            }
                            if self.pos < self.source.len() {
                                expr_src.push(q); // closing quote
                            }
                        }
                        c => expr_src.push(c),
                    }
                    self.pos += 1;
                }
                if depth > 0 {
                    let span = Span { start, end: self.pos, line: self.line };
                    return Err(SlopError::Lexer("unterminated interpolation in string".to_string(), span));
                }
                parts.push(InterpPart::Expr(expr_src));
                continue; // don't advance pos again
            } else {
                if self.source[self.pos] == '\n' {
                    self.line += 1;
                }
                current.push(self.source[self.pos]);
            }
            self.pos += 1;
        }

        if self.pos >= self.source.len() {
            let span = Span { start, end: self.pos, line: self.line };
            return Err(SlopError::Lexer("unterminated string".to_string(), span));
        }

        self.pos += 1;

        if has_interp {
            if !current.is_empty() {
                parts.push(InterpPart::Lit(current));
            }
            Ok(self.make_token(TokenKind::InterpString(parts), start, self.pos))
        } else {
            Ok(self.make_token(TokenKind::StringLit(current), start, self.pos))
        }
    }

    fn read_multiline_string(&mut self, quote: char) -> Result<Token, SlopError> {
        let start = self.pos;
        self.pos += 3; // skip opening triple-quote

        // Skip the first newline after opening triple-quote if present
        if self.pos < self.source.len() && self.source[self.pos] == '\n' {
            self.pos += 1;
            self.line += 1;
        }

        let mut value = String::new();
        while self.pos + 2 < self.source.len() {
            if self.source[self.pos] == quote && self.source[self.pos + 1] == quote && self.source[self.pos + 2] == quote {
                // Strip trailing newline before closing """
                if value.ends_with('\n') {
                    value.pop();
                }
                self.pos += 3;
                return Ok(self.make_token(TokenKind::StringLit(value), start, self.pos));
            }
            if self.source[self.pos] == '\n' {
                self.line += 1;
            }
            value.push(self.source[self.pos]);
            self.pos += 1;
        }

        let span = Span { start, end: self.pos, line: self.line };
        Err(SlopError::Lexer("unterminated multiline string".to_string(), span))
    }

    fn read_ident(&mut self) -> Token {
        let start = self.pos;
        while self.pos < self.source.len()
            && (self.source[self.pos].is_alphanumeric() || self.source[self.pos] == '_')
        {
            self.pos += 1;
        }

        let text: String = self.source[start..self.pos].iter().collect();
        let kind = match text.as_str() {
            "let" => TokenKind::Let,
            "mut" => TokenKind::Mut,
            "if" => TokenKind::If,
            "else" => TokenKind::Else,
            "for" => TokenKind::For,
            "in" => TokenKind::In,
            "loop" => TokenKind::Loop,
            "break" => TokenKind::Break,
            "match" => TokenKind::Match,
            "fn" => TokenKind::Fn,
            "part" => TokenKind::Part,
            "input" => TokenKind::Input,
            "struct" => TokenKind::Struct,
            "enum" => TokenKind::Enum,
            "grid" => TokenKind::Grid,
            "return" => TokenKind::Return,
            "while" => TokenKind::While,
            "continue" => TokenKind::Continue,
            "and" => TokenKind::And,
            "or" => TokenKind::Or,
            "not" => TokenKind::Not,
            "true" => TokenKind::True,
            "false" => TokenKind::False,
            "nil" => TokenKind::Nil,
            _ => TokenKind::Ident(text),
        };

        self.make_token(kind, start, self.pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lex(input: &str) -> Vec<TokenKind> {
        let mut lexer = Lexer::new(input);
        lexer.tokenize()
            .unwrap()
            .into_iter()
            .map(|t| t.kind)
            .filter(|k| !matches!(k, TokenKind::Eof))
            .collect()
    }

    #[test]
    fn test_integer_literal() {
        assert_eq!(lex("42"), vec![TokenKind::Int(42)]);
    }

    #[test]
    fn test_float_literal() {
        assert_eq!(lex("3.14"), vec![TokenKind::Float(3.14)]);
    }

    #[test]
    fn test_string_literal() {
        assert_eq!(lex("\"hello\""), vec![TokenKind::StringLit("hello".to_string())]);
    }

    #[test]
    fn test_string_escapes() {
        assert_eq!(lex("\"a\\nb\""), vec![TokenKind::StringLit("a\nb".to_string())]);
    }

    #[test]
    fn test_keywords() {
        assert_eq!(lex("let mut if else"), vec![
            TokenKind::Let, TokenKind::Mut, TokenKind::If, TokenKind::Else,
        ]);
    }

    #[test]
    fn test_identifiers() {
        assert_eq!(lex("foo bar_baz"), vec![
            TokenKind::Ident("foo".to_string()),
            TokenKind::Ident("bar_baz".to_string()),
        ]);
    }

    #[test]
    fn test_operators() {
        assert_eq!(lex("+ - * / == != <= >="), vec![
            TokenKind::Plus, TokenKind::Minus, TokenKind::Star, TokenKind::Slash,
            TokenKind::EqEq, TokenKind::BangEq, TokenKind::LtEq, TokenKind::GtEq,
        ]);
    }

    #[test]
    fn test_pipe_vs_or() {
        assert_eq!(lex("| or"), vec![TokenKind::Pipe, TokenKind::Or]);
    }

    #[test]
    fn test_comment_skipped() {
        assert_eq!(lex("42 -- this is a comment"), vec![TokenKind::Int(42)]);
    }

    #[test]
    fn test_booleans() {
        assert_eq!(lex("true false"), vec![TokenKind::True, TokenKind::False]);
    }

    #[test]
    fn test_unterminated_string() {
        let mut lexer = Lexer::new("\"hello");
        assert!(lexer.tokenize().is_err());
    }

    #[test]
    fn test_unexpected_char() {
        let mut lexer = Lexer::new("@");
        assert!(lexer.tokenize().is_err());
    }

    #[test]
    fn test_indent_dedent() {
        let input = "if true\n\t1\n\t2\n3";
        let kinds = lex(input);
        assert!(kinds.contains(&TokenKind::Indent));
        assert!(kinds.contains(&TokenKind::Dedent));
    }

    #[test]
    fn test_nested_indent() {
        let input = "a\n\tb\n\t\tc\n\td\ne";
        let kinds = lex(input);
        let indents = kinds.iter().filter(|k| matches!(k, TokenKind::Indent)).count();
        let dedents = kinds.iter().filter(|k| matches!(k, TokenKind::Dedent)).count();
        assert_eq!(indents, 2);
        assert_eq!(dedents, 2);
    }

    #[test]
    fn test_blank_lines_ignored() {
        let input = "a\n\n\nb";
        let kinds = lex(input);
        // Should not have indent/dedent for blank lines
        assert!(!kinds.contains(&TokenKind::Indent));
        assert!(!kinds.contains(&TokenKind::Dedent));
    }
}
