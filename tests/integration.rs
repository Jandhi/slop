use sloplang::interpreter::Interpreter;
use sloplang::lexer::Lexer;
use sloplang::parser::Parser;

/// Run a sloplang program and return captured output lines.
fn run(source: &str) -> Vec<String> {
    let mut lexer = Lexer::new(source);
    let tokens = lexer.tokenize().expect("lexer failed");
    let mut parser = Parser::new(tokens);
    let exprs = parser.parse().expect("parser failed");
    let mut interp = Interpreter::new();
    interp.run(&exprs).expect("runtime failed");
    interp.output().to_vec()
}

/// Run a sloplang program and expect an error.
fn run_err(source: &str) -> String {
    let mut lexer = Lexer::new(source);
    let tokens = match lexer.tokenize() {
        Ok(t) => t,
        Err(e) => return format!("{}", e),
    };
    let mut parser = Parser::new(tokens);
    let exprs = match parser.parse() {
        Ok(e) => e,
        Err(e) => return format!("{}", e),
    };
    let mut interp = Interpreter::new();
    match interp.run(&exprs) {
        Ok(_) => panic!("expected error, but program succeeded"),
        Err(e) => format!("{}", e),
    }
}

/// Run a .slop fixture file.
fn run_fixture(name: &str) -> Vec<String> {
    let path = format!("tests/fixtures/{}", name);
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read {}: {}", path, e));
    run(&source)
}

// ============================================================
// Phase 1: Literals and print
// ============================================================

#[test] fn phase1_print_integer() { assert_eq!(run("print(42)"), vec!["42"]); }
#[test] fn phase1_print_negative_looking_int() { }
#[test] fn phase1_print_string() { assert_eq!(run("print(\"hello\")"), vec!["hello"]); }
#[test] fn phase1_print_string_with_escapes() { assert_eq!(run("print(\"a\\nb\")"), vec!["a\nb"]); }
#[test] fn phase1_print_booleans() { assert_eq!(run("print(true)"), vec!["true"]); assert_eq!(run("print(false)"), vec!["false"]); }
#[test] fn phase1_print_float() { assert_eq!(run("print(3.14)"), vec!["3.14"]); }
#[test] fn phase1_multiple_prints() { assert_eq!(run("print(1)\nprint(2)\nprint(3)"), vec!["1", "2", "3"]); }
#[test] fn phase1_comments_ignored() { assert_eq!(run("-- comment\nprint(42)\n-- another"), vec!["42"]); }
#[test] fn phase1_fixture_basics() { assert_eq!(run_fixture("phase1_basics.slop"), vec!["42", "hello sloplang", "true", "false", "3.14"]); }
#[test] fn phase1_empty_program() { assert_eq!(run(""), Vec::<String>::new()); }
#[test] fn phase1_only_comments() { assert_eq!(run("-- nothing here"), Vec::<String>::new()); }
#[test] fn phase1_lex_error_bad_char() { let err = run_err("@"); assert!(err.contains("unexpected character"), "got: {}", err); }
#[test] fn phase1_lex_error_unterminated_string() { let err = run_err("print(\"hello)"); assert!(err.contains("unterminated string"), "got: {}", err); }

// ============================================================
// Phase 2: Arithmetic, variables, blocks
// ============================================================

#[test] fn phase2_addition() { assert_eq!(run("print(1 + 2)"), vec!["3"]); }
#[test] fn phase2_subtraction() { assert_eq!(run("print(10 - 3)"), vec!["7"]); }
#[test] fn phase2_multiplication() { assert_eq!(run("print(4 * 5)"), vec!["20"]); }
#[test] fn phase2_division() { assert_eq!(run("print(10 / 3)"), vec!["3"]); }
#[test] fn phase2_modulo() { assert_eq!(run("print(10 % 3)"), vec!["1"]); }
#[test] fn phase2_operator_precedence() { assert_eq!(run("print(2 + 3 * 4)"), vec!["14"]); }
#[test] fn phase2_parenthesized_expr() { assert_eq!(run("print((2 + 3) * 4)"), vec!["20"]); }
#[test] fn phase2_unary_minus() { assert_eq!(run("print(-5)"), vec!["-5"]); assert_eq!(run("print(-(3 + 2))"), vec!["-5"]); }
#[test] fn phase2_unary_not() { assert_eq!(run("print(!true)"), vec!["false"]); assert_eq!(run("print(!false)"), vec!["true"]); }

#[test]
fn phase2_comparison_operators() {
    assert_eq!(run("print(1 < 2)"), vec!["true"]);
    assert_eq!(run("print(2 > 1)"), vec!["true"]);
    assert_eq!(run("print(1 <= 1)"), vec!["true"]);
    assert_eq!(run("print(1 >= 2)"), vec!["false"]);
    assert_eq!(run("print(1 == 1)"), vec!["true"]);
    assert_eq!(run("print(1 != 2)"), vec!["true"]);
}

#[test] fn phase2_logical_operators() { assert_eq!(run("print(true and false)"), vec!["false"]); assert_eq!(run("print(true or false)"), vec!["true"]); }
#[test] fn phase2_string_concatenation() { assert_eq!(run("print(\"hello\" + \" \" + \"world\")"), vec!["hello world"]); }
#[test] fn phase2_float_arithmetic() { assert_eq!(run("print(1.5 + 2.5)"), vec!["4"]); assert_eq!(run("print(1 + 0.5)"), vec!["1.5"]); }
#[test] fn phase2_let_binding() { assert_eq!(run("let x = 42\nprint(x)"), vec!["42"]); }
#[test] fn phase2_let_with_expression() { assert_eq!(run("let x = 10\nlet y = 3\nprint(x + y * 2)"), vec!["16"]); }
#[test] fn phase2_let_mut_assignment() { assert_eq!(run("let mut x = 0\nx = x + 1\nx = x + 1\nprint(x)"), vec!["2"]); }
#[test] fn phase2_immutable_assignment_error() { let err = run_err("let x = 5\nx = 10"); assert!(err.contains("immutable") || err.contains("cannot assign"), "got: {}", err); }
#[test] fn phase2_undefined_variable_error() { let err = run_err("print(x)"); assert!(err.contains("undefined"), "got: {}", err); }

#[test]
fn phase2_block_returns_last_expr() {
    assert_eq!(run("let r =\n\tlet a = 5\n\tlet b = 10\n\ta + b\nprint(r)"), vec!["15"]);
}

