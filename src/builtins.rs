use crate::value::Value;

/// Builtins that need the interpreter (for calling closures or capturing output).
/// These are registered as `Value::CallbackBuiltin` and dispatched in the interpreter.
const CALLBACK_BUILTINS: &[&str] = &[
    "map", "where", "flat_map", "find", "any", "all", "fold", "reduce",
    "min_by", "max_by", "order_by", "group_by",
    "bfs", "flood_fill", "part",
];

pub fn get_builtin(name: &str) -> Option<Value> {
    if CALLBACK_BUILTINS.contains(&name) {
        return Some(Value::CallbackBuiltin { name: name.to_string() });
    }

    let func: fn(&[Value]) -> Result<Value, String> = match name {
        // Parsing
        "lines" => builtin_lines,
        "words" => builtin_words,
        "chars" => builtin_chars,
        "ints" => builtin_ints,
        "split" => builtin_split,
        "trim" => builtin_trim,
        "replace" => builtin_replace,
        "starts_with" => builtin_starts_with,
        "ends_with" => builtin_ends_with,
        "upper" => builtin_upper,
        "lower" => builtin_lower,
        "index_of" => builtin_index_of,
        "int" => builtin_int,
        "float" => builtin_float,
        "bool" => builtin_bool,
        "set" => builtin_set,

        // Transforms (non-callback)
        "flatten" => builtin_flatten,
        "zip" => builtin_zip,
        "enumerate" => builtin_enumerate,
        "chunks" => builtin_chunks,
        "windows" => builtin_windows,
        "transpose" => builtin_transpose,
        "frequencies" => builtin_frequencies,
        "join" => builtin_join,
        "split_on" => builtin_split_on,
        "repeat" => builtin_repeat,

        // Aggregation (non-callback)
        "sum" => builtin_sum,
        "product" => builtin_product,
        "min" => builtin_min,
        "max" => builtin_max,
        "count" => builtin_count,
        "len" => builtin_len,
        "first" => builtin_first,
        "last" => builtin_last,

        // Ordering (non-callback)
        "sort" => builtin_sort,
        "at" => builtin_at,
        "reverse" => builtin_reverse,
        "distinct" => builtin_distinct,
        "skip" => builtin_skip,
        "take" => builtin_take,

        // Math
        "abs" => builtin_abs,
        "pow" => builtin_pow,
        "sign" => builtin_sign,
        "gcd" => builtin_gcd,
        "lcm" => builtin_lcm,
        "even" => builtin_even,
        "odd" => builtin_odd,

        // Collections (non-callback)
        "contains" => builtin_contains,
        "push" => builtin_push,
        "add" => builtin_add,
        "remove" => builtin_remove,
        "keys" => builtin_keys,
        "values" => builtin_values,
        "entries" => builtin_entries,

        // Combinatorics
        "choose" => builtin_combine,
        "permute" => builtin_permute,

        // Grid
        "width" => builtin_width,
        "height" => builtin_height,
        "neighbors4" => builtin_neighbors4,
        "neighbors8" => builtin_neighbors8,

        // Program structure
        "input" => builtin_input,

        _ => return None,
    };

    Some(Value::BuiltinFn {
        name: name.to_string(),
        func,
    })
}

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
        (Value::List(items), sep) => {
            let mut result = Vec::new();
            let mut current = Vec::new();
            for item in items {
                if item == sep {
                    result.push(Value::List(std::mem::take(&mut current)));
                } else {
                    current.push(item.clone());
                }
            }
            result.push(Value::List(current));
            Ok(Value::List(result))
        }
        _ => Err("split expects (String, String) or (List, value)".to_string()),
    }
}

fn builtin_trim(args: &[Value]) -> Result<Value, String> {
    expect_args("trim", args, 1)?;
    match &args[0] {
        Value::Str(s) => Ok(Value::Str(s.trim().to_string())),
        other => Err(format!("trim expects String, got {}", other.type_name())),
    }
}

fn builtin_replace(args: &[Value]) -> Result<Value, String> {
    expect_args("replace", args, 3)?;
    match (&args[0], &args[1], &args[2]) {
        (Value::Str(s), Value::Str(from), Value::Str(to)) => {
            Ok(Value::Str(s.replace(from.as_str(), to.as_str())))
        }
        _ => Err("replace expects (String, String, String)".to_string()),
    }
}

