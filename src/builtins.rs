use crate::value::Value;

/// Convert a string to a list of single-char strings, or return the list as-is.
fn as_char_list(val: &Value) -> Option<Vec<Value>> {
    match val {
        Value::List(items) => Some(items.clone()),
        Value::Str(s) => Some(s.chars().map(|c| Value::Str(c.to_string())).collect()),
        _ => None,
    }
}

/// Try to rejoin a list of single-char strings back into a string.
fn try_rejoin(items: &[Value]) -> Value {
    let mut s = String::new();
    for item in items {
        match item {
            Value::Str(c) if c.len() == 1 => s.push_str(c),
            _ => return Value::List(items.to_vec()),
        }
    }
    Value::Str(s)
}

pub fn get_builtin(name: &str) -> Option<Value> {
    let func: fn(&[Value]) -> Result<Value, String> = match name {
        // Parsing
        "lines" => builtin_lines,
        "words" => builtin_words,
        "chars" => builtin_chars,
        "ints" => builtin_ints,
        "split" => builtin_split,
        "trim" => builtin_trim,
        "int" => builtin_int,
        "float" => builtin_float,

        // Transforms
        "map" => builtin_map,
        "where" => builtin_where,
        "flat_map" => builtin_flat_map,
        "find" => builtin_find,
        "zip" => builtin_zip,
        "enumerate" => builtin_enumerate,

        // Aggregation
        "sum" => builtin_sum,
        "product" => builtin_product,
        "min" => builtin_min,
        "max" => builtin_max,
        "count" => builtin_count,
        "len" => builtin_len,
        "first" => builtin_first,
        "any" => builtin_any,
        "all" => builtin_all,
        "fold" => builtin_fold,

        // Ordering
        "min_by" => builtin_min_by,
        "max_by" => builtin_max_by,
        "order_by" => builtin_order_by,
        "at" => builtin_at,
        "reverse" => builtin_reverse,
        "distinct" => builtin_distinct,
        "skip" => builtin_skip,
        "take" => builtin_take,

        // Math
        "abs" => builtin_abs,
        "gcd" => builtin_gcd,
        "lcm" => builtin_lcm,
        "even" => builtin_even,
        "odd" => builtin_odd,

        // Collections
        "contains" => builtin_contains,
        "push" => builtin_push,
        "add" => builtin_add,
        "remove" => builtin_remove,
        "group_by" => builtin_group_by,
        "keys" => builtin_keys,
        "values" => builtin_values,

        // Graph algorithms
        "bfs" => builtin_bfs,
        "flood_fill" => builtin_flood_fill,

        // Grid
        "width" => builtin_width,
        "height" => builtin_height,
        "neighbors4" => builtin_neighbors4,
        "neighbors8" => builtin_neighbors8,

        // Program structure
        "part" => builtin_part,
        "input" => builtin_input,

        _ => return None,
    };

    Some(Value::BuiltinFn {
        name: name.to_string(),
        func,
    })
}

// These builtins that take function args can't actually call the function
// from here (they need the interpreter). They're marked as "needs_interp"
// and handled specially in the interpreter. We use a placeholder.
// For simple builtins (no callback), we implement them directly.

fn builtin_lines(args: &[Value]) -> Result<Value, String> {
    expect_args("lines", args, 1)?;
    match &args[0] {
        Value::Str(s) => Ok(Value::List(
            s.split('\n').map(|l| Value::Str(l.to_string())).collect()
        )),
        other => Err(format!("lines expects String, got {}", other.type_name())),
    }
}

fn builtin_words(args: &[Value]) -> Result<Value, String> {
    expect_args("words", args, 1)?;
    match &args[0] {
        Value::Str(s) => Ok(Value::List(
            s.split_whitespace().map(|w| Value::Str(w.to_string())).collect()
        )),
        other => Err(format!("words expects String, got {}", other.type_name())),
    }
}

fn builtin_chars(args: &[Value]) -> Result<Value, String> {
    expect_args("chars", args, 1)?;
    match &args[0] {
        Value::Str(s) => Ok(Value::List(
            s.chars().map(|c| Value::Str(c.to_string())).collect()
        )),
        other => Err(format!("chars expects String, got {}", other.type_name())),
    }
}