#[test]
fn phase2_block_scoping() {
    // Variable defined in a block should not leak
    let err = run_err("let r =\n\tlet x = 5\n\tx\nprint(x)");
    assert!(err.contains("undefined"), "got: {}", err);
}

#[test]
fn phase2_nested_blocks() {
    assert_eq!(run("let r =\n\tlet a =\n\t\t1 + 2\n\ta * 10\nprint(r)"), vec!["30"]);
}

#[test] fn phase2_fixture_arithmetic() { assert_eq!(run_fixture("phase2_arithmetic.slop"), vec!["16", "7", "3", "1", "-5", "false"]); }
#[test] fn phase2_fixture_blocks() { assert_eq!(run_fixture("phase2_blocks.slop"), vec!["15", "2"]); }

// ============================================================
// Phase 3: Control flow, functions, pipelines
// ============================================================

#[test]
fn phase3_if_else_expression() {
    assert_eq!(run("let r = if true\n\t1\nelse\n\t2\nr | print"), vec!["1"]);
    assert_eq!(run("let r = if false\n\t1\nelse\n\t2\nr | print"), vec!["2"]);
}

#[test]
fn phase3_if_no_else() {
    assert_eq!(run("let r = if false\n\t1\nr | print"), vec!["nil"]);
}

#[test]
fn phase3_if_with_let() {
    assert_eq!(
        run("let x = 5\nlet label = if x > 0\n\t\"positive\"\nelse\n\t\"negative\"\nprint(label)"),
        vec!["positive"],
    );
}

#[test] fn phase3_list_literal() { assert_eq!(run("print([1, 2, 3])"), vec!["[1, 2, 3]"]); }
#[test] fn phase3_empty_list() { assert_eq!(run("print([])"), vec!["[]"]); }

#[test]
fn phase3_for_loop() {
    assert_eq!(run("for n in [10, 20, 30]\n\tprint(n)"), vec!["10", "20", "30"]);
}

#[test]
fn phase3_for_loop_no_return_value() {
    assert_eq!(run("for n in [1, 2]\n\tprint(n)"), vec!["1", "2"]);
}

#[test]
fn phase3_loop_break() {
    assert_eq!(run("let mut i = 0\nlet r = loop\n\ti = i + 1\n\tif i == 5\n\t\tbreak i\nr | print"), vec!["5"]);
}

#[test]
fn phase3_loop_break_value() {
    assert_eq!(run("let r = loop\n\tbreak 42\nr | print"), vec!["42"]);
}

#[test]
fn phase3_arrow_lambda_single_param() {
    assert_eq!(run("let double = x -> x * 2\nprint (double 7)"), vec!["14"]);
}

#[test]
fn phase3_arrow_lambda_multi_param() {
    assert_eq!(run("let add = (a, b) -> a + b\nprint(add(3, 4))"), vec!["7"]);
}

#[test]
fn phase3_arrow_lambda_block_body() {
    assert_eq!(run("let f = x ->\n\tlet y = x * 2\n\ty + 1\nprint (f 5)"), vec!["11"]);
}

#[test]
fn phase3_arrow_closure() {
    assert_eq!(run("let multiplier = factor -> x -> x * factor\nlet triple = multiplier 3\nprint (triple 5)"), vec!["15"]);
}

#[test]
fn phase3_paren_free_call_one_arg() {
    assert_eq!(run("let double = x -> x * 2\nprint (double 5)"), vec!["10"]);
}

#[test]
fn phase3_paren_free_call_two_args() {
    assert_eq!(run("let add = (a, b) -> a + b\nprint (add 3 4)"), vec!["7"]);
}

#[test]
fn phase3_paren_free_print() {
    assert_eq!(run("print \"hello\""), vec!["hello"]);
    assert_eq!(run("print 42"), vec!["42"]);
}

#[test] fn phase3_pipeline_basic() { assert_eq!(run("let double = x -> x * 2\nprint (5 | double)"), vec!["10"]); }
#[test] fn phase3_pipeline_chain() { assert_eq!(run("let double = x -> x * 2\nlet inc = x -> x + 1\nprint (5 | double | inc)"), vec!["11"]); }
#[test] fn phase3_pipeline_with_args() { assert_eq!(run("let add = (a, b) -> a + b\nprint (5 | add 3)"), vec!["8"]); }
#[test] fn phase3_pipe_to_print() { assert_eq!(run("let double = x -> x * 2\ndouble 7 | print"), vec!["14"]); }
#[test] fn phase3_pipe_chain_to_print() { assert_eq!(run("let double = x -> x * 2\n5 | double | print"), vec!["10"]); }

#[test]
fn phase3_pipeline_with_arrow_lambda() {
    assert_eq!(
        run("let nums = [1, 2, 3]\nlet double = x -> x * 2\nfor n in nums\n\tprint (n | double)"),
        vec!["2", "4", "6"],
    );
}

#[test] fn phase3_break_complex_value() {
    // break with a list — previously this silently returned nil
    assert_eq!(run("let r = loop\n\tbreak [1, 2, 3]\nr | print"), vec!["[1, 2, 3]"]);
}

#[test]
fn phase3_break_map_value() {
    assert_eq!(run("let r = loop\n\tbreak { x: 1, y: 2 }\nr.x | print"), vec!["1"]);
}

#[test]
fn phase3_fixture_control_flow() { assert_eq!(run_fixture("phase3_control_flow.slop"), vec!["positive", "14", "10", "1", "2", "3", "4", "5", "15"]); }
#[test] fn phase3_fixture_demo_arrows() { assert_eq!(run_fixture("demo_arrows.slop"), vec!["10", "7", "positive", "negative", "30", "hello sloplang", "42", "11", "15"]); }

// ============================================================
// Phase 4: Maps, structs, enums, match
// ============================================================

#[test] fn phase4_anonymous_map() { assert_eq!(run("let p = { x: 3, y: 4 }\np.x | print"), vec!["3"]); }
#[test] fn phase4_nested_map() { assert_eq!(run("let r = { pos: { x: 1, y: 2 } }\nr.pos.y | print"), vec!["2"]); }
#[test] fn phase4_map_in_expression() { assert_eq!(run("let p = { x: 3, y: 4 }\np.x + p.y | print"), vec!["7"]); }
#[test] fn phase4_empty_map() { assert_eq!(run("let m = {:}\nm | print"), vec!["{}"]); }
#[test] fn phase4_struct_declaration() { assert_eq!(run("struct Point { x, y }\nlet p = Point { x: 10, y: 20 }\np.x | print"), vec!["10"]); }
#[test] fn phase4_struct_is_map_with_tag() { assert_eq!(run("struct Point { x, y }\nlet p = Point { x: 1, y: 2 }\nlet m = { x: 1, y: 2 }\np.x == m.x | print"), vec!["true"]); }