fn builtin_starts_with(args: &[Value]) -> Result<Value, String> {
    expect_args("starts_with", args, 2)?;
    match (&args[0], &args[1]) {
        (Value::Str(s), Value::Str(prefix)) => Ok(Value::Bool(s.starts_with(prefix.as_str()))),
        _ => Err("starts_with expects (String, String)".to_string()),
    }
}

fn builtin_ends_with(args: &[Value]) -> Result<Value, String> {
    expect_args("ends_with", args, 2)?;
    match (&args[0], &args[1]) {
        (Value::Str(s), Value::Str(suffix)) => Ok(Value::Bool(s.ends_with(suffix.as_str()))),
        _ => Err("ends_with expects (String, String)".to_string()),
    }
}

fn builtin_upper(args: &[Value]) -> Result<Value, String> {
    expect_args("upper", args, 1)?;
    match &args[0] {
        Value::Str(s) => Ok(Value::Str(s.to_uppercase())),
        other => Err(format!("upper expects String, got {}", other.type_name())),
    }
}

fn builtin_lower(args: &[Value]) -> Result<Value, String> {
    expect_args("lower", args, 1)?;
    match &args[0] {
        Value::Str(s) => Ok(Value::Str(s.to_lowercase())),
        other => Err(format!("lower expects String, got {}", other.type_name())),
    }
}