fn builtin_ints(args: &[Value]) -> Result<Value, String> {
    expect_args("ints", args, 1)?;
    match &args[0] {
        Value::Str(s) => {
            let mut nums = Vec::new();
            let chars: Vec<char> = s.chars().collect();
            let mut i = 0;
            while i < chars.len() {
                if chars[i].is_ascii_digit() || (chars[i] == '-' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit()) {
                    let start = i;
                    if chars[i] == '-' { i += 1; }
                    while i < chars.len() && chars[i].is_ascii_digit() { i += 1; }
                    let num_str: String = chars[start..i].iter().collect();
                    if let Ok(n) = num_str.parse::<i64>() {
                        nums.push(Value::Int(n));
                    }
                } else {
                    i += 1;
                }
            }
            Ok(Value::List(nums))
        }
        other => Err(format!("ints expects String, got {}", other.type_name())),
    }
}

fn builtin_split(args: &[Value]) -> Result<Value, String> {
    expect_args("split", args, 2)?;
    match (&args[0], &args[1]) {
        (Value::Str(s), Value::Str(sep)) => Ok(Value::List(
            s.split(sep.as_str()).map(|p| Value::Str(p.to_string())).collect()
        )),
        _ => Err(format!("split expects (String, String)")),
    }
}

fn builtin_trim(args: &[Value]) -> Result<Value, String> {
    expect_args("trim", args, 1)?;
    match &args[0] {
        Value::Str(s) => Ok(Value::Str(s.trim().to_string())),
        other => Err(format!("trim expects String, got {}", other.type_name())),
    }
}

fn builtin_int(args: &[Value]) -> Result<Value, String> {
    expect_args("int", args, 1)?;
    match &args[0] {
        Value::Str(s) => s.trim().parse::<i64>()
            .map(Value::Int)
            .map_err(|_| format!("cannot parse '{}' as int", s)),
        Value::Float(f) => Ok(Value::Int(*f as i64)),
        Value::Int(n) => Ok(Value::Int(*n)),
        other => Err(format!("int expects String or number, got {}", other.type_name())),
    }
}

fn builtin_float(args: &[Value]) -> Result<Value, String> {
    expect_args("float", args, 1)?;
    match &args[0] {
        Value::Str(s) => s.trim().parse::<f64>()
            .map(Value::Float)
            .map_err(|_| format!("cannot parse '{}' as float", s)),
        Value::Int(n) => Ok(Value::Float(*n as f64)),
        Value::Float(f) => Ok(Value::Float(*f)),
        other => Err(format!("float expects String or number, got {}", other.type_name())),
    }
}

// -- Builtins that need the interpreter for callbacks --
// These return a sentinel error that the interpreter intercepts.
// The interpreter handles map, where, flat_map, any, all, fold, order_by, group_by.

fn builtin_map(args: &[Value]) -> Result<Value, String> {
    Err(format!("__needs_interp__:map:{}", args.len()))
}

fn builtin_where(args: &[Value]) -> Result<Value, String> {
    Err(format!("__needs_interp__:where:{}", args.len()))
}

fn builtin_flat_map(args: &[Value]) -> Result<Value, String> {
    Err(format!("__needs_interp__:flat_map:{}", args.len()))
}

fn builtin_find(args: &[Value]) -> Result<Value, String> {
    Err(format!("__needs_interp__:find:{}", args.len()))
}

fn builtin_any(args: &[Value]) -> Result<Value, String> {
    Err(format!("__needs_interp__:any:{}", args.len()))
}

fn builtin_all(args: &[Value]) -> Result<Value, String> {
    Err(format!("__needs_interp__:all:{}", args.len()))
}

fn builtin_fold(args: &[Value]) -> Result<Value, String> {
    Err(format!("__needs_interp__:fold:{}", args.len()))
}

fn builtin_min_by(args: &[Value]) -> Result<Value, String> {
    Err(format!("__needs_interp__:min_by:{}", args.len()))
}

fn builtin_max_by(args: &[Value]) -> Result<Value, String> {
    Err(format!("__needs_interp__:max_by:{}", args.len()))
}