#[test]
fn phase4_enum_bare_variant() {
    assert_eq!(
        run("enum Color { Red, Green, Blue }\nlet c = Color::Red\nmatch c\n\tColor::Red => \"red\"\n\tColor::Green => \"green\"\n\tColor::Blue => \"blue\"\n| print"),
        vec!["red"],
    );
}

#[test]
fn phase4_enum_data_variant() {
    assert_eq!(
        run("enum Shape { Circle { r }, Rect { w, h } }\nlet s = Shape::Circle { r: 5 }\nmatch s\n\tShape::Circle { r } => r * r\n\tShape::Rect { w, h } => w * h\n| print"),
        vec!["25"],
    );
}

#[test] fn phase4_match_wildcard() { assert_eq!(run("let x = 42\nmatch x\n\t0 => \"zero\"\n\t_ => \"other\"\n| print"), vec!["other"]); }
#[test] fn phase4_match_literal_int() { assert_eq!(run("let x = 1\nmatch x\n\t1 => \"one\"\n\t2 => \"two\"\n\t_ => \"other\"\n| print"), vec!["one"]); }
#[test] fn phase4_match_literal_string() { assert_eq!(run("let d = \"up\"\nmatch d\n\t\"up\" => 1\n\t\"down\" => -1\n\t_ => 0\n| print"), vec!["1"]); }
#[test] fn phase4_set_literal() { assert_eq!(run("let s = {1, 2, 3, 2, 1}\ns | print"), vec!["{1, 2, 3}"]); }
#[test] fn phase4_empty_set() { assert_eq!(run("let s = {}\ns | print"), vec!["{}"]); }
#[test] fn phase4_list_index() { assert_eq!(run("let nums = [10, 20, 30]\nnums[1] | print"), vec!["20"]); }
#[test] fn phase4_list_index_expression() { assert_eq!(run("let nums = [10, 20, 30]\nlet i = 2\nnums[i] | print"), vec!["30"]); }
#[test] fn phase4_fixture() { assert_eq!(run_fixture("phase4_structs_enums.slop"), vec!["7", "1", "10", "up", "8", "{1, 2, 3}", "20"]); }
#[test] fn phase4_list_concat() { assert_eq!(run("[1, 2] + [3, 4] | print"), vec!["[1, 2, 3, 4]"]); }
#[test] fn phase4_set_union() { assert_eq!(run("{1, 2} + {2, 3} | print"), vec!["{1, 2, 3}"]); }
#[test] fn phase4_set_intersection() { assert_eq!(run("{1, 2, 3} & {2, 3, 4} | print"), vec!["{2, 3}"]); }
#[test] fn phase4_set_xor() { assert_eq!(run("{1, 2, 3} ^ {2, 3, 4} | print"), vec!["{1, 4}"]); }
#[test] fn phase4_list_cartesian() { assert_eq!(run("[1, 2] * [3, 4] | print"), vec!["[[1, 3], [1, 4], [2, 3], [2, 4]]"]); }
#[test] fn phase4_list_cartesian_single() { assert_eq!(run("[1] * [2] | print"), vec!["[[1, 2]]"]); }
#[test] fn phase4_list_repeat() { assert_eq!(run("[1, 2] * 3 | print"), vec!["[1, 2, 1, 2, 1, 2]"]); }
#[test] fn phase4_list_repeat_single() { assert_eq!(run("[0] * 5 | print"), vec!["[0, 0, 0, 0, 0]"]); }
#[test] fn phase4_list_intersection() { assert_eq!(run("[1, 2, 3] & [2, 3, 4] | print"), vec!["{2, 3}"]); }
#[test] fn phase4_list_xor() { assert_eq!(run("[1, 2, 3] ^ [2, 3, 4] | print"), vec!["{1, 4}"]); }

// ============================================================
// Phase 5: Built-in functions
// ============================================================

