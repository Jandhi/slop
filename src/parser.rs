use crate::ast::{BinOp, BindingPattern, EnumVariantDef, Expr, Pattern, StringInterpPart, UnaryOp};
use crate::error::SlopError;
use crate::lexer::Lexer;
use crate::token::{InterpPart, Span, Token, TokenKind};

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Parser { tokens, pos: 0 }
    }

    pub fn parse(&mut self) -> Result<Vec<Expr>, SlopError> {
        let mut exprs = Vec::new();

        self.skip_newlines();
        while !self.is_at_end() {
            let expr = self.parse_statement()?;
            exprs.push(expr);
            self.skip_newlines();
        }

        Ok(exprs)
    }

    fn parse_statement(&mut self) -> Result<Expr, SlopError> {
        match &self.peek().kind {
            TokenKind::Let => self.parse_let(),
            TokenKind::For => self.parse_for(),
            TokenKind::Break => self.parse_break(),
            TokenKind::Continue => { let span = self.advance().span; Ok(Expr::Continue(span)) }
            TokenKind::While => self.parse_while(),
            TokenKind::Return => self.parse_return(),
            TokenKind::Struct => self.parse_struct_def(),
            TokenKind::Enum => self.parse_enum_def(),
            _ => {
                let expr = self.parse_expr()?;
                if self.check(&TokenKind::Eq) {
                    if let Expr::Ident(name, span) = &expr {
                        let name = name.clone();
                        let span = *span;
                        self.advance();
                        let value = if self.check_after_newlines(&TokenKind::Indent) {
                            self.parse_block()?
                        } else {
                            self.parse_expr()?
                        };
                        return Ok(Expr::Assign {
                            name,
                            value: Box::new(value),
                            span,
                        });
                    }
                    if let Expr::FieldAccess { object, field, span } = expr {
                        self.advance();
                        let value = if self.check_after_newlines(&TokenKind::Indent) {
                            self.parse_block()?
                        } else {
                            self.parse_expr()?
                        };
                        return Ok(Expr::FieldAssign {
                            object,
                            field,
                            value: Box::new(value),
                            span,
                        });
                    }
                    if matches!(&expr, Expr::IndexAccess { indices, .. } if indices.len() == 1) {
                        if let Expr::IndexAccess { object, indices, span } = expr {
                            self.advance();
                            let value = if self.check_after_newlines(&TokenKind::Indent) {
                                self.parse_block()?
                            } else {
                                self.parse_expr()?
                            };
                            return Ok(Expr::IndexAssign {
                                object,
                                index: Box::new(indices.into_iter().next().unwrap()),
                                value: Box::new(value),
                                span,
                            });
                        }
                    }
                }
                if let Expr::Ident(name, span) = &expr {
                    // Ident followed by indented block at statement level = call with block arg
                    if self.check_after_newlines(&TokenKind::Indent) {
                        let name = name.clone();
                        let span = *span;
                        let block = self.parse_block()?;
                        if name == "print" {
                            return Ok(Expr::Print(Box::new(block), span));
                        }
                        return Ok(Expr::Call {
                            callee: Box::new(expr),
                            args: vec![block],
                            span,
                        });
                    }
                }
                // Call followed by indented block = append block as extra arg
                if let Expr::Call { callee, mut args, span } = expr {
                    if self.check_after_newlines(&TokenKind::Indent) {
                        let block = self.parse_block()?;
                        let block = if Self::contains_placeholder(&block) {
                            Self::wrap_implicit_lambda(block)
                        } else {
                            block
                        };
                        args.push(block);
                        let mut result = Expr::Call { callee, args, span };
                        // Continue parsing pipeline after the block
                        while self.check(&TokenKind::Pipe) {
                            let pipe_span = self.advance().span;
                            let right = self.parse_or()?;
                            result = match right {
                                Expr::Call { callee, mut args, span: call_span } => {
                                    args.insert(0, result);
                                    Expr::Call { callee, args, span: call_span }
                                }
                                other => Expr::Call { callee: Box::new(other), args: vec![result], span: pipe_span },
                            };
                        }
                        return Ok(result);
                    }
                    return Ok(Expr::Call { callee, args, span });
                }
                Ok(expr)
            }
        }
    }

    fn parse_let(&mut self) -> Result<Expr, SlopError> {
        let span = self.advance().span;

        // Check for destructuring: let [a, b] = ... or let { x, y } = ...
        if self.check(&TokenKind::LBracket) || self.check(&TokenKind::LBrace) {
            let pattern = self.parse_binding_pattern()?;
            self.expect(&TokenKind::Eq)?;
            let value = if self.check_after_newlines(&TokenKind::Indent) {
                self.parse_block()?
            } else {
                self.parse_expr()?
            };
            return Ok(Expr::LetDestructure { pattern, value: Box::new(value), span });
        }

        let mutable = if self.check(&TokenKind::Mut) {
            self.advance();
            true
        } else {
            false
        };

        let name = self.expect_ident("expected variable name")?;
        self.expect(&TokenKind::Eq)?;

        // Value can be an indented block or inline expression
        let value = if self.check_after_newlines(&TokenKind::Indent) {
            self.parse_block()?
        } else {
            self.parse_expr()?
        };

        let value = if Self::contains_placeholder(&value) {
            Self::wrap_implicit_lambda(value)
        } else {
            value
        };

        Ok(Expr::Let { name, mutable, value: Box::new(value), span })
    }

    fn parse_binding_pattern(&mut self) -> Result<BindingPattern, SlopError> {
        if self.check(&TokenKind::LBracket) {
            self.advance();
            let mut patterns = Vec::new();
            if !self.check(&TokenKind::RBracket) {
                patterns.push(self.parse_binding_pattern()?);
                while self.check(&TokenKind::Comma) {
                    self.advance();
                    if self.check(&TokenKind::RBracket) { break; }
                    patterns.push(self.parse_binding_pattern()?);
                }
            }
            self.expect(&TokenKind::RBracket)?;
            Ok(BindingPattern::List(patterns))
        } else if self.check(&TokenKind::LBrace) {
            self.advance();
            let mut fields = Vec::new();
            if !self.check(&TokenKind::RBrace) {
                fields.push(self.expect_ident("expected field name in destructuring")?);
                while self.check(&TokenKind::Comma) {
                    self.advance();
                    if self.check(&TokenKind::RBrace) { break; }
                    fields.push(self.expect_ident("expected field name in destructuring")?);
                }
            }
            self.expect(&TokenKind::RBrace)?;
            Ok(BindingPattern::Map(fields))
        } else {
            let name = self.expect_ident("expected variable name in destructuring")?;
            Ok(BindingPattern::Name(name))
        }
    }

    fn parse_for(&mut self) -> Result<Expr, SlopError> {
        let span = self.advance().span;

        // Check for destructuring: for [a, b] in ...
        if self.check(&TokenKind::LBracket) || self.check(&TokenKind::LBrace) {
            let pattern = self.parse_binding_pattern()?;
            self.expect(&TokenKind::In)?;
            let iter = self.parse_pipeline()?;
            let body = self.parse_block()?;
            return Ok(Expr::ForDestructure { pattern, iter: Box::new(iter), body: Box::new(body), span });
        }

        let binding = self.expect_ident("expected variable name after 'for'")?;
        self.expect(&TokenKind::In)?;
        let iter = self.parse_pipeline()?;
        let body = self.parse_block()?;

        Ok(Expr::For { binding, iter: Box::new(iter), body: Box::new(body), span })
    }

    fn parse_break(&mut self) -> Result<Expr, SlopError> {
        let span = self.advance().span;
        let value = if !self.check(&TokenKind::Newline)
            && !self.check(&TokenKind::Dedent)
            && !self.is_at_end()
        {
            Some(Box::new(self.parse_expr()?))
        } else {
            None
        };

        Ok(Expr::Break(value, span))
    }

    fn parse_return(&mut self) -> Result<Expr, SlopError> {
        let span = self.advance().span;
        let value = self.parse_expr()?;
        Ok(Expr::Return(Box::new(value), span))
    }

    fn parse_struct_def(&mut self) -> Result<Expr, SlopError> {
        let span = self.advance().span;
        let name = self.expect_ident("expected struct name")?;
        self.expect(&TokenKind::LBrace)?;
        self.skip_whitespace_tokens();

        let mut fields = Vec::new();
        if !self.check(&TokenKind::RBrace) {
            fields.push(self.expect_ident("expected field name")?);
            while self.check(&TokenKind::Comma) {
                self.advance();
                self.skip_whitespace_tokens();
                if self.check(&TokenKind::RBrace) { break; }
                fields.push(self.expect_ident("expected field name")?);
            }
        }
        self.skip_whitespace_tokens();
        self.expect(&TokenKind::RBrace)?;

        Ok(Expr::StructDef { name, fields, span })
    }

    fn parse_enum_def(&mut self) -> Result<Expr, SlopError> {
        let span = self.advance().span;
        let name = self.expect_ident("expected enum name")?;
        self.expect(&TokenKind::LBrace)?;
        self.skip_whitespace_tokens();

        let mut variants = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.is_at_end() {
            let variant_name = self.expect_ident("expected variant name")?;
            let mut fields = Vec::new();

            if self.check(&TokenKind::LBrace) {
                self.advance();
                self.skip_whitespace_tokens();
                if !self.check(&TokenKind::RBrace) {
                    fields.push(self.expect_ident("expected field name")?);
                    while self.check(&TokenKind::Comma) {
                        self.advance();
                        self.skip_whitespace_tokens();
                        if self.check(&TokenKind::RBrace) { break; }
                        fields.push(self.expect_ident("expected field name")?);
                    }
                }
                self.skip_whitespace_tokens();
                self.expect(&TokenKind::RBrace)?;
            }

            variants.push(EnumVariantDef { name: variant_name, fields });

            if self.check(&TokenKind::Comma) { self.advance(); }
            self.skip_whitespace_tokens();
        }
        self.expect(&TokenKind::RBrace)?;

        Ok(Expr::EnumDef { name, variants, span })
    }

    // Expression parsing with precedence climbing
    fn parse_expr(&mut self) -> Result<Expr, SlopError> {
        self.parse_arrow()
    }

    /// Parse the right-hand side of a pipe: allows arrow lambdas but not nested pipelines.
    fn parse_pipe_rhs(&mut self) -> Result<Expr, SlopError> {
        // Single-param arrow: ident ->
        if let TokenKind::Ident(name) = &self.peek().kind {
            if self.peek_at(1).is_some_and(|t| matches!(t.kind, TokenKind::ThinArrow)) {
                let name = name.clone();
                let span = self.advance().span;
                self.advance(); // consume ->
                let body = self.parse_arrow_body()?;
                return Ok(Expr::Fn { params: vec![name], body: Box::new(body), span });
            }
        }

        // Multi-param arrow: (a, b) ->
        if self.check(&TokenKind::LParen) && self.is_arrow_params() {
            let span = self.advance().span;
            let mut params = Vec::new();
            if !self.check(&TokenKind::RParen) {
                params.push(self.expect_ident("expected parameter name")?);
                while self.check(&TokenKind::Comma) {
                    self.advance();
                    params.push(self.expect_ident("expected parameter name")?);
                }
            }
            self.expect(&TokenKind::RParen)?;
            self.expect(&TokenKind::ThinArrow)?;
            let body = self.parse_arrow_body()?;
            return Ok(Expr::Fn { params, body: Box::new(body), span });
        }

        self.parse_or()
    }

    fn parse_arrow(&mut self) -> Result<Expr, SlopError> {
        // Single-param arrow: ident ->
        if let TokenKind::Ident(name) = &self.peek().kind {
            if self.peek_at(1).is_some_and(|t| matches!(t.kind, TokenKind::ThinArrow)) {
                let name = name.clone();
                let span = self.advance().span;
                self.advance(); // consume ->
                let body = self.parse_arrow_body()?;
                return Ok(Expr::Fn { params: vec![name], body: Box::new(body), span });
            }
        }

        // Multi-param arrow: (a, b) ->
        if self.check(&TokenKind::LParen) && self.is_arrow_params() {
            let span = self.advance().span;
            let mut params = Vec::new();
            if !self.check(&TokenKind::RParen) {
                params.push(self.expect_ident("expected parameter name")?);
                while self.check(&TokenKind::Comma) {
                    self.advance();
                    params.push(self.expect_ident("expected parameter name")?);
                }
            }
            self.expect(&TokenKind::RParen)?;
            self.expect(&TokenKind::ThinArrow)?;
            let body = self.parse_arrow_body()?;
            return Ok(Expr::Fn { params, body: Box::new(body), span });
        }

        self.parse_pipeline()
    }

    fn parse_arrow_body(&mut self) -> Result<Expr, SlopError> {
        // Indented block body
        if self.check_after_newlines(&TokenKind::Indent) {
            return self.parse_block();
        }
        // Nested arrow
        if let TokenKind::Ident(_) = &self.peek().kind {
            if self.peek_at(1).is_some_and(|t| matches!(t.kind, TokenKind::ThinArrow)) {
                return self.parse_arrow();
            }
        }
        if self.check(&TokenKind::LParen) && self.is_arrow_params() {
            return self.parse_arrow();
        }
        // Inline expression (stops before pipe)
        self.parse_or()
    }

    fn is_arrow_params(&self) -> bool {
        let mut i = self.pos + 1;
        loop {
            if i >= self.tokens.len() { return false; }
            match &self.tokens[i].kind {
                TokenKind::RParen => {
                    return i + 1 < self.tokens.len()
                        && matches!(self.tokens[i + 1].kind, TokenKind::ThinArrow);
                }
                TokenKind::Ident(_) => {
                    i += 1;
                    if i >= self.tokens.len() { return false; }
                    match &self.tokens[i].kind {
                        TokenKind::Comma => i += 1,
                        TokenKind::RParen => {}
                        _ => return false,
                    }
                }
                _ => return false,
            }
        }
    }

    fn parse_pipeline(&mut self) -> Result<Expr, SlopError> {
        let mut left = self.parse_or()?;

        // Track if we consumed an Indent for pipeline continuation so we can
        // consume the matching Dedent when the pipeline ends.
        let mut consumed_indent = false;

        while self.check(&TokenKind::Pipe) || self.check_pipe_after_whitespace() {
            let had_indent = self.skip_to_pipe();
            if had_indent { consumed_indent = true; }
            let span = self.advance().span;
            let mut right = self.parse_pipe_rhs()?;

            // If RHS contains ? placeholders (e.g. `| "{?}"` or `| [?, ? * 2]`),
            // wrap it into an implicit lambda
            if Self::contains_placeholder(&right) {
                right = Self::wrap_implicit_lambda(right);
            }

            left = match right {
                Expr::Call { callee, mut args, span: call_span } => {
                    args.insert(0, left);
                    Expr::Call { callee, args, span: call_span }
                }
                other => {
                    Expr::Call { callee: Box::new(other), args: vec![left], span }
                }
            };
        }

        // If we consumed an Indent, eat the matching Dedent
        if consumed_indent {
            self.skip_newlines();
            if self.check(&TokenKind::Dedent) {
                self.advance();
            }
        }

        Ok(left)
    }

    fn parse_or(&mut self) -> Result<Expr, SlopError> {
        let left = self.parse_and()?;
        self.parse_or_with_left(left)
    }

    /// Continue parsing `or` and below from an already-parsed left-hand side.
    fn parse_or_with_left(&mut self, mut left: Expr) -> Result<Expr, SlopError> {
        // Continue multiplicative
        loop {
            let op = match &self.peek().kind {
                TokenKind::Star => BinOp::Mul,
                TokenKind::Slash => BinOp::Div,
                TokenKind::Percent => BinOp::Mod,
                _ => break,
            };
            let span = self.advance().span;
            let right = self.parse_unary()?;
            left = Expr::BinaryOp { left: Box::new(left), op, right: Box::new(right), span };
        }
        // Continue additive
        loop {
            let op = match &self.peek().kind {
                TokenKind::Plus => BinOp::Add,
                TokenKind::Minus => BinOp::Sub,
                _ => break,
            };
            let span = self.advance().span;
            let right = self.parse_multiplicative()?;
            left = Expr::BinaryOp { left: Box::new(left), op, right: Box::new(right), span };
        }
        // Continue xor/intersect
        while self.check(&TokenKind::Ampersand) {
            let span = self.advance().span;
            let right = self.parse_additive()?;
            left = Expr::BinaryOp { left: Box::new(left), op: BinOp::Intersect, right: Box::new(right), span };
        }
        while self.check(&TokenKind::Caret) {
            let span = self.advance().span;
            let right = self.parse_additive()?;
            left = Expr::BinaryOp { left: Box::new(left), op: BinOp::Xor, right: Box::new(right), span };
        }
        // Continue comparison
        loop {
            let op = match &self.peek().kind {
                TokenKind::Lt => BinOp::Lt,
                TokenKind::Gt => BinOp::Gt,
                TokenKind::LtEq => BinOp::LtEq,
                TokenKind::GtEq => BinOp::GtEq,
                _ => break,
            };
            let span = self.advance().span;
            let right = self.parse_range()?;
            left = Expr::BinaryOp { left: Box::new(left), op, right: Box::new(right), span };
        }
        // Continue equality
        loop {
            let op = match &self.peek().kind {
                TokenKind::EqEq => BinOp::Eq,
                TokenKind::BangEq => BinOp::NotEq,
                _ => break,
            };
            let span = self.advance().span;
            let right = self.parse_comparison()?;
            left = Expr::BinaryOp { left: Box::new(left), op, right: Box::new(right), span };
        }
        // Continue and/or
        while self.check(&TokenKind::And) {
            let span = self.advance().span;
            let right = self.parse_equality()?;
            left = Expr::BinaryOp { left: Box::new(left), op: BinOp::And, right: Box::new(right), span };
        }
        while self.check(&TokenKind::Or) {
            let span = self.advance().span;
            let right = self.parse_and()?;
            left = Expr::BinaryOp { left: Box::new(left), op: BinOp::Or, right: Box::new(right), span };
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr, SlopError> {
        let mut left = self.parse_equality()?;
        while self.check(&TokenKind::And) {
            let span = self.advance().span;
            let right = self.parse_equality()?;
            left = Expr::BinaryOp { left: Box::new(left), op: BinOp::And, right: Box::new(right), span };
        }
        Ok(left)
    }

    fn parse_equality(&mut self) -> Result<Expr, SlopError> {
        let mut left = self.parse_comparison()?;
        loop {
            let op = match &self.peek().kind {
                TokenKind::EqEq => BinOp::Eq,
                TokenKind::BangEq => BinOp::NotEq,
                _ => break,
            };
            let span = self.advance().span;
            let right = self.parse_comparison()?;
            left = Expr::BinaryOp { left: Box::new(left), op, right: Box::new(right), span };
        }
        Ok(left)
    }

    fn parse_comparison(&mut self) -> Result<Expr, SlopError> {
        let mut left = self.parse_range()?;
        loop {
            let op = match &self.peek().kind {
                TokenKind::Lt => BinOp::Lt,
                TokenKind::Gt => BinOp::Gt,
                TokenKind::LtEq => BinOp::LtEq,
                TokenKind::GtEq => BinOp::GtEq,
                _ => break,
            };
            let span = self.advance().span;
            let right = self.parse_range()?;
            left = Expr::BinaryOp { left: Box::new(left), op, right: Box::new(right), span };
        }
        Ok(left)
    }

    fn parse_range(&mut self) -> Result<Expr, SlopError> {
        let left = self.parse_additive()?;
        match &self.peek().kind {
            TokenKind::DotDot => {
                let span = self.advance().span;
                // Check if there's an end value (not EOF, newline, pipe, comma, bracket, paren, etc.)
                let end = if matches!(self.peek().kind,
                    TokenKind::Eof | TokenKind::Newline | TokenKind::Pipe |
                    TokenKind::Comma | TokenKind::RBracket | TokenKind::RParen |
                    TokenKind::RBrace | TokenKind::Indent | TokenKind::Dedent
                ) {
                    None
                } else {
                    Some(Box::new(self.parse_additive()?))
                };
                Ok(Expr::Range { start: Box::new(left), end, inclusive: false, span })
            }
            TokenKind::DotDotEq => {
                let span = self.advance().span;
                let end = Some(Box::new(self.parse_additive()?));
                Ok(Expr::Range { start: Box::new(left), end, inclusive: true, span })
            }
            _ => Ok(left),
        }
    }

    fn parse_additive(&mut self) -> Result<Expr, SlopError> {
        let mut left = self.parse_multiplicative()?;
        loop {
            let op = match &self.peek().kind {
                TokenKind::Plus => BinOp::Add,
                TokenKind::Minus => BinOp::Sub,
                TokenKind::Ampersand => BinOp::Intersect,
                TokenKind::Caret => BinOp::Xor,
                _ => break,
            };
            let span = self.advance().span;
            let right = self.parse_multiplicative()?;
            left = Expr::BinaryOp { left: Box::new(left), op, right: Box::new(right), span };
        }
        Ok(left)
    }

    fn parse_multiplicative(&mut self) -> Result<Expr, SlopError> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match &self.peek().kind {
                TokenKind::Star => BinOp::Mul,
                TokenKind::Slash => BinOp::Div,
                TokenKind::Percent => BinOp::Mod,
                _ => break,
            };
            let span = self.advance().span;
            let right = self.parse_unary()?;
            left = Expr::BinaryOp { left: Box::new(left), op, right: Box::new(right), span };
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, SlopError> {
        match &self.peek().kind {
            TokenKind::Minus => {
                let span = self.advance().span;
                let expr = self.parse_unary()?;
                Ok(Expr::UnaryOp { op: UnaryOp::Neg, expr: Box::new(expr), span })
            }
            TokenKind::Bang | TokenKind::Not => {
                let span = self.advance().span;
                let expr = self.parse_unary()?;
                Ok(Expr::UnaryOp { op: UnaryOp::Not, expr: Box::new(expr), span })
            }
            _ => self.parse_postfix(),
        }
    }

    fn parse_postfix(&mut self) -> Result<Expr, SlopError> {
        let mut expr = self.parse_primary()?;

        loop {
            if self.check(&TokenKind::LParen) && !(self.peek().after_space && self.is_arrow_params()) {
                let span = self.advance().span;
                let mut args = Vec::new();
                if !self.check(&TokenKind::RParen) {
                    args.push(self.parse_expr()?);
                    while self.check(&TokenKind::Comma) {
                        self.advance();
                        args.push(self.parse_expr()?);
                    }
                }
                self.expect(&TokenKind::RParen)?;

                if let Expr::Ident(name, _) = &expr {
                    if name == "print" && args.len() == 1 {
                        expr = Expr::Print(Box::new(args.remove(0)), span);
                        continue;
                    }
                }

                expr = Expr::Call { callee: Box::new(expr), args, span };
            } else if self.check(&TokenKind::Dot) {
                let span = self.advance().span;
                let field = self.expect_ident("expected field name after '.'")?;
                expr = Expr::FieldAccess { object: Box::new(expr), field, span };
            } else if self.check(&TokenKind::LBracket) {
                if self.peek().after_space && matches!(expr, Expr::Ident(_, _)) {
                    // Space before [ on ident: paren-free call with list arg
                    let span = expr.span();
                    let mut arg = self.parse_primary()?;
                    // Wrap list containing placeholders into implicit lambda
                    if Self::contains_placeholder(&arg) {
                        arg = Self::wrap_implicit_lambda(arg);
                    }
                    let mut args = vec![arg];
                    if let Some(arg2) = self.try_parse_atom()? {
                        args.push(arg2);
                    }
                    if let Expr::Ident(name, _) = &expr {
                        if name == "print" && args.len() == 1 {
                            expr = Expr::Print(Box::new(args.remove(0)), span);
                            continue;
                        }
                    }
                    expr = Expr::Call { callee: Box::new(expr), args, span };
                } else {
                    // No space: index or slice access
                    let span = self.advance().span;

                    // Check for slice: [:end]
                    if self.check(&TokenKind::Colon) {
                        self.advance();
                        let end = if self.check(&TokenKind::RBracket) {
                            None
                        } else {
                            Some(Box::new(self.parse_expr()?))
                        };
                        self.expect(&TokenKind::RBracket)?;
                        expr = Expr::SliceAccess { object: Box::new(expr), start: None, end, span };
                    } else {
                        let first = self.parse_expr()?;
                        if self.check(&TokenKind::Colon) {
                            // Slice: [start:end]
                            self.advance();
                            let end = if self.check(&TokenKind::RBracket) {
                                None
                            } else {
                                Some(Box::new(self.parse_expr()?))
                            };
                            self.expect(&TokenKind::RBracket)?;
                            expr = Expr::SliceAccess { object: Box::new(expr), start: Some(Box::new(first)), end, span };
                        } else {
                            // Regular index (possibly multi-index)
                            let mut indices = vec![first];
                            while self.check(&TokenKind::Comma) {
                                self.advance();
                                indices.push(self.parse_expr()?);
                            }
                            self.expect(&TokenKind::RBracket)?;
                            expr = Expr::IndexAccess { object: Box::new(expr), indices, span };
                        }
                    }
                }
            } else if self.check(&TokenKind::ColonColon) {
                if let Expr::Ident(enum_name, _) = &expr {
                    let enum_name = enum_name.clone();
                    self.advance();
                    let span = self.peek().span;
                    let variant = self.expect_ident("expected variant name after '::'")?;

                    let mut fields = Vec::new();
                    if self.check(&TokenKind::LBrace) {
                        self.advance();
                        self.skip_newlines();
                        if !self.check(&TokenKind::RBrace) {
                            let (k, v) = self.parse_field_init()?;
                            fields.push((k, v));
                            while self.check(&TokenKind::Comma) {
                                self.advance();
                                self.skip_newlines();
                                if self.check(&TokenKind::RBrace) { break; }
                                let (k, v) = self.parse_field_init()?;
                                fields.push((k, v));
                            }
                        }
                        self.skip_newlines();
                        self.expect(&TokenKind::RBrace)?;
                    }

                    expr = Expr::EnumVariantLit { enum_name, variant, fields, span };
                } else {
                    break;
                }
            } else if self.check(&TokenKind::LBrace) {
                // Struct construction: Name { key: val, ... }
                if let Expr::Ident(name, _) = &expr {
                    if self.is_struct_lit() {
                        let name = name.clone();
                        let span = self.advance().span;
                        self.skip_whitespace_tokens();
                        let mut fields = Vec::new();
                        if !self.check(&TokenKind::RBrace) {
                            let (k, v) = self.parse_field_init()?;
                            fields.push((k, v));
                            loop {
                                let had_comma = self.check(&TokenKind::Comma);
                                if had_comma { self.advance(); }
                                self.skip_whitespace_tokens();
                                if self.check(&TokenKind::RBrace) { break; }
                                if !had_comma && !self.is_field_name_token(&self.peek().kind) {
                                    break;
                                }
                                let (k, v) = self.parse_field_init()?;
                                fields.push((k, v));
                            }
                        }
                        self.skip_whitespace_tokens();
                        self.expect(&TokenKind::RBrace)?;
                        expr = Expr::StructLit { name, fields, span };
                        continue;
                    }
                }
                break;
            } else if self.can_start_paren_free_arg(&expr) {
                let span = expr.span();
                let mut args = Vec::new();
                if let Some(arg1) = self.try_parse_atom()? {
                    args.push(arg1);
                    if let Some(arg2) = self.try_parse_atom()? {
                        args.push(arg2);
                    }
                }
                if args.is_empty() { break; }

                if let Expr::Ident(name, _) = &expr {
                    if name == "print" && args.len() == 1 {
                        expr = Expr::Print(Box::new(args.remove(0)), span);
                        continue;
                    }
                }

                expr = Expr::Call { callee: Box::new(expr), args, span };
            } else {
                break;
            }
        }

        Ok(expr)
    }

    fn can_start_paren_free_arg(&self, expr: &Expr) -> bool {
        if !matches!(expr, Expr::Ident(_, _)) { return false; }
        self.is_atom_start()
    }

    fn is_atom_start(&self) -> bool {
        if matches!(self.peek().kind, TokenKind::Minus | TokenKind::Bang | TokenKind::Not) {
            // -? or !? as implicit lambda
            return self.peek_at(1).is_some_and(|t| matches!(t.kind, TokenKind::Question));
        }
        matches!(
            self.peek().kind,
            TokenKind::Int(_) | TokenKind::Float(_) | TokenKind::StringLit(_)
            | TokenKind::InterpString(_)
            | TokenKind::True | TokenKind::False | TokenKind::Nil | TokenKind::Ident(_)
            | TokenKind::LParen | TokenKind::LBracket | TokenKind::Question
        )
    }

    fn try_parse_atom(&mut self) -> Result<Option<Expr>, SlopError> {
        // Arrow lambda as an atom
        if let TokenKind::Ident(_) = &self.peek().kind {
            if self.peek_at(1).is_some_and(|t| matches!(t.kind, TokenKind::ThinArrow)) {
                let expr = self.parse_arrow()?;
                return Ok(Some(expr));
            }
        }
        if self.check(&TokenKind::LParen) && self.is_arrow_params() {
            let expr = self.parse_arrow()?;
            return Ok(Some(expr));
        }

        // Implicit lambda: -? or !? starts an expression that becomes a lambda
        if matches!(self.peek().kind, TokenKind::Minus | TokenKind::Bang | TokenKind::Not) && self.peek_at(1).is_some_and(|t| matches!(t.kind, TokenKind::Question)) {
            let expr = self.parse_or()?;
            let expr = if Self::contains_placeholder(&expr) {
                Self::wrap_implicit_lambda(expr)
            } else {
                expr
            };
            return Ok(Some(expr));
        }
        if self.check(&TokenKind::Question) {
            let expr = self.parse_or()?;
            let expr = if Self::contains_placeholder(&expr) {
                Self::wrap_implicit_lambda(expr)
            } else {
                expr
            };
            return Ok(Some(expr));
        }

        if !self.is_atom_start() { return Ok(None); }

        let mut expr = self.parse_primary()?;
        // Consume postfix dot access, indexing, and calls on the atom
        loop {
            if self.check(&TokenKind::LParen) && !self.peek().after_space {
                // Parenthesized call: len(?) etc.
                let span = self.advance().span;
                let mut args = Vec::new();
                if !self.check(&TokenKind::RParen) {
                    args.push(self.parse_expr()?);
                    while self.check(&TokenKind::Comma) {
                        self.advance();
                        args.push(self.parse_expr()?);
                    }
                }
                self.expect(&TokenKind::RParen)?;
                expr = Expr::Call { callee: Box::new(expr), args, span };
            } else if self.check(&TokenKind::Dot) {
                let span = self.advance().span;
                let field = self.expect_ident("expected field name after '.'")?;
                expr = Expr::FieldAccess { object: Box::new(expr), field, span };
            } else if self.check(&TokenKind::LBracket) && !self.peek().after_space {
                let span = self.advance().span;
                // Check for slice
                if self.check(&TokenKind::Colon) {
                    self.advance();
                    let end = if self.check(&TokenKind::RBracket) { None } else { Some(Box::new(self.parse_expr()?)) };
                    self.expect(&TokenKind::RBracket)?;
                    expr = Expr::SliceAccess { object: Box::new(expr), start: None, end, span };
                } else {
                    let index = self.parse_expr()?;
                    if self.check(&TokenKind::Colon) {
                        self.advance();
                        let end = if self.check(&TokenKind::RBracket) { None } else { Some(Box::new(self.parse_expr()?)) };
                        self.expect(&TokenKind::RBracket)?;
                        expr = Expr::SliceAccess { object: Box::new(expr), start: Some(Box::new(index)), end, span };
                    } else {
                        self.expect(&TokenKind::RBracket)?;
                        expr = Expr::IndexAccess { object: Box::new(expr), indices: vec![index], span };
                    }
                }
            } else {
                break;
            }
        }
        // If the atom contains a placeholder, continue parsing binary ops
        // so that `int(?) + 10` becomes one implicit lambda, not just `int(?)`
        let expr = if Self::contains_placeholder(&expr) {
            let expr = self.parse_or_with_left(expr)?;
            Self::wrap_implicit_lambda(expr)
        } else {
            expr
        };
        Ok(Some(expr))
    }

    fn parse_primary(&mut self) -> Result<Expr, SlopError> {
        let token = self.peek().clone();

        match &token.kind {
            TokenKind::Int(n) => { let n = *n; self.advance(); Ok(Expr::IntLit(n, token.span)) }
            TokenKind::Float(n) => { let n = *n; self.advance(); Ok(Expr::FloatLit(n, token.span)) }
            TokenKind::StringLit(s) => { let s = s.clone(); self.advance(); Ok(Expr::StringLit(s, token.span)) }
            TokenKind::InterpString(parts) => {
                let parts = parts.clone();
                let span = token.span;
                self.advance();
                self.parse_interp_string(parts, span)
            }
            TokenKind::True => { self.advance(); Ok(Expr::BoolLit(true, token.span)) }
            TokenKind::False => { self.advance(); Ok(Expr::BoolLit(false, token.span)) }
            TokenKind::Nil => { self.advance(); Ok(Expr::Ident("nil".to_string(), token.span)) }
            TokenKind::Ident(name) => { let name = name.clone(); self.advance(); Ok(Expr::Ident(name, token.span)) }
            TokenKind::Part => { self.advance(); Ok(Expr::Ident("part".to_string(), token.span)) }
            TokenKind::Input => { self.advance(); Ok(Expr::Ident("input".to_string(), token.span)) }
            TokenKind::LParen => {
                self.advance();
                let expr = self.parse_expr()?;
                self.expect(&TokenKind::RParen)?;
                Ok(expr)
            }
            TokenKind::LBrace => {
                // Map or set literal (blocks use indentation now)
                self.parse_map_or_set_literal()
            }
            TokenKind::LBracket => self.parse_list(),
            TokenKind::If => self.parse_if(),
            TokenKind::Loop => self.parse_loop(),
            TokenKind::While => self.parse_while(),
            TokenKind::Match => self.parse_match(),
            TokenKind::Grid => self.parse_grid(),
            TokenKind::Question => {
                let span = self.advance().span;
                Ok(Expr::Placeholder(span))
            }
            TokenKind::Fn => {
                Err(SlopError::Parser(
                    "use arrow syntax instead: x -> body or (a, b) -> body".to_string(),
                    token.span,
                ))
            }
            _ => Err(SlopError::Parser(
                format!("unexpected token {:?}", token.kind),
                token.span,
            )),
        }
    }

    fn is_struct_lit(&self) -> bool {
        if !matches!(self.peek().kind, TokenKind::LBrace) { return false; }
        let next = self.peek_at(1);
        match next {
            Some(t) if self.is_field_name_token(&t.kind) => {
                self.peek_at(2).is_some_and(|t| matches!(t.kind, TokenKind::Colon))
            }
            Some(t) if matches!(t.kind, TokenKind::RBrace) => true,
            _ => false,
        }
    }

    fn is_field_name_token(&self, kind: &TokenKind) -> bool {
        matches!(kind, TokenKind::Ident(_) | TokenKind::Grid | TokenKind::Part | TokenKind::Input | TokenKind::Match | TokenKind::And | TokenKind::Or | TokenKind::Not)
    }

    fn parse_map_or_set_literal(&mut self) -> Result<Expr, SlopError> {
        let span = self.expect(&TokenKind::LBrace)?.span;
        self.skip_whitespace_tokens();

        // Empty map: {:}
        if self.check(&TokenKind::Colon) {
            self.advance();
            self.skip_whitespace_tokens();
            self.expect(&TokenKind::RBrace)?;
            return Ok(Expr::MapLit(Vec::new(), span));
        }

        // Empty braces {} — empty map
        if self.check(&TokenKind::RBrace) {
            self.advance();
            return Ok(Expr::MapLit(Vec::new(), span));
        }

        // Peek ahead: if it's `ident:` it's a map, otherwise a set
        if self.is_map_start() {
            // Map: { key: value, ... }
            let mut fields = Vec::new();
            let (k, v) = self.parse_field_init()?;
            fields.push((k, v));
            loop {
                let had_comma = self.check(&TokenKind::Comma);
                if had_comma { self.advance(); }
                self.skip_whitespace_tokens();
                if self.check(&TokenKind::RBrace) { break; }
                if !had_comma && !self.is_field_name_token(&self.peek().kind) {
                    break;
                }
                let (k, v) = self.parse_field_init()?;
                fields.push((k, v));
            }
            self.skip_whitespace_tokens();
            self.expect(&TokenKind::RBrace)?;
            Ok(Expr::MapLit(fields, span))
        } else {
            // Set: { value, value, ... }
            let mut items = Vec::new();
            items.push(self.parse_expr()?);
            while self.check(&TokenKind::Comma) {
                self.advance();
                self.skip_whitespace_tokens();
                if self.check(&TokenKind::RBrace) { break; }
                items.push(self.parse_expr()?);
            }
            self.skip_whitespace_tokens();
            self.expect(&TokenKind::RBrace)?;
            Ok(Expr::SetLit(items, span))
        }
    }

    fn is_map_start(&self) -> bool {
        // Check if current position looks like key: value (map) vs bare value (set)
        if self.is_field_name_token(&self.peek().kind) {
            // Look past the ident to see if there's a colon
            if let Some(next) = self.peek_at(1) {
                return matches!(next.kind, TokenKind::Colon);
            }
        }
        false
    }

    fn parse_field_init(&mut self) -> Result<(String, Expr), SlopError> {
        let key = self.expect_field_name()?;
        self.expect(&TokenKind::Colon)?;
        let value = self.parse_expr()?;
        let value = if Self::contains_placeholder(&value) {
            Self::wrap_implicit_lambda(value)
        } else {
            value
        };
        Ok((key, value))
    }

    fn expect_field_name(&mut self) -> Result<String, SlopError> {
        // Accept identifiers and keywords as field names
        match &self.peek().kind {
            TokenKind::Ident(n) => { let n = n.clone(); self.advance(); Ok(n) }
            TokenKind::Grid => { self.advance(); Ok("grid".to_string()) }
            TokenKind::Part => { self.advance(); Ok("part".to_string()) }
            TokenKind::Input => { self.advance(); Ok("input".to_string()) }
            TokenKind::Match => { self.advance(); Ok("match".to_string()) }
            TokenKind::And => { self.advance(); Ok("and".to_string()) }
            TokenKind::Or => { self.advance(); Ok("or".to_string()) }
            TokenKind::Not => { self.advance(); Ok("not".to_string()) }
            _ => Err(SlopError::Parser("expected field name".to_string(), self.peek().span)),
        }
    }

    fn parse_match(&mut self) -> Result<Expr, SlopError> {
        let span = self.advance().span;

        // Cond-style match: no scrutinee, just conditions
        if self.check(&TokenKind::Newline) || self.check(&TokenKind::Indent) {
            self.skip_newlines();
            self.expect(&TokenKind::Indent)?;
            self.skip_newlines();

            let mut arms = Vec::new();
            while !self.check(&TokenKind::Dedent) && !self.is_at_end() {
                // Check for wildcard default arm
                if self.peek().kind == TokenKind::Ident("_".to_string()) {
                    self.advance();
                    self.expect(&TokenKind::Arrow)?;
                    let body = if self.check_after_newlines(&TokenKind::Indent) {
                        self.parse_block()?
                    } else {
                        self.parse_expr()?
                    };
                    arms.push((Expr::BoolLit(true, span), body));
                } else {
                    let cond = self.parse_expr()?;
                    self.expect(&TokenKind::Arrow)?;
                    let body = if self.check_after_newlines(&TokenKind::Indent) {
                        self.parse_block()?
                    } else {
                        self.parse_expr()?
                    };
                    arms.push((cond, body));
                }
                self.skip_newlines();
            }
            self.expect(&TokenKind::Dedent)?;
            return Ok(Expr::Cond { arms, span });
        }

        let scrutinee = self.parse_pipeline()?;

        // Expect indented block with match arms
        self.skip_newlines();
        self.expect(&TokenKind::Indent)?;
        self.skip_newlines();

        let mut arms = Vec::new();
        while !self.check(&TokenKind::Dedent) && !self.is_at_end() {
            let pattern = self.parse_pattern()?;
            self.expect(&TokenKind::Arrow)?; // =>
            // Arm body: either inline or indented block
            let body = if self.check_after_newlines(&TokenKind::Indent) {
                self.parse_block()?
            } else {
                self.parse_expr()?
            };
            arms.push((pattern, body));
            self.skip_newlines();
        }
        self.expect(&TokenKind::Dedent)?;

        Ok(Expr::Match { scrutinee: Box::new(scrutinee), arms, span })
    }

    fn parse_pattern(&mut self) -> Result<Pattern, SlopError> {
        let token = self.peek().clone();
        match &token.kind {
            TokenKind::Ident(name) if name == "_" => {
                self.advance();
                Ok(Pattern::Wildcard(token.span))
            }
            TokenKind::Ident(name) => {
                let name = name.clone();
                self.advance();

                if self.check(&TokenKind::ColonColon) {
                    self.advance();
                    let variant = self.expect_ident("expected variant name")?;
                    let mut fields = Vec::new();

                    if self.check(&TokenKind::LBrace) {
                        self.advance();
                        self.skip_newlines();
                        if !self.check(&TokenKind::RBrace) {
                            let field_name = self.expect_ident("expected field name")?;
                            fields.push((field_name.clone(), Pattern::Ident(field_name, self.peek().span)));
                            while self.check(&TokenKind::Comma) {
                                self.advance();
                                self.skip_newlines();
                                if self.check(&TokenKind::RBrace) { break; }
                                let field_name = self.expect_ident("expected field name")?;
                                fields.push((field_name.clone(), Pattern::Ident(field_name, self.peek().span)));
                            }
                        }
                        self.skip_newlines();
                        self.expect(&TokenKind::RBrace)?;
                    }

                    Ok(Pattern::EnumVariant { enum_name: name, variant, fields, span: token.span })
                } else {
                    Ok(Pattern::Ident(name, token.span))
                }
            }
            TokenKind::Int(n) => { let n = *n; self.advance(); Ok(Pattern::Literal(Expr::IntLit(n, token.span))) }
            TokenKind::Float(n) => { let n = *n; self.advance(); Ok(Pattern::Literal(Expr::FloatLit(n, token.span))) }
            TokenKind::StringLit(s) => { let s = s.clone(); self.advance(); Ok(Pattern::Literal(Expr::StringLit(s, token.span))) }
            TokenKind::True => { self.advance(); Ok(Pattern::Literal(Expr::BoolLit(true, token.span))) }
            TokenKind::False => { self.advance(); Ok(Pattern::Literal(Expr::BoolLit(false, token.span))) }
            TokenKind::Nil => { self.advance(); Ok(Pattern::Ident("nil".to_string(), token.span)) }
            _ => Err(SlopError::Parser(format!("unexpected pattern token {:?}", token.kind), token.span)),
        }
    }

    fn parse_grid(&mut self) -> Result<Expr, SlopError> {
        let span = self.advance().span; // consume 'grid'
        let source = self.parse_pipeline()?; // the string expression

        // Expect indented block with char => value mappings
        self.skip_newlines();
        self.expect(&TokenKind::Indent)?;
        self.skip_newlines();

        let mut mappings = Vec::new();
        while !self.check(&TokenKind::Dedent) && !self.is_at_end() {
            let pattern = self.parse_pattern()?;
            self.expect(&TokenKind::Arrow)?; // =>
            let value = if self.check_after_newlines(&TokenKind::Indent) {
                self.parse_block()?
            } else {
                self.parse_expr()?
            };
            mappings.push((pattern, value));
            self.skip_newlines();
        }
        self.expect(&TokenKind::Dedent)?;

        Ok(Expr::GridLit { source: Box::new(source), mappings, span })
    }

    fn parse_interp_string(&mut self, parts: Vec<InterpPart>, span: Span) -> Result<Expr, SlopError> {
        let mut interp_parts = Vec::new();
        for part in parts {
            match part {
                InterpPart::Lit(s) => {
                    interp_parts.push(StringInterpPart::Lit(s));
                }
                InterpPart::Expr(src) => {
                    let mut lexer = Lexer::new(&src);
                    let tokens = lexer.tokenize().map_err(|e| {
                        SlopError::Parser(format!("in string interpolation: {}", e), span)
                    })?;
                    let mut sub_parser = Parser::new(tokens);
                    let expr = sub_parser.parse_expr().map_err(|e| {
                        SlopError::Parser(format!("in string interpolation: {}", e), span)
                    })?;
                    interp_parts.push(StringInterpPart::Expr(Box::new(expr)));
                }
            }
        }
        Ok(Expr::StringInterp(interp_parts, span))
    }

    // Block: expects INDENT ... DEDENT
    fn parse_block(&mut self) -> Result<Expr, SlopError> {
        self.skip_newlines();
        let span = self.expect(&TokenKind::Indent)?.span;
        let mut exprs = Vec::new();

        self.skip_newlines();
        while !self.check(&TokenKind::Dedent) && !self.is_at_end() {
            let expr = self.parse_statement()?;
            exprs.push(expr);
            self.skip_newlines();
        }
        self.expect(&TokenKind::Dedent)?;

        Ok(Expr::Block(exprs, span))
    }

    fn parse_list(&mut self) -> Result<Expr, SlopError> {
        let span = self.expect(&TokenKind::LBracket)?.span;
        let mut items = Vec::new();

        self.skip_whitespace_tokens();
        if !self.check(&TokenKind::RBracket) {
            items.push(self.parse_expr()?);
            while self.check(&TokenKind::Comma) {
                self.advance();
                self.skip_whitespace_tokens();
                if self.check(&TokenKind::RBracket) { break; }
                items.push(self.parse_expr()?);
            }
        }
        self.skip_whitespace_tokens();
        self.expect(&TokenKind::RBracket)?;

        Ok(Expr::ListLit(items, span))
    }

    fn parse_if(&mut self) -> Result<Expr, SlopError> {
        let span = self.advance().span;
        let cond = self.parse_pipeline()?; // parse condition up to block
        let then_block = self.parse_block()?;

        self.skip_newlines();
        let else_block = if self.check(&TokenKind::Else) {
            self.advance();
            if self.check(&TokenKind::If) {
                Some(Box::new(self.parse_if()?))
            } else {
                Some(Box::new(self.parse_block()?))
            }
        } else {
            None
        };

        Ok(Expr::If { cond: Box::new(cond), then_block: Box::new(then_block), else_block, span })
    }

    fn parse_loop(&mut self) -> Result<Expr, SlopError> {
        let span = self.advance().span;
        let body = self.parse_block()?;
        Ok(Expr::Loop { body: Box::new(body), span })
    }

    fn parse_while(&mut self) -> Result<Expr, SlopError> {
        let span = self.advance().span;
        let cond = self.parse_expr()?;
        let body = self.parse_block()?;
        Ok(Expr::While { cond: Box::new(cond), body: Box::new(body), span })
    }

    // Helper methods

    fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn peek_at(&self, offset: usize) -> Option<&Token> {
        self.tokens.get(self.pos + offset)
    }

    fn advance(&mut self) -> &Token {
        let tok = &self.tokens[self.pos];
        if self.pos < self.tokens.len() - 1 { self.pos += 1; }
        tok
    }

    fn check(&self, kind: &TokenKind) -> bool {
        std::mem::discriminant(&self.peek().kind) == std::mem::discriminant(kind)
    }

    // Check if a token kind appears after skipping newlines (without consuming)
    /// Check if a Pipe token appears after Newline/Indent (but not Dedent).
    /// This allows pipelines to be continued with indentation for readability.
    /// We don't skip Dedent because a pipe after dedent belongs to the parent expression.
    fn check_pipe_after_whitespace(&self) -> bool {
        let mut i = self.pos;
        while i < self.tokens.len() && matches!(self.tokens[i].kind, TokenKind::Newline | TokenKind::Indent) {
            i += 1;
        }
        i > self.pos && i < self.tokens.len() && matches!(self.tokens[i].kind, TokenKind::Pipe)
    }

    /// Skip Newline/Indent tokens to reach the Pipe in a pipeline continuation.
    /// Returns true if an Indent was consumed.
    fn skip_to_pipe(&mut self) -> bool {
        let mut had_indent = false;
        while matches!(self.peek().kind, TokenKind::Newline | TokenKind::Indent) {
            if matches!(self.peek().kind, TokenKind::Indent) { had_indent = true; }
            self.advance();
        }
        had_indent
    }

    fn check_after_newlines(&self, kind: &TokenKind) -> bool {
        let mut i = self.pos;
        while i < self.tokens.len() && matches!(self.tokens[i].kind, TokenKind::Newline) {
            i += 1;
        }
        i < self.tokens.len() && std::mem::discriminant(&self.tokens[i].kind) == std::mem::discriminant(kind)
    }

    fn expect(&mut self, kind: &TokenKind) -> Result<Token, SlopError> {
        if self.check(kind) {
            Ok(self.advance().clone())
        } else {
            let tok = self.peek();
            Err(SlopError::Parser(
                format!("expected {:?}, got {:?}", kind, tok.kind),
                tok.span,
            ))
        }
    }

    fn expect_ident(&mut self, msg: &str) -> Result<String, SlopError> {
        match &self.peek().kind {
            TokenKind::Ident(n) => {
                let n = n.clone();
                self.advance();
                Ok(n)
            }
            _ => Err(SlopError::Parser(msg.to_string(), self.peek().span)),
        }
    }

    fn contains_placeholder(expr: &Expr) -> bool {
        match expr {
            Expr::Placeholder(_) => true,
            Expr::BinaryOp { left, right, .. } => {
                Self::contains_placeholder(left) || Self::contains_placeholder(right)
            }
            Expr::UnaryOp { expr, .. } => Self::contains_placeholder(expr),
            Expr::Call { callee, args, .. } => {
                Self::contains_placeholder(callee) || args.iter().any(Self::contains_placeholder)
            }
            Expr::FieldAccess { object, .. } => Self::contains_placeholder(object),
            Expr::IndexAccess { object, indices, .. } => {
                Self::contains_placeholder(object) || indices.iter().any(Self::contains_placeholder)
            }
            Expr::Block(exprs, _) => exprs.iter().any(Self::contains_placeholder),
            Expr::ListLit(items, _) => items.iter().any(Self::contains_placeholder),
            Expr::StringInterp(parts, _) => parts.iter().any(|p| match p {
                StringInterpPart::Expr(e) => Self::contains_placeholder(e),
                _ => false,
            }),
            _ => false,
        }
    }

    fn replace_placeholders(expr: Expr) -> Expr {
        match expr {
            Expr::Placeholder(span) => Expr::Ident("__q__".to_string(), span),
            Expr::BinaryOp { left, op, right, span } => Expr::BinaryOp {
                left: Box::new(Self::replace_placeholders(*left)),
                op,
                right: Box::new(Self::replace_placeholders(*right)),
                span,
            },
            Expr::UnaryOp { op, expr, span } => Expr::UnaryOp {
                op,
                expr: Box::new(Self::replace_placeholders(*expr)),
                span,
            },
            Expr::Call { callee, args, span } => Expr::Call {
                callee: Box::new(Self::replace_placeholders(*callee)),
                args: args.into_iter().map(Self::replace_placeholders).collect(),
                span,
            },
            Expr::FieldAccess { object, field, span } => Expr::FieldAccess {
                object: Box::new(Self::replace_placeholders(*object)),
                field,
                span,
            },
            Expr::IndexAccess { object, indices, span } => Expr::IndexAccess {
                object: Box::new(Self::replace_placeholders(*object)),
                indices: indices.into_iter().map(Self::replace_placeholders).collect(),
                span,
            },
            Expr::Block(exprs, span) => Expr::Block(
                exprs.into_iter().map(Self::replace_placeholders).collect(),
                span,
            ),
            Expr::ListLit(items, span) => Expr::ListLit(
                items.into_iter().map(Self::replace_placeholders).collect(),
                span,
            ),
            Expr::StringInterp(parts, span) => Expr::StringInterp(
                parts.into_iter().map(|p| match p {
                    StringInterpPart::Expr(e) => StringInterpPart::Expr(Box::new(Self::replace_placeholders(*e))),
                    other => other,
                }).collect(),
                span,
            ),
            other => other,
        }
    }

    fn wrap_implicit_lambda(expr: Expr) -> Expr {
        let span = expr.span();
        let body = Self::replace_placeholders(expr);
        Expr::Fn { params: vec!["__q__".to_string()], body: Box::new(body), span }
    }

    fn skip_newlines(&mut self) {
        while self.check(&TokenKind::Newline) { self.advance(); }
    }

    /// Skip newlines, indents, and dedents — used inside {} where indentation is irrelevant
    fn skip_whitespace_tokens(&mut self) {
        while matches!(self.peek().kind, TokenKind::Newline | TokenKind::Indent | TokenKind::Dedent) {
            self.advance();
        }
    }

    fn is_at_end(&self) -> bool {
        matches!(self.peek().kind, TokenKind::Eof)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::Lexer;

    fn parse(input: &str) -> Vec<Expr> {
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();
        let mut parser = Parser::new(tokens);
        parser.parse().unwrap()
    }

    #[test] fn test_parse_int() { assert!(matches!(&parse("42")[0], Expr::IntLit(42, _))); }
    #[test] fn test_parse_string() { assert!(matches!(&parse("\"hello\"")[0], Expr::StringLit(s, _) if s == "hello")); }
    #[test] fn test_parse_bool() { assert!(matches!(&parse("true")[0], Expr::BoolLit(true, _))); }
    #[test] fn test_parse_print_parens() { assert!(matches!(&parse("print(42)")[0], Expr::Print(_, _))); }
    #[test] fn test_parse_print_no_parens() { assert!(matches!(&parse("print 42")[0], Expr::Print(_, _))); }
    #[test] fn test_parse_binary_op() { assert!(matches!(&parse("1 + 2")[0], Expr::BinaryOp { op: BinOp::Add, .. })); }
    #[test] fn test_parse_unary_neg() { assert!(matches!(&parse("-5")[0], Expr::UnaryOp { op: UnaryOp::Neg, .. })); }
    #[test] fn test_parse_let() { assert!(matches!(&parse("let x = 42")[0], Expr::Let { name, .. } if name == "x")); }
    #[test] fn test_parse_assignment() { assert!(matches!(&parse("x = 10")[0], Expr::Assign { name, .. } if name == "x")); }
    #[test] fn test_parse_arrow_single() { assert!(matches!(&parse("x -> x * 2")[0], Expr::Fn { params, .. } if params == &["x"])); }
    #[test] fn test_parse_arrow_multi() { assert!(matches!(&parse("(a, b) -> a + b")[0], Expr::Fn { params, .. } if params.len() == 2)); }
    #[test] fn test_parse_paren_free() { assert!(matches!(&parse("f 42")[0], Expr::Call { args, .. } if args.len() == 1)); }
    #[test] fn test_parse_list() { assert!(matches!(&parse("[1, 2, 3]")[0], Expr::ListLit(v, _) if v.len() == 3)); }
    #[test] fn test_parse_pipeline() { assert!(matches!(&parse("5 | double")[0], Expr::Call { args, .. } if args.len() == 1)); }
    #[test] fn test_parse_map() { assert!(matches!(&parse("{ x: 1, y: 2 }")[0], Expr::MapLit(f, _) if f.len() == 2)); }
    #[test] fn test_parse_empty_map() { assert!(matches!(&parse("{:}")[0], Expr::MapLit(f, _) if f.is_empty())); }
    #[test] fn test_parse_set() { assert!(matches!(&parse("{1, 2, 3}")[0], Expr::SetLit(v, _) if v.len() == 3)); }
    #[test] fn test_parse_struct_def() { assert!(matches!(&parse("struct Point { x, y }")[0], Expr::StructDef { .. })); }
    #[test] fn test_parse_field_access() { assert!(matches!(&parse("a.b")[0], Expr::FieldAccess { field, .. } if field == "b")); }
    #[test] fn test_parse_index() { assert!(matches!(&parse("a[0]")[0], Expr::IndexAccess { .. })); }

    #[test]
    fn test_parse_if_indented() {
        let input = "if true\n\t1\n\t2";
        let exprs = parse(input);
        assert!(matches!(&exprs[0], Expr::If { .. }));
    }

    #[test]
    fn test_parse_if_else_indented() {
        let input = "if true\n\t1\nelse\n\t2";
        let exprs = parse(input);
        match &exprs[0] {
            Expr::If { else_block, .. } => assert!(else_block.is_some()),
            other => panic!("unexpected: {:?}", other),
        }
    }

    #[test]
    fn test_parse_for_indented() {
        let input = "for x in [1, 2]\n\tx";
        let exprs = parse(input);
        assert!(matches!(&exprs[0], Expr::For { .. }));
    }

    #[test]
    fn test_parse_loop_indented() {
        let input = "loop\n\tbreak 1";
        let exprs = parse(input);
        assert!(matches!(&exprs[0], Expr::Loop { .. }));
    }

    #[test]
    fn test_parse_match_indented() {
        let input = "match x\n\t1 => \"one\"\n\t_ => \"other\"";
        let exprs = parse(input);
        assert!(matches!(&exprs[0], Expr::Match { arms, .. } if arms.len() == 2));
    }

    #[test]
    fn test_parse_fn_rejected() {
        let mut lexer = Lexer::new("fn(x) x * 2");
        let tokens = lexer.tokenize().unwrap();
        let mut parser = Parser::new(tokens);
        assert!(parser.parse().is_err());
    }
}