fn builtin_order_by(args: &[Value]) -> Result<Value, String> {
    Err(format!("__needs_interp__:order_by:{}", args.len()))
}

fn builtin_group_by(args: &[Value]) -> Result<Value, String> {
    Err(format!("__needs_interp__:group_by:{}", args.len()))
}

// -- Simple builtins (no callback) --

fn builtin_zip(args: &[Value]) -> Result<Value, String> {
    expect_args("zip", args, 2)?;
    let a = as_char_list(&args[0]).ok_or_else(|| format!("zip expects List or String, got {}", args[0].type_name()))?;
    let b = as_char_list(&args[1]).ok_or_else(|| format!("zip expects List or String, got {}", args[1].type_name()))?;
    let pairs: Vec<Value> = a.iter().zip(b.iter())
        .map(|(x, y)| Value::List(vec![x.clone(), y.clone()]))
        .collect();
    Ok(Value::List(pairs))
}

fn builtin_enumerate(args: &[Value]) -> Result<Value, String> {
    expect_args("enumerate", args, 1)?;
    let items = as_char_list(&args[0]).ok_or_else(|| format!("enumerate expects List or String, got {}", args[0].type_name()))?;
    let pairs: Vec<Value> = items.iter().enumerate()
        .map(|(i, v)| Value::List(vec![Value::Int(i as i64), v.clone()]))
        .collect();
    Ok(Value::List(pairs))
}

fn builtin_sum(args: &[Value]) -> Result<Value, String> {
    expect_args("sum", args, 1)?;
    match &args[0] {
        Value::List(items) => {
            let mut total = 0i64;
            let mut is_float = false;
            let mut ftotal = 0.0f64;
            for item in items {
                match item {
                    Value::Int(n) => { total += n; ftotal += *n as f64; }
                    Value::Float(f) => { is_float = true; ftotal += f; }
                    other => return Err(format!("sum: cannot sum {}", other.type_name())),
                }
            }
            if is_float { Ok(Value::Float(ftotal)) } else { Ok(Value::Int(total)) }
        }
        other => Err(format!("sum expects List, got {}", other.type_name())),
    }
}

fn builtin_product(args: &[Value]) -> Result<Value, String> {
    expect_args("product", args, 1)?;
    match &args[0] {
        Value::List(items) => {
            let mut total = 1i64;
            for item in items {
                match item {
                    Value::Int(n) => total *= n,
                    other => return Err(format!("product: cannot multiply {}", other.type_name())),
                }
            }
            Ok(Value::Int(total))
        }
        other => Err(format!("product expects List, got {}", other.type_name())),
    }
}

fn builtin_min(args: &[Value]) -> Result<Value, String> {
    expect_args("min", args, 1)?;
    let items = as_char_list(&args[0]).ok_or_else(|| format!("min expects List or String, got {}", args[0].type_name()))?;
    if items.is_empty() { return Err("min: empty list".to_string()); }
    let mut best = &items[0];
    for item in &items[1..] {
        match (best, item) {
            (Value::Int(a), Value::Int(b)) => { if b < a { best = item; } }
            (Value::Float(a), Value::Float(b)) => { if b < a { best = item; } }
            (Value::Str(a), Value::Str(b)) => { if b < a { best = item; } }
            _ => return Err("min: mixed types".to_string()),
        }
    }
    Ok(best.clone())
}

fn builtin_max(args: &[Value]) -> Result<Value, String> {
    expect_args("max", args, 1)?;
    let items = as_char_list(&args[0]).ok_or_else(|| format!("max expects List or String, got {}", args[0].type_name()))?;
    if items.is_empty() { return Err("max: empty list".to_string()); }
    let mut best = &items[0];
    for item in &items[1..] {
        match (best, item) {
            (Value::Int(a), Value::Int(b)) => { if b > a { best = item; } }
            (Value::Float(a), Value::Float(b)) => { if b > a { best = item; } }
            (Value::Str(a), Value::Str(b)) => { if b > a { best = item; } }
            _ => return Err("max: mixed types".to_string()),
        }
    }
    Ok(best.clone())
}

fn builtin_count(args: &[Value]) -> Result<Value, String> {
    expect_args("count", args, 1)?;
    builtin_len(args)
}

