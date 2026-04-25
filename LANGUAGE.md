# Sloplang Language Reference

Sloplang is a dynamically-typed, expression-oriented scripting language designed for solving algorithmic puzzles (e.g. Advent of Code). It features clean syntax, first-class functions, pipeline operators, and built-in support for grids and graph algorithms.

## Table of Contents

- [Basics](#basics)
- [Data Types](#data-types)
- [Variables](#variables)
- [Operators](#operators)
- [Control Flow](#control-flow)
- [Functions & Lambdas](#functions--lambdas)
- [Pipeline Operator](#pipeline-operator)
- [Structs & Enums](#structs--enums)
- [Grids](#grids)
- [Mutation](#mutation)
- [Standard Library](#standard-library)

---

## Basics

### Comments

```
-- This is a line comment

--- This is a
block comment ---
```

### Indentation

Sloplang uses **tab-based indentation** to delimit blocks. 4 spaces are automatically converted to tabs. Blank lines do not affect indentation.

### Expressions

Everything is an expression. The last expression in a block is its return value. This includes `let`, `for`, `if`, `match`, and `loop`.

---

## Data Types

| Type | Examples | Notes |
|--------|--------------------------------|-------|
| Int | `42`, `-5`, `0` | 64-bit signed integer |
| Float | `3.14`, `-2.5` | 64-bit floating point |
| String | `"hello"`, `""` | Supports interpolation and escapes |
| Bool | `true`, `false` | |
| Nil | | Implicit from blocks without a value |
| List | `[1, 2, 3]`, `[]` | Ordered, heterogeneous |
| Object | `{ x: 10, y: 20 }`, `{:}` | Key-value pairs |
| Set | `{1, 2, 3}`, `{}` | Only Int, String, Bool elements |
| Struct | `Point { x: 1, y: 2 }` | Named record type |
| Enum | `Color::Red` | Tagged union |
| Grid | `grid "ab\ncd" ...` | 2D grid of mapped values |

### Strings

**Interpolation** -- embed expressions inside `{...}`:

```
let name = "world"
print "hello {name}"       -- hello world
print "sum is {1 + 2}"     -- sum is 3
```

**Escape sequences**: `\n` `\t` `\\` `\"` `\{` `\}`

**Multiline strings** -- triple-quoted, strips leading/trailing newlines:

```
let text = """
first line
second line
"""
```

### Strings as Lists

Strings work everywhere lists do. Functions that operate on lists automatically treat strings as lists of characters:

```
"hello" | reverse              -- "olleh"
"hello" | first                -- "h"
"abracadabra" | distinct       -- "abrcd"
"hello" | where ? != "l"       -- "heo"
"dcba" | order_by ?            -- "abcd"
"hello" | contains "ell"       -- true (substring check)
"hello" | map ?                -- ["h", "e", "l", "l", "o"]
"hello" | take 3               -- "hel"
"hello" | skip 2               -- "llo"
```

Functions that preserve structure (`reverse`, `distinct`, `where`, `order_by`, `take`, `skip`) return strings. Functions that transform (`map`, `flat_map`, `enumerate`, `zip`) return lists.

### Truthiness

- **Truthy**: non-zero Int, all Float, all String, `true`, non-empty collections
- **Falsy**: `false`, `nil`, `0`

---

## Variables

```
let x = 10              -- immutable binding
let mut y = 20           -- mutable binding
y = 30                   -- reassignment (mutable only)
```

`let` returns the assigned value:

```
print let x = 42         -- 42
```

### Destructuring

```
let [a, b, c] = [1, 2, 3]
let { x, y } = { x: 10, y: 20 }
```

---

## Operators

### Arithmetic

| Operator | Description | Types |
|----------|-------------|-------|
| `+` | Add / concatenate | Int, Float, String, List |
| `-` | Subtract | Int, Float |
| `*` | Multiply / cartesian product / repeat | Int, Float, List |
| `/` | Divide (integer for Int) | Int, Float |
| `%` | Modulo | Int |

### Cartesian Product & Repeat

```
[1, 2] * [3, 4]    -- [[1, 3], [1, 4], [2, 3], [2, 4]]
[1, 2] * 3          -- [1, 2, 1, 2, 1, 2]
```

### Comparison

| Operator | Description |
|----------|-------------|
| `==` | Equal |
| `!=` | Not equal |
| `<` | Less than |
| `>` | Greater than |
| `<=` | Less than or equal |
| `>=` | Greater than or equal |

### Logical

| Operator | Description |
|----------|-------------|
| `&&` | Logical AND (short-circuit) |
| `\|\|` | Logical OR (short-circuit) |
| `!` | Logical NOT (unary) |

### Set/List Operations

| Operator | Description |
|----------|-------------|
| `+` | Union (sets), concatenation (lists) |
| `*` | Cartesian product (lists) |
| `&` | Intersection |
| `^` | Symmetric difference (XOR) |

### Unary

| Operator | Description |
|----------|-------------|
| `-` | Negation (Int, Float) |
| `!` | Logical NOT (Bool) |

### Precedence (high to low)

1. `*`, `/`, `%`
2. `+`, `-`
3. `&`
4. `^`
5. `<`, `>`, `<=`, `>=`
6. `==`, `!=`
7. `&&`
8. `||`

---

## Control Flow

### If / Else

```
if x > 0
	"positive"
else if x < 0
	"negative"
else
	"zero"
```

If is an expression and returns the value of the executed branch. The else branch is optional (returns `nil` if omitted).

### For Loop

```
for item in [1, 2, 3]
	print item
```

Supports destructuring:

```
for [key, value] in [["a", 1], ["b", 2]]
	print "{key}: {value}"
```

Returns the value of the last iteration (or the `break` value). Use `break` to exit early.

### Loop (Infinite)

```
let mut i = 0
loop
	if i >= 10
		break i
	i = i + 1
```

`break` exits the loop and can carry a return value (defaults to `nil`).

### Match

```
match value
	0 => "zero"
	1 => "one"
	_ => "other"
```

Supports enum variant destructuring:

```
match result
	Result::Ok { value } => value
	Result::Err { message } => print message
```

Identifiers in patterns bind the matched value. Use `_` as a wildcard.

---

## Functions & Lambdas

### Arrow Syntax

```
let double = x -> x * 2
let add = (a, b) -> a + b
```

Block body:

```
let process = x ->
	let y = x * 2
	y + 1
```

Currying via nested arrows:

```
let add = x -> y -> x + y
add 1 2    -- 3
```

### Implicit Lambda (`?`)

The `?` placeholder creates an anonymous function inline. It works in pipelines, `let` values, object/struct field values, and trailing blocks:

```
[1, 2, 3] | map ? * 2         -- [2, 4, 6]
[1, 2, 3] | where ? > 1       -- [2, 3]
```

Multiple `?` in the same expression refer to the same parameter:

```
[2, 3, 4] | map ? * ?          -- [4, 9, 16]
```

Unary operators work with `?`:

```
[3, 1, 2] | order_by -?        -- [3, 2, 1] (descending)
[true, false] | where !?       -- [false]
```

In object fields (useful for config maps):

```
flood_fill({ grid: g, start: [0, 0], walkable: ? == 1 })
```

In index expressions:

```
let scores = { a: 10, b: 30 }
keys(scores) | order_by scores[?]
```

### Calling Functions

```
double(5)           -- parenthesized call
double 5            -- paren-free (single arg)
add 1 2             -- paren-free (multiple args)
add(1, 2)           -- parenthesized (multiple args)
```

Paren-free calls correctly handle dot access and indexing on arguments:

```
print m.x            -- prints field x of m
print list[0]        -- prints first element
```

---

## Pipeline Operator

The `|` operator passes the left-hand value as the first argument to the right-hand function:

```
[3, 1, 2] | reverse | first    -- 2

"hello world" | words | len    -- 2

[1, 2, 3, 4, 5]
	| where ? > 2
	| map ? * ?
	| sum                       -- 50
```

### Trailing Block Arguments

Functions that take a callback can receive it as an indented block:

```
[1, 2, 3] | map
	? * 2
| print                         -- [2, 4, 6]

logs | lines | map
	split(?, "|")
| where ?[1] == "ERROR"
| count
```

This is especially useful for complex callbacks that don't fit on one line.

---

## Structs & Enums

### Structs

```
struct Point { x, y }

let p = Point { x: 10, y: 20 }
print p.x        -- 10
print p.y        -- 20
```

### Enums

Bare variants:

```
enum Color { Red, Green, Blue }
let c = Color::Red
```

Data-carrying variants:

```
enum Result { Ok { value }, Err { message } }
let ok = Result::Ok { value: 42 }
```

Match on enum variants:

```
match ok
	Result::Ok { value } => print value
	Result::Err { message } => print message
```

---

## Grids

Create a 2D grid by mapping characters to values:

```
let g = grid "ab\ncd"
	"a" => 1
	"b" => 2
	"c" => 3
	"d" => 4
```

Use `_` as a wildcard pattern for unmapped characters.

### Accessing

```
g[0, 0]      -- value at row 0, col 0
g[0]          -- row 0 as a list
```

### Indexing

- **Positive indices**: `0` is first element
- **Negative indices**: `-1` is last, `-2` is second-to-last, etc.
- Works on lists and strings

### Slicing

Python-style slicing on lists and strings:

```
let xs = [1, 2, 3, 4, 5]
xs[1:3]       -- [2, 3]
xs[:2]        -- [1, 2]
xs[3:]        -- [4, 5]
xs[-2:]       -- [4, 5]
```

---

## Mutation

Variables declared with `let mut` support field and index assignment:

### Field Assignment

```
let mut m = { x: 1, y: 2 }
m.x = 10
print m       -- {x: 10, y: 2}
```

Works on objects and structs. Structs only allow assignment to existing fields.

### Index Assignment

```
let mut xs = [1, 2, 3]
xs[0] = 10
print xs      -- [10, 2, 3]
```

---

## Standard Library

### Parsing & Strings

| Function | Signature | Description |
|----------|-----------|-------------|
| `lines` | `String -> List[String]` | Split string by newlines |
| `words` | `String -> List[String]` | Split string by whitespace |
| `chars` | `String -> List[String]` | Split string into characters |
| `ints` | `String -> List[Int]` | Extract all integers (incl. negative) from string |
| `split` | `(String, String) -> List[String]` | Split string by separator |
| `trim` | `String -> String` | Remove leading/trailing whitespace |
| `int` | `value -> Int` | Parse/convert to integer (accepts String, Float, Int) |
| `float` | `value -> Float` | Parse/convert to float (accepts String, Int, Float) |

### Higher-Order Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `map` | `(List\|String, fn) -> List` | Apply function to each element |
| `where` | `(List\|String, fn) -> List\|String` | Filter elements by predicate |
| `flat_map` | `(List\|String, fn) -> List` | Map then flatten one level |
| `find` | `(List\|String, fn) -> value\|Nil` | First element matching predicate (nil if none) |
| `any` | `(List\|String, fn) -> Bool` | True if any element matches predicate |
| `all` | `(List\|String, fn) -> Bool` | True if all elements match predicate |
| `fold` | `(List\|String, init, fn) -> value` | Reduce with accumulator: `fn(acc, item)` |
| `order_by` | `(List\|String, fn) -> List\|String` | Sort by key function |
| `min_by` | `(List\|String, fn) -> value` | Element with minimum key value |
| `max_by` | `(List\|String, fn) -> value` | Element with maximum key value |
| `group_by` | `(List\|String, fn) -> List[List]` | Group by key: `[[key, [items]], ...]` |

### Aggregation

| Function | Signature | Description |
|----------|-----------|-------------|
| `sum` | `List -> Int\|Float` | Sum all elements |
| `product` | `List -> Int` | Multiply all elements |
| `min` | `List\|String -> value` | Minimum element |
| `max` | `List\|String -> value` | Maximum element |
| `count` | `List -> Int` | Number of elements (alias for `len`) |
| `len` | `collection -> Int` | Length of List, String, Object, Set, or Struct |
| `first` | `List\|String -> value` | First element |

### List Manipulation

| Function | Signature | Description |
|----------|-----------|-------------|
| `at` | `(List\|String, Int) -> value` | Element at index (supports negative indices) |
| `reverse` | `List\|String -> List\|String` | Reverse element order |
| `distinct` | `List\|String -> List\|String` | Remove duplicates (preserves order) |
| `skip` | `(List\|String, Int) -> List\|String` | Skip first n elements |
| `take` | `(List\|String, Int) -> List\|String` | Take first n elements |
| `zip` | `(List\|String, List\|String) -> List[List]` | Pair elements: `[[a1, b1], [a2, b2], ...]` |
| `enumerate` | `List\|String -> List[List]` | Add indices: `[[0, item], [1, item], ...]` |
| `contains` | `(List\|Set\|String, value) -> Bool` | Check membership or substring |
| `push` | `(List\|String, value) -> List\|String` | Append element (returns new collection) |

### Set Operations

| Function | Signature | Description |
|----------|-----------|-------------|
| `add` | `(Set, value) -> Set` | Add element to set (returns new set) |
| `remove` | `(Set\|Struct, value) -> Set\|Struct` | Remove element from set or field from struct |

### Object & Struct Inspection

| Function | Signature | Description |
|----------|-----------|-------------|
| `keys` | `Object\|Struct -> List[String]` | List of key/field names |
| `values` | `Object\|Struct -> List` | List of values |

### Math

| Function | Signature | Description |
|----------|-----------|-------------|
| `abs` | `number -> number` | Absolute value (Int or Float) |
| `gcd` | `(Int, Int) -> Int` | Greatest common divisor |
| `lcm` | `(Int, Int) -> Int` | Least common multiple |
| `even` | `Int -> Bool` | True if even |
| `odd` | `Int -> Bool` | True if odd |

### Grid Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `width` | `Grid -> Int` | Grid width (columns) |
| `height` | `Grid -> Int` | Grid height (rows) |
| `neighbors4` | `(Int, Int) -> List[List]` | 4-directional neighbors (up, down, left, right) |
| `neighbors8` | `(Int, Int) -> List[List]` | 8-directional neighbors (all surrounding cells) |

### Graph Algorithms

#### `bfs`

Breadth-first search. Takes a config object with:

- `start` -- starting node
- `goal` -- target value or predicate function
- `neighbors` -- function returning neighbors of a node

```
bfs({ start: 0, goal: 10, neighbors: x -> [x + 1, x + 2] })
```

Returns the path from start to goal as a list.

#### `flood_fill`

Flood fill on a grid. Takes a config object with:

- `grid` -- the grid to fill
- `start` -- `[row, col]` starting position
- `walkable` -- predicate function for traversable cells

```
flood_fill({ grid: g, start: [0, 0], walkable: ? != "#" })
```

Returns a list of `[row, col]` positions reached.

### I/O

| Function | Signature | Description |
|----------|-----------|-------------|
| `print` | `value -> Nil` | Print value to stdout |
| `input` | `String -> String` | Read file contents from path |
| `part` | `(Int, value) -> Nil` | Print formatted: `Part N: value` |

`part` supports trailing block syntax:

```
part 1
	[1, 2, 3] | sum
part 2
	[1, 2, 3] | product
-- Part 1: 6
-- Part 2: 6
```