fn builtin_index_of(args: &[Value]) -> Result<Value, String> {
    expect_args("index_of", args, 2)?;
    match (&args[0], &args[1]) {
        (Value::Str(s), Value::Str(needle)) => {
            match s.find(needle.as_str()) {
                Some(byte_pos) => {
                    // Convert byte position to char index
                    let char_idx = s[..byte_pos].chars().count() as i64;
                    Ok(Value::Int(char_idx))
                }
                None => Ok(Value::Nil),
            }
        }
        (Value::List(items), needle) => {
            for (i, item) in items.iter().enumerate() {
                if item == needle {
                    return Ok(Value::Int(i as i64));
                }
            }
            Ok(Value::Nil)
        }
        _ => Err("index_of expects (String, String) or (List, value)".to_string()),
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

fn builtin_bool(args: &[Value]) -> Result<Value, String> {
    expect_args("bool", args, 1)?;
    Ok(Value::Bool(args[0].is_truthy()))
}

fn builtin_set(args: &[Value]) -> Result<Value, String> {
    expect_args("set", args, 1)?;
    let items = args[0].as_list().ok_or_else(|| format!("set expects List or String, got {}", args[0].type_name()))?;
    let mut set = std::collections::BTreeSet::new();
    for item in &items {
        match item.to_sortable() {
            Some(sv) => { set.insert(sv); }
            None => return Err(format!("cannot put {} in a set", item.type_name())),
        }
    }
    Ok(Value::Set(set))
}

fn builtin_flatten(args: &[Value]) -> Result<Value, String> {
    expect_args("flatten", args, 1)?;
    match &args[0] {
        Value::List(items) => {
            let mut result = Vec::new();
            for item in items {
                match item {
                    Value::List(inner) => result.extend(inner.iter().cloned()),
                    other => result.push(other.clone()),
                }
            }
            Ok(Value::List(result))
        }
        other => Err(format!("flatten expects List, got {}", other.type_name())),
    }
}

fn builtin_chunks(args: &[Value]) -> Result<Value, String> {
    expect_args("chunks", args, 2)?;
    let n = match &args[1] {
        Value::Int(n) if *n > 0 => *n as usize,
        _ => return Err("chunks expects positive Int size".to_string()),
    };
    match &args[0] {
        Value::List(items) => Ok(Value::List(items.chunks(n).map(|c| Value::List(c.to_vec())).collect())),
        Value::Str(s) => {
            let chars: Vec<char> = s.chars().collect();
            Ok(Value::List(chars.chunks(n).map(|c| Value::Str(c.iter().collect())).collect()))
        }
        other => Err(format!("chunks expects List or String, got {}", other.type_name())),
    }
}

fn builtin_windows(args: &[Value]) -> Result<Value, String> {
    expect_args("windows", args, 2)?;
    let n = match &args[1] {
        Value::Int(n) if *n > 0 => *n as usize,
        _ => return Err("windows expects positive Int size".to_string()),
    };
    match &args[0] {
        Value::List(items) => {
            if n > items.len() { return Ok(Value::List(vec![])); }
            Ok(Value::List(items.windows(n).map(|w| Value::List(w.to_vec())).collect()))
        }
        Value::Str(s) => {
            let chars: Vec<char> = s.chars().collect();
            if n > chars.len() { return Ok(Value::List(vec![])); }
            Ok(Value::List(chars.windows(n).map(|w| Value::Str(w.iter().collect())).collect()))
        }
        other => Err(format!("windows expects List or String, got {}", other.type_name())),
    }
}

fn builtin_transpose(args: &[Value]) -> Result<Value, String> {
    expect_args("transpose", args, 1)?;
    match &args[0] {
        Value::List(rows) => {
            if rows.is_empty() { return Ok(Value::List(vec![])); }
            let row_vecs: Vec<&Vec<Value>> = rows.iter().map(|r| match r {
                Value::List(v) => Ok(v),
                other => Err(format!("transpose expects List of Lists, got {}", other.type_name())),
            }).collect::<Result<Vec<_>, _>>()?;
            let width = row_vecs[0].len();
            let mut result = Vec::with_capacity(width);
            for col in 0..width {
                let mut column = Vec::with_capacity(row_vecs.len());
                for row in &row_vecs {
                    if col < row.len() {
                        column.push(row[col].clone());
                    }
                }
                result.push(Value::List(column));
            }
            Ok(Value::List(result))
        }
        other => Err(format!("transpose expects List, got {}", other.type_name())),
    }
}

fn builtin_frequencies(args: &[Value]) -> Result<Value, String> {
    expect_args("frequencies", args, 1)?;
    match &args[0] {
        Value::List(items) => {
            let mut counts = std::collections::BTreeMap::new();
            for item in items {
                let key = format!("{}", item);
                *counts.entry(key).or_insert(0i64) += 1;
            }
            Ok(Value::Map(counts.into_iter().map(|(k, v)| (k, Value::Int(v))).collect()))
        }
        Value::Str(s) => {
            let mut counts = std::collections::BTreeMap::new();
            for ch in s.chars() {
                *counts.entry(ch.to_string()).or_insert(0i64) += 1;
            }
            Ok(Value::Map(counts.into_iter().map(|(k, v)| (k, Value::Int(v))).collect()))
        }
        other => Err(format!("frequencies expects List or String, got {}", other.type_name())),
    }
}

fn builtin_join(args: &[Value]) -> Result<Value, String> {
    expect_args("join", args, 2)?;
    let items = match &args[0] {
        Value::List(items) => items,
        other => return Err(format!("join expects List, got {}", other.type_name())),
    };
    let sep = match &args[1] {
        Value::Str(s) => s.as_str(),
        other => return Err(format!("join expects String separator, got {}", other.type_name())),
    };
    let parts: Vec<String> = items.iter().map(|v| format!("{}", v)).collect();
    Ok(Value::Str(parts.join(sep)))
}

// split_on is an alias for split (which now handles both strings and lists)
fn builtin_split_on(args: &[Value]) -> Result<Value, String> {
    builtin_split(args)
}

fn builtin_repeat(args: &[Value]) -> Result<Value, String> {
    expect_args("repeat", args, 2)?;
    let n = match &args[1] {
        Value::Int(n) if *n >= 0 => *n as usize,
        _ => return Err("repeat expects non-negative Int count".to_string()),
    };
    match &args[0] {
        Value::List(items) => Ok(Value::List(items.iter().cloned().cycle().take(items.len() * n).collect())),
        Value::Str(s) => Ok(Value::Str(s.repeat(n))),
        other => Ok(Value::List(vec![other.clone(); n])),
    }
}

fn builtin_zip(args: &[Value]) -> Result<Value, String> {
    expect_args("zip", args, 2)?;
    let a = args[0].as_list().ok_or_else(|| format!("zip expects List or String, got {}", args[0].type_name()))?;
    let b = args[1].as_list().ok_or_else(|| format!("zip expects List or String, got {}", args[1].type_name()))?;
    let pairs: Vec<Value> = a.iter().zip(b.iter())
        .map(|(x, y)| Value::List(vec![x.clone(), y.clone()]))
        .collect();
    Ok(Value::List(pairs))
}

fn builtin_enumerate(args: &[Value]) -> Result<Value, String> {
    expect_args("enumerate", args, 1)?;
    let items = args[0].as_list().ok_or_else(|| format!("enumerate expects List or String, got {}", args[0].type_name()))?;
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

fn min_of_items(items: &[Value]) -> Result<Value, String> {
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

fn builtin_min(args: &[Value]) -> Result<Value, String> {
    if args.len() == 1 {
        let items = args[0].as_list().ok_or_else(|| format!("min expects List or String, got {}", args[0].type_name()))?;
        min_of_items(&items)
    } else if args.len() >= 2 {
        min_of_items(args)
    } else {
        Err("min expects at least 1 argument".to_string())
    }
}

fn max_of_items(items: &[Value]) -> Result<Value, String> {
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

fn builtin_max(args: &[Value]) -> Result<Value, String> {
    if args.len() == 1 {
        let items = args[0].as_list().ok_or_else(|| format!("max expects List or String, got {}", args[0].type_name()))?;
        max_of_items(&items)
    } else if args.len() >= 2 {
        max_of_items(args)
    } else {
        Err("max expects at least 1 argument".to_string())
    }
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
    let items = args[0].as_list().ok_or_else(|| format!("first expects List or String, got {}", args[0].type_name()))?;
    items.first().cloned().ok_or("first: empty list".to_string())
}

fn builtin_last(args: &[Value]) -> Result<Value, String> {
    expect_args("last", args, 1)?;
    let items = args[0].as_list().ok_or_else(|| format!("last expects List or String, got {}", args[0].type_name()))?;
    items.last().cloned().ok_or("last: empty list".to_string())
}

fn builtin_sort(args: &[Value]) -> Result<Value, String> {
    expect_args("sort", args, 1)?;
    let is_str = matches!(&args[0], Value::Str(_));
    let mut items = args[0].as_list().ok_or_else(|| format!("sort expects List or String, got {}", args[0].type_name()))?;
    items.sort_by(builtins_cmp_values);
    if is_str { Ok(Value::rejoin_chars(&items)) } else { Ok(Value::List(items)) }
}

/// Comparison function for sorting values.
fn builtins_cmp_values(a: &Value, b: &Value) -> std::cmp::Ordering {
    match (a, b) {
        (Value::Int(a), Value::Int(b)) => a.cmp(b),
        (Value::Float(a), Value::Float(b)) => a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal),
        (Value::Str(a), Value::Str(b)) => a.cmp(b),
        (Value::Bool(a), Value::Bool(b)) => a.cmp(b),
        // Int < Float for cross-type
        (Value::Int(a), Value::Float(b)) => (*a as f64).partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal),
        (Value::Float(a), Value::Int(b)) => a.partial_cmp(&(*b as f64)).unwrap_or(std::cmp::Ordering::Equal),
        _ => std::cmp::Ordering::Equal,
    }
}

fn builtin_at(args: &[Value]) -> Result<Value, String> {
    expect_args("at", args, 2)?;
    let items = args[0].as_list().ok_or_else(|| format!("at expects List or String, got {}", args[0].type_name()))?;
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
    let items = args[0].as_list().ok_or_else(|| format!("distinct expects List or String, got {}", args[0].type_name()))?;
    let mut seen = Vec::new();
    let mut result = Vec::new();
    for item in &items {
        if !seen.contains(item) {
            seen.push(item.clone());
            result.push(item.clone());
        }
    }
    if is_str { Ok(Value::rejoin_chars(&result)) } else { Ok(Value::List(result)) }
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

fn builtin_pow(args: &[Value]) -> Result<Value, String> {
    expect_args("pow", args, 2)?;
    match (&args[0], &args[1]) {
        (Value::Int(base), Value::Int(exp)) => {
            if *exp < 0 {
                Ok(Value::Float((*base as f64).powi(*exp as i32)))
            } else {
                Ok(Value::Int(base.pow(*exp as u32)))
            }
        }
        (Value::Float(base), Value::Int(exp)) => Ok(Value::Float(base.powi(*exp as i32))),
        (Value::Float(base), Value::Float(exp)) => Ok(Value::Float(base.powf(*exp))),
        (Value::Int(base), Value::Float(exp)) => Ok(Value::Float((*base as f64).powf(*exp))),
        _ => Err("pow expects (number, number)".to_string()),
    }
}

fn builtin_sign(args: &[Value]) -> Result<Value, String> {
    expect_args("sign", args, 1)?;
    match &args[0] {
        Value::Int(n) => Ok(Value::Int(if *n > 0 { 1 } else if *n < 0 { -1 } else { 0 })),
        Value::Float(f) => Ok(Value::Int(if *f > 0.0 { 1 } else if *f < 0.0 { -1 } else { 0 })),
        other => Err(format!("sign expects number, got {}", other.type_name())),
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

fn builtin_combine(args: &[Value]) -> Result<Value, String> {
    expect_args("combine", args, 2)?;
    let is_str = matches!(&args[0], Value::Str(_));
    let items = args[0].as_list().ok_or_else(|| format!("choose expects List or String, got {}", args[0].type_name()))?;
    let k = match &args[1] {
        Value::Int(n) => *n as usize,
        other => return Err(format!("combine expects Int size, got {}", other.type_name())),
    };
    let n = items.len();
    if k > n {
        return Ok(Value::List(vec![]));
    }
    let mut result = Vec::new();
    let mut indices: Vec<usize> = (0..k).collect();
    loop {
        let combo: Vec<Value> = indices.iter().map(|&i| items[i].clone()).collect();
        result.push(if is_str { Value::rejoin_chars(&combo) } else { Value::List(combo) });
        // Find rightmost index that can be incremented
        let mut i = k;
        while i > 0 {
            i -= 1;
            if indices[i] != i + n - k {
                break;
            }
            if i == 0 && indices[0] == n - k {
                return Ok(Value::List(result));
            }
        }
        indices[i] += 1;
        for j in (i + 1)..k {
            indices[j] = indices[j - 1] + 1;
        }
    }
}

fn builtin_permute(args: &[Value]) -> Result<Value, String> {
    expect_args("permute", args, 2)?;
    let is_str = matches!(&args[0], Value::Str(_));
    let items = args[0].as_list().ok_or_else(|| format!("permute expects List or String, got {}", args[0].type_name()))?;
    let k = match &args[1] {
        Value::Int(n) => *n as usize,
        other => return Err(format!("permute expects Int size, got {}", other.type_name())),
    };
    let n = items.len();
    if k > n {
        return Ok(Value::List(vec![]));
    }
    let mut result = Vec::new();
    fn generate(items: &[Value], k: usize, current: &mut Vec<Value>, used: &mut Vec<bool>, result: &mut Vec<Value>) {
        if current.len() == k {
            result.push(Value::List(current.clone()));
            return;
        }
        for i in 0..items.len() {
            if !used[i] {
                used[i] = true;
                current.push(items[i].clone());
                generate(items, k, current, used, result);
                current.pop();
                used[i] = false;
            }
        }
    }
    let mut current = Vec::new();
    let mut used = vec![false; n];
    generate(&items, k, &mut current, &mut used, &mut result);
    if is_str {
        Ok(Value::List(result.into_iter().map(|v| match v {
            Value::List(items) => Value::rejoin_chars(&items),
            other => other,
        }).collect()))
    } else {
        Ok(Value::List(result))
    }
}

fn builtin_input(args: &[Value]) -> Result<Value, String> {
    expect_args("input", args, 1)?;
    #[cfg(not(target_arch = "wasm32"))]
    match &args[0] {
        Value::Str(path) => {
            std::fs::read_to_string(path)
                .map(Value::Str)
                .map_err(|e| format!("input: cannot read '{}': {}", path, e))
        }
        other => Err(format!("input expects String path, got {}", other.type_name())),
    }
    #[cfg(target_arch = "wasm32")]
    Err("input: filesystem not available in browser — input is provided automatically".to_string())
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

fn builtin_entries(args: &[Value]) -> Result<Value, String> {
    expect_args("entries", args, 1)?;
    match &args[0] {
        Value::Map(fields) => Ok(Value::List(
            fields.iter().map(|(k, v)| Value::List(vec![Value::Str(k.clone()), v.clone()])).collect()
        )),
        Value::Struct { fields, .. } => Ok(Value::List(
            fields.iter().map(|(k, v)| Value::List(vec![Value::Str(k.clone()), v.clone()])).collect()
        )),
        other => Err(format!("entries expects Object or Struct, got {}", other.type_name())),
    }
}

fn expect_args(name: &str, args: &[Value], expected: usize) -> Result<(), String> {
    if args.len() != expected {
        Err(format!("{} expects {} argument(s), got {}", name, expected, args.len()))
    } else {
        Ok(())
    }
}