fn builtin_len(args: &[Value]) -> Result<Value, String> {
    expect_args("len", args, 1)?;
    match &args[0] {
        Value::List(items) => Ok(Value::Int(items.len() as i64)),
        Value::Str(s) => Ok(Value::Int(s.len() as i64)),
        Value::Map(m) => Ok(Value::Int(m.len() as i64)),
        Value::Set(s) => Ok(Value::Int(s.len() as i64)),
        Value::Struct { fields, .. } => Ok(Value::Int(fields.len() as i64)),
        other => Err(format!("len expects collection, got {}", other.type_name())),
    }
}

fn builtin_first(args: &[Value]) -> Result<Value, String> {
    expect_args("first", args, 1)?;
    let items = as_char_list(&args[0]).ok_or_else(|| format!("first expects List or String, got {}", args[0].type_name()))?;
    items.first().cloned().ok_or("first: empty list".to_string())
}

fn builtin_at(args: &[Value]) -> Result<Value, String> {
    expect_args("at", args, 2)?;
    let items = as_char_list(&args[0]).ok_or_else(|| format!("at expects List or String, got {}", args[0].type_name()))?;
    match &args[1] {
        Value::Int(i) => {
            let idx = if *i < 0 { (items.len() as i64 + i) as usize } else { *i as usize };
            items.get(idx).cloned().ok_or_else(|| format!("at: index {} out of bounds (len {})", i, items.len()))
        }
        other => Err(format!("at expects Int index, got {}", other.type_name())),
    }
}

fn builtin_reverse(args: &[Value]) -> Result<Value, String> {
    expect_args("reverse", args, 1)?;
    match &args[0] {
        Value::Str(s) => Ok(Value::Str(s.chars().rev().collect())),
        Value::List(items) => {
            let mut rev = items.clone();
            rev.reverse();
            Ok(Value::List(rev))
        }
        other => Err(format!("reverse expects List or String, got {}", other.type_name())),
    }
}

fn builtin_distinct(args: &[Value]) -> Result<Value, String> {
    expect_args("distinct", args, 1)?;
    let is_str = matches!(&args[0], Value::Str(_));
    let items = as_char_list(&args[0]).ok_or_else(|| format!("distinct expects List or String, got {}", args[0].type_name()))?;
    let mut seen = Vec::new();
    let mut result = Vec::new();
    for item in &items {
        if !seen.contains(item) {
            seen.push(item.clone());
            result.push(item.clone());
        }
    }
    if is_str { Ok(try_rejoin(&result)) } else { Ok(Value::List(result)) }
}

fn builtin_skip(args: &[Value]) -> Result<Value, String> {
    expect_args("skip", args, 2)?;
    match (&args[0], &args[1]) {
        (Value::List(items), Value::Int(n)) => {
            let n = *n as usize;
            Ok(Value::List(items.iter().skip(n).cloned().collect()))
        }
        (Value::Str(s), Value::Int(n)) => {
            let n = *n as usize;
            Ok(Value::Str(s.chars().skip(n).collect()))
        }
        _ => Err("skip expects (List|String, Int)".to_string()),
    }
}

fn builtin_take(args: &[Value]) -> Result<Value, String> {
    expect_args("take", args, 2)?;
    match (&args[0], &args[1]) {
        (Value::List(items), Value::Int(n)) => {
            let n = *n as usize;
            Ok(Value::List(items.iter().take(n).cloned().collect()))
        }
        (Value::Str(s), Value::Int(n)) => {
            let n = *n as usize;
            Ok(Value::Str(s.chars().take(n).collect()))
        }
        _ => Err("take expects (List|String, Int)".to_string()),
    }
}

fn builtin_abs(args: &[Value]) -> Result<Value, String> {
    expect_args("abs", args, 1)?;
    match &args[0] {
        Value::Int(n) => Ok(Value::Int(n.abs())),
        Value::Float(f) => Ok(Value::Float(f.abs())),
        other => Err(format!("abs expects number, got {}", other.type_name())),
    }
}