#[test] fn phase5_lines() { assert_eq!(run("\"a\\nb\\nc\" | lines | print"), vec!["[a, b, c]"]); }
#[test] fn phase5_words() { assert_eq!(run("\"hello world foo\" | words | print"), vec!["[hello, world, foo]"]); }
#[test] fn phase5_chars() { assert_eq!(run("\"abc\" | chars | print"), vec!["[a, b, c]"]); }
#[test] fn phase5_ints() { assert_eq!(run("\"got 3 apples and -2 oranges\" | ints | print"), vec!["[3, -2]"]); }
#[test] fn phase5_split() { assert_eq!(run("\"a,b,c\" | split \",\" | print"), vec!["[a, b, c]"]); }
#[test] fn phase5_trim() { assert_eq!(run("\"  hello  \" | trim | print"), vec!["hello"]); }
#[test] fn phase5_len() { assert_eq!(run("[1, 2, 3] | len | print"), vec!["3"]); assert_eq!(run("\"hello\" | len | print"), vec!["5"]); }
#[test] fn phase5_map() { assert_eq!(run("[1, 2, 3] | map x -> x * 2 | print"), vec!["[2, 4, 6]"]); }
#[test] fn phase5_where() { assert_eq!(run("[1, 2, 3, 4, 5] | where x -> x > 2 | print"), vec!["[3, 4, 5]"]); }
#[test] fn phase5_flat_map() { assert_eq!(run("[1, 2, 3] | flat_map x -> [x, x * 10] | print"), vec!["[1, 10, 2, 20, 3, 30]"]); }
#[test] fn phase5_find() { assert_eq!(run("[1, 2, 3, 4] | find ? > 2 | print"), vec!["3"]); }
#[test] fn phase5_find_none() { assert_eq!(run("[1, 2, 3] | find ? > 10 | print"), vec!["nil"]); }
#[test] fn phase5_zip() { assert_eq!(run("[1, 2, 3] | zip [4, 5, 6] | print"), vec!["[[1, 4], [2, 5], [3, 6]]"]); }
#[test] fn phase5_enumerate() { assert_eq!(run("[10, 20, 30] | enumerate | print"), vec!["[[0, 10], [1, 20], [2, 30]]"]); }
#[test] fn phase5_sum() { assert_eq!(run("[1, 2, 3, 4, 5] | sum | print"), vec!["15"]); }
#[test] fn phase5_product() { assert_eq!(run("[1, 2, 3, 4] | product | print"), vec!["24"]); }
#[test] fn phase5_min_max() { assert_eq!(run("[3, 1, 4, 1, 5] | min | print"), vec!["1"]); assert_eq!(run("[3, 1, 4, 1, 5] | max | print"), vec!["5"]); }
#[test] fn phase5_count() { assert_eq!(run("[1, 2, 3] | count | print"), vec!["3"]); }
#[test] fn phase5_first() { assert_eq!(run("[10, 20, 30] | first | print"), vec!["10"]); }
#[test] fn phase5_any_all() { assert_eq!(run("[1, 2, 3] | any x -> x > 2 | print"), vec!["true"]); assert_eq!(run("[1, 2, 3] | all x -> x > 0 | print"), vec!["true"]); assert_eq!(run("[1, 2, 3] | all x -> x > 2 | print"), vec!["false"]); }
#[test] fn phase5_fold() { assert_eq!(run("[1, 2, 3, 4, 5] | fold 0 (acc, x) -> acc + x | print"), vec!["15"]); }
#[test] fn phase5_order_by() { assert_eq!(run("[3, 1, 4, 1, 5] | order_by x -> x | print"), vec!["[1, 1, 3, 4, 5]"]); }
#[test] fn phase5_reverse() { assert_eq!(run("[1, 2, 3] | reverse | print"), vec!["[3, 2, 1]"]); }
#[test] fn phase5_distinct() { assert_eq!(run("[1, 2, 2, 3, 3, 3] | distinct | print"), vec!["[1, 2, 3]"]); }
#[test] fn phase5_skip_take() { assert_eq!(run("[1, 2, 3, 4, 5] | skip 2 | print"), vec!["[3, 4, 5]"]); assert_eq!(run("[1, 2, 3, 4, 5] | take 3 | print"), vec!["[1, 2, 3]"]); }
#[test] fn phase5_abs() { assert_eq!(run("abs (-5) | print"), vec!["5"]); assert_eq!(run("abs 3 | print"), vec!["3"]); }
#[test] fn phase5_gcd() { assert_eq!(run("gcd 12 8 | print"), vec!["4"]); }
#[test] fn phase5_lcm() { assert_eq!(run("lcm 4 6 | print"), vec!["12"]); }
#[test] fn phase5_contains() { assert_eq!(run("[1, 2, 3] | contains 2 | print"), vec!["true"]); assert_eq!(run("[1, 2, 3] | contains 5 | print"), vec!["false"]); }
#[test] fn phase5_push() { assert_eq!(run("[1, 2] | push 3 | print"), vec!["[1, 2, 3]"]); }

// ============================================================
// Trailing block args + part builtin
// ============================================================

#[test]
fn trailing_block_as_arg() {
    // func arg1\n\tblock → func(arg1, block_result)
    assert_eq!(
        run("let f = (a, b) -> a + b\nf 10\n\t32"),
        Vec::<String>::new(),
    );
}

#[test]
fn trailing_block_print() {
    // print\n\tblock already works, just verify it stays good
    assert_eq!(run("print\n\t3 + 2"), vec!["5"]);
}

#[test]
fn trailing_block_part_1() {
    assert_eq!(run("part 1\n\t3 + 2"), vec!["Part 1: 5"]);
}

#[test]
fn trailing_block_part_2() {
    assert_eq!(run("part 2\n\t[1, 2, 3] | sum"), vec!["Part 2: 6"]);
}

#[test]
fn trailing_block_custom_func() {
    assert_eq!(
        run("let describe = (label, val) -> label + \": \" + val\ndescribe \"answer\"\n\t\"42\"\n| print"),
        vec!["answer: 42"],
    );
}

#[test]
fn trailing_block_no_conflict_with_arrow() {
    // Arrow body block should NOT be treated as trailing arg
    assert_eq!(
        run("let add3 = x ->\n\tx + 3\nadd3 7 | print"),
        vec!["10"],
    );
}

#[test]
fn trailing_block_part_with_computation() {
    assert_eq!(
        run("let nums = [1, 2, 3, 4, 5]\npart 1\n\tnums | sum\npart 2\n\tnums | product"),
        vec!["Part 1: 15", "Part 2: 120"],
    );
}

// ============================================================
// Paren-free dot access
// ============================================================

#[test]
fn paren_free_print_dot_access() {
    assert_eq!(run("let m = { x: 1, y: 2 }\nprint m.x"), vec!["1"]);
}

#[test]
fn paren_free_print_dot_access_second_field() {
    assert_eq!(run("let m = { x: 1, y: 2 }\nprint m.y"), vec!["2"]);
}

// ============================================================
// Field assignment
// ============================================================

#[test]
fn map_field_assign() {
    assert_eq!(run("let mut m = { x: 1, y: 2 }\nm.x = 10\nprint m"), vec!["{x: 10, y: 2}"]);
}

#[test]
fn struct_field_assign() {
    assert_eq!(run("struct Point { x, y }\nlet mut p = Point { x: 1, y: 2 }\np.x = 10\nprint p.x"), vec!["10"]);
}

// ============================================================
// Keys and values
// ============================================================

#[test]
fn map_keys() {
    assert_eq!(run("let m = { a: 1, b: 2, c: 3 }\nkeys(m) | print"), vec!["[a, b, c]"]);
}

#[test]
fn map_values() {
    assert_eq!(run("let m = { a: 1, b: 2, c: 3 }\nvalues(m) | print"), vec!["[1, 2, 3]"]);
}

#[test]
fn struct_keys() {
    assert_eq!(run("struct P { x, y }\nlet p = P { x: 1, y: 2 }\nkeys(p) | print"), vec!["[x, y]"]);
}

// ============================================================
// String interpolation
// ============================================================

#[test]
fn interp_simple_variable() {
    assert_eq!(run("let name = \"world\"\nprint \"hello {name}\""), vec!["hello world"]);
}

#[test]
fn interp_expression() {
    assert_eq!(run("let x = 5\nprint \"{x + 1}\""), vec!["6"]);
}

#[test]
fn interp_multiple() {
    assert_eq!(run("let a = 1\nlet b = 2\nprint \"{a} + {b} = {a + b}\""), vec!["1 + 2 = 3"]);
}

