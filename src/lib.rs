pub mod ast;
pub mod builtins;
pub mod env;
pub mod error;
pub mod interpreter;
pub mod lexer;
pub mod parser;
pub mod token;
pub mod value;

#[cfg(feature = "wasm")]
use wasm_bindgen::prelude::*;

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn run_slop(source: &str, input: &str) -> String {
    let mut lexer = lexer::Lexer::new(source);
    let tokens = match lexer.tokenize() {
        Ok(t) => t,
        Err(e) => return format!("Error: {}", e.format_with_source(source, "<playground>")),
    };
    let mut parser = parser::Parser::new(tokens);
    let exprs = match parser.parse() {
        Ok(e) => e,
        Err(e) => return format!("Error: {}", e.format_with_source(source, "<playground>")),
    };
    let input_data = if input.is_empty() { None } else { Some(input.to_string()) };
    let mut interp = interpreter::Interpreter::new();
    if let Some(data) = input_data {
        interp = interp.with_input(data);
    }
    match interp.run(&exprs) {
        Ok(()) => interp.output().join("\n"),
        Err(e) => format!("Error: {}", e.format_with_source(source, "<playground>")),
    }
}