fn builtin_gcd(args: &[Value]) -> Result<Value, String> {
    expect_args("gcd", args, 2)?;
    match (&args[0], &args[1]) {
        (Value::Int(a), Value::Int(b)) => {
            let mut a = a.abs();
            let mut b = b.abs();
            while b != 0 {
                let t = b;
                b = a % b;
                a = t;
            }
            Ok(Value::Int(a))
        }
        _ => Err("gcd expects (Int, Int)".to_string()),
    }
}

fn builtin_lcm(args: &[Value]) -> Result<Value, String> {
    expect_args("lcm", args, 2)?;
    match (&args[0], &args[1]) {
        (Value::Int(a), Value::Int(b)) => {
            let a = a.abs();
            let b = b.abs();
            if a == 0 || b == 0 { return Ok(Value::Int(0)); }
            let mut ga = a;
            let mut gb = b;
            while gb != 0 { let t = gb; gb = ga % gb; ga = t; }
            Ok(Value::Int(a / ga * b))
        }
        _ => Err("lcm expects (Int, Int)".to_string()),
    }
}

fn builtin_even(args: &[Value]) -> Result<Value, String> {
    expect_args("even", args, 1)?;
    match &args[0] {
        Value::Int(n) => Ok(Value::Bool(n % 2 == 0)),
        other => Err(format!("even expects Int, got {}", other.type_name())),
    }
}

fn builtin_odd(args: &[Value]) -> Result<Value, String> {
    expect_args("odd", args, 1)?;
    match &args[0] {
        Value::Int(n) => Ok(Value::Bool(n % 2 != 0)),
        other => Err(format!("odd expects Int, got {}", other.type_name())),
    }
}

fn builtin_contains(args: &[Value]) -> Result<Value, String> {
    expect_args("contains", args, 2)?;
    match &args[0] {
        Value::Str(s) => {
            match &args[1] {
                Value::Str(sub) => Ok(Value::Bool(s.contains(sub.as_str()))),
                other => Err(format!("contains: cannot check String for {}", other.type_name())),
            }
        }
        Value::List(items) => Ok(Value::Bool(items.contains(&args[1]))),
        Value::Set(items) => {
            if let Some(sv) = args[1].to_sortable() {
                Ok(Value::Bool(items.contains(&sv)))
            } else {
                Ok(Value::Bool(false))
            }
        }
        other => Err(format!("contains expects List or Set, got {}", other.type_name())),
    }
}

fn builtin_push(args: &[Value]) -> Result<Value, String> {
    expect_args("push", args, 2)?;
    match &args[0] {
        Value::Str(s) => {
            match &args[1] {
                Value::Str(c) => Ok(Value::Str(format!("{}{}", s, c))),
                other => Err(format!("push: cannot append {} to String", other.type_name())),
            }
        }
        Value::List(items) => {
            let mut new_items = items.clone();
            new_items.push(args[1].clone());
            Ok(Value::List(new_items))
        }
        other => Err(format!("push expects List or String, got {}", other.type_name())),
    }
}

fn builtin_add(args: &[Value]) -> Result<Value, String> {
    expect_args("add", args, 2)?;
    match &args[0] {
        Value::Set(items) => {
            let mut new_set = items.clone();
            match args[1].to_sortable() {
                Some(sv) => { new_set.insert(sv); Ok(Value::Set(new_set)) }
                None => Err(format!("cannot add {} to a set", args[1].type_name())),
            }
        }
        other => Err(format!("add expects Set, got {}", other.type_name())),
    }
}

fn builtin_remove(args: &[Value]) -> Result<Value, String> {
    expect_args("remove", args, 2)?;
    match &args[0] {
        Value::Set(items) => {
            let mut new_set = items.clone();
            if let Some(sv) = args[1].to_sortable() {
                new_set.remove(&sv);
            }
            Ok(Value::Set(new_set))
        }
        Value::Struct { type_name, fields } => {
            match &args[1] {
                Value::Str(key) => {
                    let mut new_fields = fields.clone();
                    new_fields.remove(key);
                    Ok(Value::Struct { type_name: type_name.clone(), fields: new_fields })
                }
                other => Err(format!("remove expects String key for Object/Struct, got {}", other.type_name())),
            }
        }
        other => Err(format!("remove expects Set or Object/Struct, got {}", other.type_name())),
    }
}

