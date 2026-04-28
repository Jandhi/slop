# Sloplang

A dynamically-typed scripting language for Advent of Code puzzles. CLI binary is `slop`.

## Build & Test

```bash
cargo build
cargo test
```

## WASM Compilation

Homebrew rust is installed but wasm-pack needs rustup's toolchain:

```bash
export PATH="$HOME/.cargo/bin:$HOME/.rustup/shims:$PATH"
wasm-pack build --target web --features wasm
```

Copy output to the personal site playground:

```bash
cp -r pkg/* /Users/jandohring/dev/projects/personal-site/public/wasm/sloplang/
```

## Project Structure

- `src/lexer.rs` — Tokenizer (tab-based indentation, 4-space → tab conversion)
- `src/parser.rs` — Recursive descent parser with precedence climbing
- `src/ast.rs` — AST node definitions
- `src/interpreter.rs` — Tree-walking interpreter, callback builtins (map, where, fold, etc.)
- `src/builtins.rs` — Built-in functions (non-callback ones are pure `fn(&[Value]) -> Result`)
- `src/value.rs` — Runtime value types
- `src/error.rs` — `SlopError` for user-facing errors, `Signal` for internal control flow (break/continue/return)
- `src/env.rs` — Scoped environment
- `src/lib.rs` — Library root + WASM entry point (`run_slop`)
- `src/main.rs` — CLI entry point
- `tests/integration.rs` — Integration tests (229+)
- `editors/vscode-slop/` — VS Code syntax highlighting extension
- `LANGUAGE.md` — Full language reference

## Architecture Notes

- **Signal vs SlopError**: `Signal` is used internally for control flow (Break, Continue, Return). Only `SlopError` is exposed in the public API. `Interpreter::run()` converts `Signal` → `SlopError` at the boundary.
- **CallbackBuiltin**: Builtins that need to call user functions (map, where, fold, etc.) are registered as `Value::CallbackBuiltin` and dispatched in `eval_callback_builtin()`.
- **Implicit lambda (`?`)**: The parser detects `?` placeholders and wraps the containing expression in `Fn { params: ["__q__"], body }`. Handled in `try_parse_atom`, `let` values, field inits, and trailing blocks.
- **WASM**: Feature-gated with `#[cfg(feature = "wasm")]`. The `input` builtin uses `input_data` field instead of filesystem when compiled for wasm32.
- **Indentation**: Braces (`{}`, `[]`) and pipelines are permissive about indentation inside them — `skip_whitespace_tokens()` absorbs Indent/Dedent.

## GitHub

Repo: https://github.com/Jandhi/slop
