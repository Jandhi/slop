# Lazy Evaluation for Sloplang

## Context

Sloplang is currently 100% eager — every pipeline step materializes a full `Vec<Value>`. This means `[1..1000000] | map ? * 2 | take 5` allocates a million elements just to use 5. Adding lazy evaluation enables efficient pipelines, infinite ranges, and short-circuit optimization.

## Design: LazySeq with Stored Operations

Instead of Rust trait-object iterators (which can't implement `Clone`, required by `Value`), use a cloneable data structure that records the operation chain:

```rust
#[derive(Debug, Clone)]
pub enum LazyOp {
    Map(Value),        // function to apply per element
    Where(Value),      // predicate function
    FlatMap(Value),    // function returning list, then flatten
    Take(usize),
    Skip(usize),
    Enumerate,
    Zip(Value),        // second sequence to pair with
}

// New Value variants:
Value::LazySeq {
    source: Box<Value>,    // List, Range, or another LazySeq
    ops: Vec<LazyOp>,
}

Value::Range {
    start: i64,
    end: Option<i64>,      // None = infinite (1..)
    inclusive: bool,        // true for ..=
}
```

When forced (materialized), the interpreter pulls items from the source one at a time through the op chain. `Take(n)` stops pulling after n results — this is the key optimization.

Nested LazySeqs are flattened on construction: `LazySeq { source: LazySeq { s, ops1 }, ops2 }` becomes `LazySeq { s, [...ops1, ...ops2] }`. This ensures the source is always a List or Range.

## Classification

| Category | Operations | Behavior |
|----------|-----------|----------|
| **Lazy transformers** | map, where, flat_map, take, skip, enumerate, zip | Return LazySeq, no work done |
| **Eager terminals** | sum, product, min, max, count, len, first, any, all, fold, order_by, reverse, distinct, group_by | Force the lazy chain, consume all elements |
| **Implicit force points** | print, indexing, slicing, binary ops, for loops, string interpolation, pattern matching | Force transparently when a concrete value is needed |

## Files to Modify

- **`src/value.rs`** — Add `LazyOp`, `Value::Range`, `Value::LazySeq`, `Value::lazy_seq()` constructor
- **`src/ast.rs`** — Add `Expr::Range { start, end, inclusive, span }`
- **`src/parser.rs`** — Parse `1..10`, `1..=10`, `1..` using existing `DotDot`/`DotDotEq` tokens
- **`src/interpreter.rs`** — Core changes: `force_list()` helper, lazy returns from eval_callback_builtin, force at all consumption points
- **`src/builtins.rs`** — Move take/skip/enumerate/zip to `__needs_interp__` pattern
- **`src/token.rs`** — No changes (DotDot/DotDotEq already exist)
- **`src/lexer.rs`** — No changes (already lexes `..` and `..=`)

## Implementation Phases

### Phase 1: Value::Range + range syntax

Add ranges as a value type. Eagerly convert to lists at force points. No lazy ops yet.

1. Add `Value::Range { start, end, inclusive }` to value.rs, update type_name/Display/PartialEq
2. Add `Expr::Range` to ast.rs
3. Parse `1..10`, `1..=10`, `1..` in parser.rs — new precedence level between comparison and additive
4. Eval `Expr::Range` in interpreter.rs
5. Add `force_list(&mut self, val: &Value) -> Result<Vec<Value>, SlopError>` helper — converts Range to Vec, errors on infinite ranges
6. Update for-loops to accept Range directly (iterate without materializing for bounded ranges)
7. Update force points: Print, IndexAccess, SliceAccess, binary ops

**Tests**: `1..5 | print` → `[1, 2, 3, 4]`. `1..=5 | print` → `[1, 2, 3, 4, 5]`. `for x in 1..4` works. All existing tests pass.

### Phase 2: Value::LazySeq + lazy transformers

The core lazy machinery.

1. Add `LazyOp` enum and `Value::LazySeq` to value.rs
2. Add `Value::lazy_seq(source, op)` constructor that flattens nested LazySeqs
3. Update eval_callback_builtin: map, where, flat_map return LazySeq instead of computing
4. Move take, skip, enumerate, zip from builtins.rs to `__needs_interp__` in eval_callback_builtin, return LazySeq
5. Implement `force_list` for LazySeq: pull items from source one at a time through op chain, short-circuit on Take
6. Update `call_function` for non-interp builtins: if a builtin errors and args contain LazySeq/Range, force args and retry. This makes all terminal builtins (sum, len, reverse, etc.) work transparently
7. Update eval_callback_builtin terminals (any, all, fold, order_by, group_by, find, bfs, flood_fill): force list arg if lazy
8. Update all force points to handle LazySeq alongside List and Range
9. Change `eval_binary_op` signature from `&self` to `&mut self` (needed for forcing, which may call user functions)

**Tests**: `[1,2,3] | map ? * 2 | take 2 | print` → `[2, 4]` (only maps 2 elements). `1..1000000 | take 5 | print` → `[1, 2, 3, 4, 5]`. All existing tests pass.

### Phase 3: Infinite ranges + streaming for-loops

1. Parse `1..` (DotDot with no right side) as infinite range (`end: None`)
2. `force_list` errors on infinite range/LazySeq without Take
3. For-loops iterate Range/LazySeq without full materialization — pull one item at a time
4. Force LazySeq at `Expr::Print` before formatting (Display for LazySeq shows `<lazy>` since it has no interpreter access)
5. Force at string interpolation sites

**Tests**: `1.. | take 5 | print` → `[1, 2, 3, 4, 5]`. Infinite range without take gives clear error. `for x in 1..` with break works.

### Phase 4: Edge cases and polish

1. Force lazy values in equality/comparison (eval_binary_op)
2. Verify nested lazy chains: `range | map f | where g | map h | take 5`
3. Clear error messages: "cannot materialize infinite range; use take to limit it"
4. Verify all 178+ existing tests still pass
5. Add stress test: `1..1000000 | map ? * 2 | where ? > 100 | take 3` runs fast

## Risks

- **`eval_binary_op` &self → &mut self**: Low risk, mechanical change. All callers already have &mut self.
- **Moving take/skip/enumerate/zip to __needs_interp__**: Medium risk. Must replicate exact eager behavior for List inputs.
- **Infinite range error paths**: Must ensure every force point handles gracefully.

## Verification

1. `cargo test` — all existing 178+ tests pass
2. New tests for ranges, lazy pipelines, infinite ranges
3. Performance check: `1..1000000 | map ? * 2 | take 5` should be instant
4. Manual smoke test with puzzle files
