use std::fmt;

use crate::token::Span;
use crate::value::Value;

#[derive(Debug, Clone)]
pub enum SlopError {
    Lexer(String, Span),
    Parser(String, Span),
    Runtime(String),
}

/// Internal control flow signal used by the interpreter.
/// Separates non-error flow (break/return) from actual errors.
#[derive(Debug, Clone)]
pub enum Signal {
    Break(Value),
    Continue,
    Return(Value),
    Error(SlopError),
}

impl From<SlopError> for Signal {
    fn from(e: SlopError) -> Self {
        Signal::Error(e)
    }
}

impl Signal {
    /// Convert an escaping signal into a SlopError for the public API.
    pub fn into_error(self) -> SlopError {
        match self {
            Signal::Break(_) => SlopError::Runtime("break outside of loop".to_string()),
            Signal::Continue => SlopError::Runtime("continue outside of loop".to_string()),
            Signal::Return(_) => SlopError::Runtime("return outside of function".to_string()),
            Signal::Error(e) => e,
        }
    }
}

impl SlopError {
    /// Format error with source context, showing the offending line and underline.
    pub fn format_with_source(&self, source: &str, filename: &str) -> String {
        match self {
            SlopError::Lexer(msg, span) => {
                let context = source_context(source, span);
                format!("error[lexer]: {}\n  --> {}:{}\n{}", msg, filename, span.line, context)
            }
            SlopError::Parser(msg, span) => {
                let context = source_context(source, span);
                format!("error[parse]: {}\n  --> {}:{}\n{}", msg, filename, span.line, context)
            }
            SlopError::Runtime(msg) => {
                format!("error[runtime]: {}", msg)
            }
        }
    }
}

fn source_context(source: &str, span: &Span) -> String {
    let line_num = span.line as usize;
    let lines: Vec<&str> = source.lines().collect();
    if line_num == 0 || line_num > lines.len() {
        return String::new();
    }
    let line = lines[line_num - 1];
    let line_start = source.lines()
        .take(line_num - 1)
        .map(|l| l.len() + 1) // +1 for newline
        .sum::<usize>();

    let col_start = if span.start >= line_start {
        span.start - line_start
    } else {
        0
    };
    let underline_len = if span.end > span.start {
        (span.end - span.start).min(line.len() - col_start)
    } else {
        1
    };

    let padding = " ".repeat(col_start);
    let underline = "^".repeat(underline_len.max(1));

    let line_num_str = format!("{}", line_num);
    let gutter = " ".repeat(line_num_str.len());
    format!(
        "   {} |\n   {} | {}\n   {} | {}{}",
        gutter, line_num_str, line, gutter, padding, underline
    )
}

impl fmt::Display for SlopError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SlopError::Lexer(msg, span) => {
                write!(f, "error[lexer] [line {}]: {}", span.line, msg)
            }
            SlopError::Parser(msg, span) => {
                write!(f, "error[parse] [line {}]: {}", span.line, msg)
            }
            SlopError::Runtime(msg) => {
                write!(f, "error[runtime]: {}", msg)
            }
        }
    }
}

impl fmt::Display for Signal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Signal::Break(_) => write!(f, "error[runtime]: break outside of loop"),
            Signal::Continue => write!(f, "error[runtime]: continue outside of loop"),
            Signal::Return(_) => write!(f, "error[runtime]: return outside of function"),
            Signal::Error(e) => write!(f, "{}", e),
        }
    }
}

impl std::error::Error for SlopError {}