#[test]
fn interp_no_braces() {
    // Plain string without interpolation stays as-is
    assert_eq!(run("print \"hello\""), vec!["hello"]);
}

#[test]
fn interp_escaped_brace() {
    assert_eq!(run("print \"literal \\{brace\\}\""), vec!["literal {brace}"]);
}

#[test]
fn interp_nested_expression() {
    assert_eq!(
        run("let nums = [1, 2, 3]\nprint \"sum is {nums | sum}\""),
        vec!["sum is 6"],
    );
}

#[test]
fn interp_in_pipeline() {
    assert_eq!(
        run("let x = 42\n\"{x}\" | print"),
        vec!["42"],
    );
}

// ============================================================
// Destructuring
// ============================================================

#[test]
fn destructure_list_let() {
    assert_eq!(run("let [a, b, c] = [1, 2, 3]\nprint a\nprint b\nprint c"), vec!["1", "2", "3"]);
}

#[test]
fn destructure_list_for_simple() {
    assert_eq!(
        run("for [k, v] in [[1, 2], [3, 4]]\n\tprint \"{k} {v}\""),
        vec!["1 2", "3 4"],
    );
}

#[test]
fn destructure_nested_list() {
    assert_eq!(run("let [a, [b, c]] = [1, [2, 3]]\nprint \"{a} {b} {c}\""), vec!["1 2 3"]);
}

#[test]
fn destructure_map_let() {
    assert_eq!(run("let { x, y } = { x: 10, y: 20 }\nprint \"{x} {y}\""), vec!["10 20"]);
}

// ============================================================
// Dynamic key access + mutation
// ============================================================

#[test]
fn map_dynamic_read() {
    assert_eq!(run("let m = { x: 1, y: 2 }\nlet key = \"x\"\nm[key] | print"), vec!["1"]);
}

#[test]
fn map_dynamic_read_missing() {
    assert_eq!(run("let m = { x: 1 }\nm[\"z\"] | print"), vec!["nil"]);
}

#[test]
fn map_dynamic_write() {
    assert_eq!(run("let mut m = { x: 1 }\nm[\"y\"] = 2\nm[\"y\"] | print"), vec!["2"]);
}

#[test]
fn map_dynamic_overwrite() {
    assert_eq!(run("let mut m = { x: 1 }\nm[\"x\"] = 99\nm[\"x\"] | print"), vec!["99"]);
}

#[test]
fn list_index_assign() {
    assert_eq!(run("let mut nums = [10, 20, 30]\nnums[1] = 99\nnums | print"), vec!["[10, 99, 30]"]);
}

#[test]
fn list_index_assign_negative() {
    assert_eq!(run("let mut nums = [10, 20, 30]\nnums[-1] = 99\nnums | print"), vec!["[10, 20, 99]"]);
}

// ============================================================
// min_by / max_by
// ============================================================

#[test]
fn min_by_basic() {
    assert_eq!(run("[3, 1, 4, 1, 5] | min_by ? | print"), vec!["1"]);
}

#[test]
fn max_by_basic() {
    assert_eq!(run("[3, 1, 4, 1, 5] | max_by ? | print"), vec!["5"]);
}

#[test]
fn min_by_struct_field() {
    assert_eq!(
        run("let people = [{ name: \"alice\", age: 30 }, { name: \"bob\", age: 25 }]\nlet youngest = people | min_by ?.age\nyoungest.name | print"),
        vec!["bob"],
    );
}

#[test]
fn max_by_struct_field() {
    assert_eq!(
        run("let people = [{ name: \"alice\", age: 30 }, { name: \"bob\", age: 25 }]\nlet oldest = people | max_by ?.age\noldest.name | print"),
        vec!["alice"],
    );
}

// ============================================================
// Set add/remove, map remove
// ============================================================

#[test]
fn set_add() {
    assert_eq!(run("{1, 2} | add 3 | print"), vec!["{1, 2, 3}"]);
}

#[test]
fn set_add_duplicate() {
    assert_eq!(run("{1, 2, 3} | add 2 | print"), vec!["{1, 2, 3}"]);
}

#[test]
fn set_remove() {
    assert_eq!(run("{1, 2, 3} | remove 2 | print"), vec!["{1, 3}"]);
}

#[test]
fn set_remove_missing() {
    assert_eq!(run("{1, 2, 3} | remove 5 | print"), vec!["{1, 2, 3}"]);
}

#[test]
fn map_remove_key() {
    assert_eq!(
        run("let m = { x: 1, y: 2, z: 3 }\nm | remove \"y\" | keys | print"),
        vec!["[x, z]"],
    );
}

// ============================================================
// Multiline strings
// ============================================================

#[test]
fn multiline_string_basic() {
    assert_eq!(
        run("let s = \"\"\"\nhello\nworld\n\"\"\"\ns | lines | print"),
        vec!["[hello, world]"],
    );
}

#[test]
fn multiline_string_preserves_content() {
    assert_eq!(
        run("let s = \"\"\"\nabc\ndef\n\"\"\"\ns | trim | print"),
        vec!["abc\ndef"],
    );
}

// ============================================================
// String indexing
// ============================================================

#[test]
fn string_index() {
    assert_eq!(run("\"hello\"[0] | print"), vec!["h"]);
}

#[test]
fn string_index_last() {
    assert_eq!(run("\"hello\"[4] | print"), vec!["o"]);
}

#[test]
fn string_index_variable() {
    assert_eq!(run("let s = \"abc\"\nlet i = 2\ns[i] | print"), vec!["c"]);
}

// ============================================================
// Slicing
// ============================================================

#[test]
fn slice_list_basic() { assert_eq!(run("[10, 20, 30, 40, 50][1:3] | print"), vec!["[20, 30]"]); }

#[test]
fn slice_list_from_start() { assert_eq!(run("[10, 20, 30, 40, 50][:3] | print"), vec!["[10, 20, 30]"]); }

#[test]
fn slice_list_to_end() { assert_eq!(run("[10, 20, 30, 40, 50][2:] | print"), vec!["[30, 40, 50]"]); }

#[test]
fn slice_list_negative() { assert_eq!(run("[10, 20, 30, 40, 50][-2:] | print"), vec!["[40, 50]"]); }

#[test]
fn slice_list_negative_end() { assert_eq!(run("[10, 20, 30, 40, 50][1:-1] | print"), vec!["[20, 30, 40]"]); }

#[test]
fn slice_string_basic() { assert_eq!(run("\"hello world\"[0:5] | print"), vec!["hello"]); }

