use std::env;
use std::fs;
use std::process;

use sloplang::interpreter::Interpreter;
use sloplang::lexer::Lexer;
use sloplang::parser::Parser;

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        eprintln!("Usage: slop <file.slop>");
        eprintln!("       slop check <file.slop>");
        process::exit(1);
    }

    let (filename, check_only) = if args[1] == "check" {
        if args.len() < 3 {
            eprintln!("Usage: slop check <file.slop>");
            process::exit(1);
        }
        (&args[2], true)
    } else {
        (&args[1], false)
    };

    let source = match fs::read_to_string(filename) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: cannot read '{}': {}", filename, e);
            process::exit(1);
        }
    };

    let mut lexer = Lexer::new(&source);
    let tokens = match lexer.tokenize() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{}", e.format_with_source(&source, filename));
            process::exit(1);
        }
    };

    let mut parser = Parser::new(tokens);
    let exprs = match parser.parse() {
        Ok(e) => e,
        Err(e) => {
            eprintln!("{}", e.format_with_source(&source, filename));
            process::exit(1);
        }
    };

    if check_only {
        eprintln!("OK: {} parsed successfully", filename);
        return;
    }

    let script_dir = std::path::Path::new(filename)
        .parent()
        .map(|p| if p.as_os_str().is_empty() { std::path::PathBuf::from(".") } else { p.to_path_buf() })
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let mut interp = Interpreter::new().with_script_dir(script_dir);
    if let Err(e) = interp.run(&exprs) {
        eprintln!("{}", e.format_with_source(&source, filename));
        process::exit(1);
    }
}