fn builtin_bfs(args: &[Value]) -> Result<Value, String> {
    Err(format!("__needs_interp__:bfs:{}", args.len()))
}

fn builtin_flood_fill(args: &[Value]) -> Result<Value, String> {
    Err(format!("__needs_interp__:flood_fill:{}", args.len()))
}

fn builtin_width(args: &[Value]) -> Result<Value, String> {
    expect_args("width", args, 1)?;
    match &args[0] {
        Value::Grid { width, .. } => Ok(Value::Int(*width as i64)),
        other => Err(format!("width expects Grid, got {}", other.type_name())),
    }
}

fn builtin_height(args: &[Value]) -> Result<Value, String> {
    expect_args("height", args, 1)?;
    match &args[0] {
        Value::Grid { height, .. } => Ok(Value::Int(*height as i64)),
        other => Err(format!("height expects Grid, got {}", other.type_name())),
    }
}

fn builtin_neighbors4(args: &[Value]) -> Result<Value, String> {
    expect_args("neighbors4", args, 2)?;
    match (&args[0], &args[1]) {
        (Value::Int(r), Value::Int(c)) => {
            let offsets = [(-1, 0), (1, 0), (0, -1), (0, 1)];
            let neighbors: Vec<Value> = offsets.iter()
                .map(|(dr, dc)| Value::List(vec![Value::Int(r + dr), Value::Int(c + dc)]))
                .collect();
            Ok(Value::List(neighbors))
        }
        _ => Err("neighbors4 expects (Int, Int)".to_string()),
    }
}

fn builtin_neighbors8(args: &[Value]) -> Result<Value, String> {
    expect_args("neighbors8", args, 2)?;
    match (&args[0], &args[1]) {
        (Value::Int(r), Value::Int(c)) => {
            let mut neighbors = Vec::new();
            for dr in -1..=1 {
                for dc in -1..=1 {
                    if dr == 0 && dc == 0 { continue; }
                    neighbors.push(Value::List(vec![Value::Int(r + dr), Value::Int(c + dc)]));
                }
            }
            Ok(Value::List(neighbors))
        }
        _ => Err("neighbors8 expects (Int, Int)".to_string()),
    }
}

fn builtin_input(args: &[Value]) -> Result<Value, String> {
    expect_args("input", args, 1)?;
    match &args[0] {
        Value::Str(path) => {
            std::fs::read_to_string(path)
                .map(Value::Str)
                .map_err(|e| format!("input: cannot read '{}': {}", path, e))
        }
        other => Err(format!("input expects String path, got {}", other.type_name())),
    }
}

fn builtin_part(args: &[Value]) -> Result<Value, String> {
    expect_args("part", args, 2)?;
    match &args[0] {
        Value::Int(n) => {
            let text = format!("Part {}: {}", n, args[1]);
            Err(format!("__needs_print__:{}", text))
        }
        other => Err(format!("part expects Int as first argument, got {}", other.type_name())),
    }
}

fn builtin_keys(args: &[Value]) -> Result<Value, String> {
    expect_args("keys", args, 1)?;
    match &args[0] {
        Value::Map(fields) => Ok(Value::List(
            fields.keys().map(|k| Value::Str(k.clone())).collect()
        )),
        Value::Struct { fields, .. } => Ok(Value::List(
            fields.keys().map(|k| Value::Str(k.clone())).collect()
        )),
        other => Err(format!("keys expects Object or Struct, got {}", other.type_name())),
    }
}

fn builtin_values(args: &[Value]) -> Result<Value, String> {
    expect_args("values", args, 1)?;
    match &args[0] {
        Value::Map(fields) => Ok(Value::List(
            fields.values().cloned().collect()
        )),
        Value::Struct { fields, .. } => Ok(Value::List(
            fields.values().cloned().collect()
        )),
        other => Err(format!("values expects Object or Struct, got {}", other.type_name())),
    }
}

fn expect_args(name: &str, args: &[Value], expected: usize) -> Result<(), String> {
    if args.len() != expected {
        Err(format!("{} expects {} argument(s), got {}", name, expected, args.len()))
    } else {
        Ok(())
    }
}