#[test]
fn slice_string_from_start() { assert_eq!(run("\"hello world\"[:5] | print"), vec!["hello"]); }

#[test]
fn slice_string_to_end() { assert_eq!(run("\"hello world\"[6:] | print"), vec!["world"]); }

#[test]
fn slice_string_negative() { assert_eq!(run("\"hello\"[-3:] | print"), vec!["llo"]); }

#[test]
fn index_negative_list() { assert_eq!(run("[10, 20, 30][-1] | print"), vec!["30"]); }

#[test]
fn index_negative_string() { assert_eq!(run("\"hello\"[-1] | print"), vec!["o"]); }

// ============================================================
// Multiline maps/structs
// ============================================================

#[test]
fn multiline_map() {
    assert_eq!(
        run("let s = {\n\tx: 4\n\ty: 3\n}\ns.x + s.y | print"),
        vec!["7"],
    );
}

#[test]
fn multiline_map_with_commas() {
    assert_eq!(
        run("let s = {\n\tx: 4,\n\ty: 3,\n}\ns.x | print"),
        vec!["4"],
    );
}

#[test]
fn multiline_map_mixed() {
    assert_eq!(
        run("let s = {\n\tx: 1, y: 2\n\tz: 3\n}\ns.z | print"),
        vec!["3"],
    );
}

// ============================================================
// Input builtin
// ============================================================

#[test]
fn input_read_file() {
    // Create a temp file and read it
    std::fs::write("/tmp/slop_test_input.txt", "hello\nworld").unwrap();
    assert_eq!(
        run("input \"/tmp/slop_test_input.txt\" | lines | print"),
        vec!["[hello, world]"],
    );
}

// ============================================================
// Grid type
// ============================================================

#[test]
fn grid_basic() {
    assert_eq!(
        run("enum Tile { Wall, Floor }\nlet g = grid \"#.\\n.#\"\n\t\"#\" => Tile::Wall\n\t\".\" => Tile::Floor\ng | width | print\ng | height | print"),
        vec!["2", "2"],
    );
}

#[test]
fn grid_single_index() {
    // g[0] returns the first row as a list
    assert_eq!(
        run("let g = grid \"ab\\ncd\"\n\tc => c\ng[0] | print"),
        vec!["[a, b]"],
    );
}

#[test]
fn grid_multi_index() {
    assert_eq!(
        run("let g = grid \"ab\\ncd\"\n\tc => c\ng[1, 0] | print"),
        vec!["c"],
    );
}

#[test]
fn grid_double_index() {
    // g[row][col] same as g[row, col]
    assert_eq!(
        run("let g = grid \"ab\\ncd\"\n\tc => c\ng[1][0] | print"),
        vec!["c"],
    );
}

#[test]
fn grid_with_enum_mapping() {
    assert_eq!(
        run("enum T { Wall, Open }\nlet g = grid \"#.\\n.#\"\n\t\"#\" => T::Wall\n\t\".\" => T::Open\nmatch g[0, 0]\n\tT::Wall => \"wall\"\n\tT::Open => \"open\"\n| print"),
        vec!["wall"],
    );
}

#[test]
fn grid_wildcard_default() {
    // _ catches anything not explicitly mapped
    assert_eq!(
        run("let g = grid \"abc\"\n\t\"a\" => 1\n\t_ => 0\ng[0, 0] | print\ng[0, 1] | print"),
        vec!["1", "0"],
    );
}

#[test]
fn grid_unmapped_char_error() {
    let err = run_err("let g = grid \"abc\"\n\t\"a\" => 1");
    assert!(err.contains("unmapped") || err.contains("no mapping"), "got: {}", err);
}

#[test]
fn grid_ragged_error() {
    let err = run_err("let g = grid \"ab\\ncde\"\n\tc => c");
    assert!(err.contains("row 1") && err.contains("3") && err.contains("expected 2"), "got: {}", err);
}

#[test]
fn grid_width_height() {
    assert_eq!(
        run("let g = grid \"abcd\\nefgh\\nijkl\"\n\tc => c\ng | width | print\ng | height | print"),
        vec!["4", "3"],
    );
}

#[test]
fn grid_neighbors4() {
    assert_eq!(
        run("neighbors4 1 1 | print"),
        vec!["[[0, 1], [2, 1], [1, 0], [1, 2]]"],
    );
}

#[test]
fn grid_neighbors8() {
    assert_eq!(
        run("neighbors8 1 1 | len | print"),
        vec!["8"],
    );
}

// ============================================================
// Implicit lambda with ?
// ============================================================

#[test]
fn implicit_lambda_simple() {
    assert_eq!(run("[1, 2, 3] | map ? * 2 | print"), vec!["[2, 4, 6]"]);
}

#[test]
fn implicit_lambda_where() {
    assert_eq!(run("[1, 2, 3, 4, 5] | where ? > 2 | print"), vec!["[3, 4, 5]"]);
}

#[test]
fn implicit_lambda_same_param() {
    // Multiple ? refer to the same parameter
    assert_eq!(run("[2, 3, 4] | map ? * ? | print"), vec!["[4, 9, 16]"]);
}

#[test]
fn implicit_lambda_in_let() {
    assert_eq!(run("let double = ? * 2\ndouble 5 | print"), vec!["10"]);
}

#[test]
fn implicit_lambda_stops_at_pipe() {
    // ? + 1 | print  →  (? + 1) | print, not ?(+ 1 | print)
    assert_eq!(run("[10] | map ? + 1 | print"), vec!["[11]"]);
}

#[test]
fn implicit_lambda_with_field_access() {
    assert_eq!(
        run("let points = [{ x: 1, y: 2 }, { x: 3, y: 4 }]\npoints | map ?.x | print"),
        vec!["[1, 3]"],
    );
}

#[test]
fn implicit_lambda_list_literal() {
    assert_eq!(
        run("[1, 2, 3] | map [?, ? * 2] | print"),
        vec!["[[1, 2], [2, 4], [3, 6]]"],
    );
}

#[test]
fn implicit_lambda_list_in_object_field() {
    assert_eq!(
        run("bfs({ start: 0, goal: 5, neighbors: [? + 1, ? + 2] }) | len | print"),
        vec!["4"],
    );
}

// ============================================================
// BFS / flood_fill
// ============================================================

#[test]
fn bfs_simple_value_goal() {
    // Simple graph: 1 -> 2 -> 3 -> 4
    assert_eq!(
        run("let path = bfs({ start: 1, goal: 4, neighbors: x -> [x + 1] })\npath | print"),
        vec!["[1, 2, 3, 4]"],
    );
}

#[test]
fn bfs_function_goal() {
    assert_eq!(
        run("let path = bfs({ start: 0, goal: x -> x >= 3, neighbors: x -> [x + 1] })\npath | len | print"),
        vec!["4"],
    );
}

#[test]
fn bfs_grid_pathfinding() {
    assert_eq!(
        run("let g = grid \"...\\n.#.\\n...\"\n\t\".\" => true\n\t\"#\" => false\nlet get_neighbors = pos ->\n\tlet [r, c] = pos\n\tneighbors4 r c | where n -> n[0] >= 0 and n[1] >= 0 and n[0] < (g | height) and n[1] < (g | width) and g[n[0], n[1]]\nlet path = bfs({ start: [0, 0], goal: [2, 2], neighbors: get_neighbors })\npath | len | print"),
        vec!["5"],
    );
}

#[test]
fn flood_fill_basic() {
    assert_eq!(
        run("let g = grid \".#.\\n..#\\n.#.\"\n\t\".\" => true\n\t\"#\" => false\nlet cells = flood_fill({\n\tgrid: g\n\tstart: [0, 0]\n\twalkable: cell -> cell\n})\ncells | len | print"),
        vec!["4"],
    );
}

#[test]
fn phase5_group_by() {
    assert_eq!(
        run("[1, 2, 3, 4, 5, 6] | group_by x -> x % 2 | print"),
        vec!["[[1, [1, 3, 5]], [0, [2, 4, 6]]]"],
    );
}

#[test]
fn phase5_bracket_space_disambiguation() {
    assert_eq!(run("let nums = [10, 20, 30]\nnums[1] | print"), vec!["20"]);
    assert_eq!(run("[1, 2] | zip [3, 4] | print"), vec!["[[1, 3], [2, 4]]"]);
}

#[test]
fn phase5_fixture() {
    assert_eq!(
        run_fixture("phase5_builtins.slop"),
        vec![
            "3", "[hello, world]", "[a, b, c]", "[3, -2]", "[a, b, c]",
            "[2, 4, 6]", "[3, 4, 5]", "[1, 10, 2, 20, 3, 30]",
            "[[1, 4], [2, 5], [3, 6]]", "[[0, 10], [1, 20], [2, 30]]",
            "15", "120", "1", "5", "3", "10", "true", "true", "15",
            "[1, 1, 3, 4, 5]", "[3, 2, 1]", "[1, 2, 3]", "[3, 4, 5]", "[1, 2, 3]",
            "5", "4",
        ],
    );
}

#[test]
fn single_quote_strings() {
    assert_eq!(
        run("print 'hello'
print 'it\\'s fine'
let name = 'world'
print 'hi {name}'
print '''
multi
line
'''"),
        vec!["hello", "it's fine", "hi world", "multi\nline"],
    );
}

#[test]
fn choose_and_permute() {
    assert_eq!(
        run("[1, 2, 3] | choose 2 | print"),
        vec!["[[1, 2], [1, 3], [2, 3]]"],
    );
    assert_eq!(
        run("[1, 2, 3] | choose 1 | print"),
        vec!["[[1], [2], [3]]"],
    );
    assert_eq!(
        run("[1, 2, 3] | choose 3 | print"),
        vec!["[[1, 2, 3]]"],
    );
    assert_eq!(
        run("[1, 2, 3] | choose 4 | print"),
        vec!["[]"],
    );
    assert_eq!(
        run("[1, 2, 3] | permute 2 | print"),
        vec!["[[1, 2], [1, 3], [2, 1], [2, 3], [3, 1], [3, 2]]"],
    );
    assert_eq!(
        run("[1, 2] | permute 2 | print"),
        vec!["[[1, 2], [2, 1]]"],
    );
    assert_eq!(
        run("[1, 2, 3] | permute 4 | print"),
        vec!["[]"],
    );
}

#[test]
fn range_syntax() {
    assert_eq!(run("1..5 | print"), vec!["[1, 2, 3, 4]"]);
    assert_eq!(run("1..=5 | print"), vec!["[1, 2, 3, 4, 5]"]);
    assert_eq!(run("0..3 | print"), vec!["[0, 1, 2]"]);
    assert_eq!(run("for x in 1..4\n\tprint x"), vec!["1", "2", "3"]);
}

#[test]
fn flatten_builtin() {
    assert_eq!(run("[[1, 2], [3, 4], [5]] | flatten | print"), vec!["[1, 2, 3, 4, 5]"]);
    assert_eq!(run("[[1], 2, [3, 4]] | flatten | print"), vec!["[1, 2, 3, 4]"]);
}

#[test]
fn join_builtin() {
    assert_eq!(run("[1, 2, 3] | join \",\" | print"), vec!["1,2,3"]);
    assert_eq!(run("[\"a\", \"b\", \"c\"] | join \" \" | print"), vec!["a b c"]);
}

#[test]
fn pow_and_sign() {
    assert_eq!(run("pow 2 3 | print"), vec!["8"]);
    assert_eq!(run("pow 2 10 | print"), vec!["1024"]);
    assert_eq!(run("sign 5 | print"), vec!["1"]);
    assert_eq!(run("sign(-3) | print"), vec!["-1"]);
    assert_eq!(run("sign 0 | print"), vec!["0"]);
}

#[test]
fn chunks_and_windows() {
    assert_eq!(run("[1, 2, 3, 4, 5] | chunks 2 | print"), vec!["[[1, 2], [3, 4], [5]]"]);
    assert_eq!(run("[1, 2, 3, 4] | chunks 2 | print"), vec!["[[1, 2], [3, 4]]"]);
    assert_eq!(run("[1, 2, 3, 4] | windows 2 | print"), vec!["[[1, 2], [2, 3], [3, 4]]"]);
    assert_eq!(run("[1, 2, 3, 4] | windows 3 | print"), vec!["[[1, 2, 3], [2, 3, 4]]"]);
}

#[test]
fn transpose_builtin() {
    assert_eq!(run("[[1, 2, 3], [4, 5, 6]] | transpose | print"), vec!["[[1, 4], [2, 5], [3, 6]]"]);
    assert_eq!(run("[[1, 2], [3, 4], [5, 6]] | transpose | print"), vec!["[[1, 3, 5], [2, 4, 6]]"]);
}

#[test]
fn frequencies_builtin() {
    assert_eq!(
        run("[\"a\", \"b\", \"a\", \"c\", \"b\", \"a\"] | frequencies | print"),
        vec!["{a: 3, b: 2, c: 1}"],
    );
}

#[test]
fn repeat_builtin() {
    assert_eq!(run("[1, 2] | repeat 3 | print"), vec!["[1, 2, 1, 2, 1, 2]"]);
    assert_eq!(run("\"ab\" | repeat 3 | print"), vec!["ababab"]);
}

#[test]
fn min_max_multi_arg() {
    assert_eq!(run("min 3 5 | print"), vec!["3"]);
    assert_eq!(run("max 3 5 | print"), vec!["5"]);
    assert_eq!(run("min(1, 2, 3) | print"), vec!["1"]);
    assert_eq!(run("[4, 2, 7] | min | print"), vec!["2"]);
    assert_eq!(run("[4, 2, 7] | max | print"), vec!["7"]);
}

#[test]
fn return_in_lambda() {
    assert_eq!(
        run("[1, -2, 3] | map x ->\n\tif x < 0\n\t\treturn 0\n\tx * 2\n| print"),
        vec!["[2, 0, 6]"],
    );
}

#[test]
fn cond_match() {
    assert_eq!(
        run("let x = 7\nmatch\n\tx > 10 => \"big\"\n\tx > 5 => \"medium\"\n\t_ => \"small\"\n| print"),
        vec!["medium"],
    );
    assert_eq!(
        run("let x = 15\nmatch\n\tx % 3 == 0 and x % 5 == 0 => \"FizzBuzz\"\n\tx % 3 == 0 => \"Fizz\"\n\tx % 5 == 0 => \"Buzz\"\n\t_ => x\n| print"),
        vec!["FizzBuzz"],
    );
}

#[test]
fn bool_builtin() {
    assert_eq!(run("bool 0 | print"), vec!["false"]);
    assert_eq!(run("bool 1 | print"), vec!["true"]);
    assert_eq!(run("bool nil | print"), vec!["false"]);
    assert_eq!(run("bool \"hello\" | print"), vec!["true"]);
}

#[test]
fn replace_builtin() {
    assert_eq!(run("\"hello world\" | replace \"world\" \"slop\" | print"), vec!["hello slop"]);
    assert_eq!(run("\"aaa\" | replace \"a\" \"b\" | print"), vec!["bbb"]);
    assert_eq!(run("\"abc\" | replace \"x\" \"y\" | print"), vec!["abc"]);
}

#[test]
fn starts_with_ends_with() {
    assert_eq!(run("\"hello\" | starts_with \"hel\" | print"), vec!["true"]);
    assert_eq!(run("\"hello\" | starts_with \"world\" | print"), vec!["false"]);
    assert_eq!(run("\"hello\" | ends_with \"llo\" | print"), vec!["true"]);
    assert_eq!(run("\"hello\" | ends_with \"hel\" | print"), vec!["false"]);
}

#[test]
fn upper_lower() {
    assert_eq!(run("\"hello\" | upper | print"), vec!["HELLO"]);
    assert_eq!(run("\"HELLO\" | lower | print"), vec!["hello"]);
    assert_eq!(run("\"Hello World\" | upper | print"), vec!["HELLO WORLD"]);
}

#[test]
fn index_of_builtin() {
    assert_eq!(run("\"hello\" | index_of \"ll\" | print"), vec!["2"]);
    assert_eq!(run("\"hello\" | index_of \"xyz\" | print"), vec!["nil"]);
    assert_eq!(run("[10, 20, 30] | index_of 20 | print"), vec!["1"]);
    assert_eq!(run("[10, 20, 30] | index_of 99 | print"), vec!["nil"]);
}

// ============================================================
// last, sort, reduce
// ============================================================

#[test]
fn last_builtin() {
    assert_eq!(run("[1, 2, 3] | last | print"), vec!["3"]);
    assert_eq!(run("\"hello\" | last | print"), vec!["o"]);
}

#[test]
fn sort_builtin() {
    assert_eq!(run("[3, 1, 4, 1, 5] | sort | print"), vec!["[1, 1, 3, 4, 5]"]);
    assert_eq!(run("[\"c\", \"a\", \"b\"] | sort | print"), vec!["[a, b, c]"]);
    assert_eq!(run("\"dcba\" | sort | print"), vec!["abcd"]);
}

#[test]
fn reduce_builtin() {
    assert_eq!(run("[1, 2, 3, 4] | reduce (a, b) -> a + b | print"), vec!["10"]);
    assert_eq!(run("[5] | reduce (a, b) -> a + b | print"), vec!["5"]);
    assert_eq!(run("[\"a\", \"b\", \"c\"] | reduce (a, b) -> a + b | print"), vec!["abc"]);
}

// ============================================================
// while loop
// ============================================================

#[test]
fn while_loop_basic() {
    assert_eq!(
        run("let mut i = 0\nwhile i < 5\n\ti = i + 1\nprint i"),
        vec!["5"],
    );
}

#[test]
fn while_loop_with_break() {
    assert_eq!(
        run("let mut i = 0\nlet r = while i < 100\n\ti = i + 1\n\tif i == 3\n\t\tbreak i\nr | print"),
        vec!["3"],
    );
}

#[test]
fn while_false_never_runs() {
    assert_eq!(
        run("let mut x = 0\nwhile false\n\tx = 1\nprint x"),
        vec!["0"],
    );
}

// ============================================================
// continue
// ============================================================

#[test]
fn continue_in_for() {
    assert_eq!(
        run("let mut total = 0\nfor x in [1, 2, 3, 4, 5]\n\tif x % 2 == 0\n\t\tcontinue\n\ttotal = total + x\nprint total"),
        vec!["9"],
    );
}

#[test]
fn continue_in_while() {
    assert_eq!(
        run("let mut i = 0\nlet mut total = 0\nwhile i < 10\n\ti = i + 1\n\tif i % 2 == 0\n\t\tcontinue\n\ttotal = total + i\nprint total"),
        vec!["25"],
    );
}

#[test]
fn continue_in_loop() {
    assert_eq!(
        run("let mut i = 0\nlet mut total = 0\nloop\n\ti = i + 1\n\tif i > 5\n\t\tbreak\n\tif i % 2 == 0\n\t\tcontinue\n\ttotal = total + i\nprint total"),
        vec!["9"],
    );
}
