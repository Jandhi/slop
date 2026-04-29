use std::collections::BTreeMap;

use crate::ast::{BinOp, BindingPattern, Expr, Pattern, UnaryOp};
use crate::builtins;
use crate::env::Env;
use crate::error::{Signal, SlopError};
use crate::value::Value;

/// Shorthand for creating a runtime error Signal.
fn rt_err(msg: impl Into<String>) -> Signal {
    Signal::Error(SlopError::Runtime(msg.into()))
}

pub struct Interpreter {
    env: Env,
    output: Vec<String>,
    input_data: Option<String>,
    script_dir: Option<std::path::PathBuf>,
}

const BUILTIN_NAMES: &[&str] = &[
    "print", "lines", "words", "chars", "ints", "split", "trim",
    "replace", "starts_with", "ends_with", "upper", "lower", "index_of",
    "int", "float", "bool", "set",
    "map", "where", "flat_map", "flatten", "find", "zip", "enumerate",
    "chunks", "windows", "transpose", "frequencies", "join", "split_on", "repeat",
    "sum", "product", "min", "max", "count", "len", "first", "last", "any", "all", "fold", "reduce",
    "min_by", "max_by", "order_by", "sort", "at", "reverse", "distinct", "skip", "take",
    "abs", "pow", "sign", "gcd", "lcm", "even", "odd",
    "contains", "push", "add", "remove", "group_by", "keys", "values", "entries",
    "choose", "permute",
    "bfs", "flood_fill",
    "width", "height", "neighbors4", "neighbors8",
    "part", "input",
];

impl Interpreter {
    pub fn new() -> Self {
        let mut env = Env::new();

        // Register print specially (needs output capture)
        env.define(
            "print".to_string(),
            Value::BuiltinFn {
                name: "print".to_string(),
                func: |args| {
                    if args.len() != 1 {
                        return Err(format!("print expects 1 argument, got {}", args.len()));
                    }
                    Ok(args[0].clone())
                },
            },
            false,
        );

        // Register all other builtins
        for &name in BUILTIN_NAMES {
            if name == "print" { continue; }
            if let Some(val) = builtins::get_builtin(name) {
                env.define(name.to_string(), val, false);
            }
        }

        // Register nil constant
        env.define("nil".to_string(), Value::Nil, false);

        Interpreter { env, output: Vec::new(), input_data: None, script_dir: None }
    }

    pub fn with_input(mut self, input: String) -> Self {
        self.input_data = Some(input);
        self
    }

    pub fn with_script_dir(mut self, dir: std::path::PathBuf) -> Self {
        self.script_dir = Some(dir);
        self
    }

    pub fn run(&mut self, exprs: &[Expr]) -> Result<(), SlopError> {
        for expr in exprs {
            self.eval(expr).map_err(|s| s.into_error())?;
        }
        Ok(())
    }

    pub fn output(&self) -> &[String] {
        &self.output
    }

    fn eval(&mut self, expr: &Expr) -> Result<Value, Signal> {
        match expr {
            Expr::IntLit(n, _) => Ok(Value::Int(*n)),
            Expr::FloatLit(n, _) => Ok(Value::Float(*n)),
            Expr::StringLit(s, _) => Ok(Value::Str(s.clone())),
            Expr::BoolLit(b, _) => Ok(Value::Bool(*b)),
            Expr::Ident(name, _) => Ok(self.env.get(name)?.clone()),

            Expr::Print(inner, _) => {
                let val = self.eval(inner)?;
                let text = format!("{}", val);
                println!("{}", text);
                self.output.push(text);
                Ok(Value::Nil)
            }

            Expr::BinaryOp { left, op, right, .. } => {
                let lval = self.eval(left)?;
                match op {
                    BinOp::And => {
                        if !lval.is_truthy() { return Ok(lval); }
                        return self.eval(right);
                    }
                    BinOp::Or => {
                        if lval.is_truthy() { return Ok(lval); }
                        return self.eval(right);
                    }
                    _ => {}
                }
                let rval = self.eval(right)?;
                self.eval_binary_op(op, &lval, &rval)
            }

            Expr::UnaryOp { op, expr, .. } => {
                let val = self.eval(expr)?;
                self.eval_unary_op(op, &val)
            }

            Expr::Let { name, mutable, value, .. } => {
                let val = self.eval(value)?;
                self.env.define(name.clone(), val.clone(), *mutable);
                Ok(val)
            }

            Expr::LetDestructure { pattern, value, .. } => {
                let val = self.eval(value)?;
                self.bind_pattern(pattern, &val)?;
                Ok(val)
            }

            Expr::Assign { name, value, .. } => {
                let val = self.eval(value)?;
                self.env.assign(name, val)?;
                Ok(Value::Nil)
            }

            Expr::FieldAssign { object, field, value, .. } => {
                let val = self.eval(value)?;
                if let Expr::Ident(name, _) = object.as_ref() {
                    let mut obj = self.env.get(name)?.clone();
                    match &mut obj {
                        Value::Map(fields) => {
                            fields.insert(field.clone(), val.clone());
                        }
                        Value::Struct { fields, .. } => {
                            if fields.contains_key(field) {
                                fields.insert(field.clone(), val.clone());
                            } else {
                                return Err(rt_err(format!("struct has no field '{}'", field)));
                            }
                        }
                        other => return Err(rt_err(format!("cannot set field on {}", other.type_name()))),
                    }
                    self.env.assign(name, obj)?;
                    Ok(val)
                } else {
                    Err(rt_err("field assignment requires a variable"))
                }
            }

            Expr::IndexAssign { object, index, value, .. } => {
                let idx = self.eval(index)?;
                let val = self.eval(value)?;
                if let Expr::Ident(name, _) = object.as_ref() {
                    let mut obj = self.env.get(name)?.clone();
                    match &mut obj {
                        Value::List(items) => {
                            match &idx {
                                Value::Int(i) => {
                                    let i = resolve_index(*i, items.len());
                                    if i >= items.len() {
                                        return Err(rt_err(format!("index {} out of bounds (len {})", i, items.len())));
                                    }
                                    items[i] = val.clone();
                                }
                                other => return Err(rt_err(format!("cannot index List with {}", other.type_name()))),
                            }
                        }
                        Value::Struct { fields, .. } => {
                            match &idx {
                                Value::Str(key) => { fields.insert(key.clone(), val.clone()); }
                                other => return Err(rt_err(format!("cannot index Struct with {}", other.type_name()))),
                            }
                        }
                        other => return Err(rt_err(format!("cannot index-assign on {}", other.type_name()))),
                    }
                    self.env.assign(name, obj)?;
                    Ok(val)
                } else {
                    Err(rt_err("index assignment requires a variable"))
                }
            }

            Expr::Block(exprs, _) => {
                self.push_scope();
                let result = self.eval_block_inner(exprs);
                self.pop_scope();
                result
            }

            Expr::If { cond, then_block, else_block, .. } => {
                if self.eval(cond)?.is_truthy() {
                    self.eval(then_block)
                } else if let Some(else_b) = else_block {
                    self.eval(else_b)
                } else {
                    Ok(Value::Nil)
                }
            }

            Expr::For { binding, iter, body, .. } => {
                let iter_val = self.eval(iter)?;
                match iter_val {
                    Value::List(items) => {
                        let mut last = Value::Nil;
                        for item in &items {
                            self.push_scope();
                            self.env.define(binding.clone(), item.clone(), false);
                            let result = self.eval(body);
                            self.pop_scope();
                            match result {
                                Err(Signal::Break(v)) => { last = v; break; }
                                Err(Signal::Continue) => continue,
                                Err(e) => return Err(e),
                                Ok(v) => last = v,
                            }
                        }
                        Ok(last)
                    }
                    other => Err(rt_err(format!("cannot iterate over {}", other.type_name()))),
                }
            }

            Expr::ForDestructure { pattern, iter, body, .. } => {
                let iter_val = self.eval(iter)?;
                match iter_val {
                    Value::List(items) => {
                        let mut last = Value::Nil;
                        for item in &items {
                            self.push_scope();
                            self.bind_pattern(pattern, item)?;
                            let result = self.eval(body);
                            self.pop_scope();
                            match result {
                                Err(Signal::Break(v)) => { last = v; break; }
                                Err(Signal::Continue) => continue,
                                Err(e) => return Err(e),
                                Ok(v) => last = v,
                            }
                        }
                        Ok(last)
                    }
                    other => Err(rt_err(format!("cannot iterate over {}", other.type_name()))),
                }
            }

            Expr::Loop { body, .. } => {
                loop {
                    match self.eval(body) {
                        Ok(_) => continue,
                        Err(Signal::Break(val)) => return Ok(val),
                        Err(Signal::Continue) => continue,
                        Err(e) => return Err(e),
                    }
                }
            }

            Expr::While { cond, body, .. } => {
                let mut last = Value::Nil;
                loop {
                    if !self.eval(cond)?.is_truthy() {
                        break;
                    }
                    match self.eval(body) {
                        Ok(v) => last = v,
                        Err(Signal::Break(val)) => { last = val; break; }
                        Err(Signal::Continue) => continue,
                        Err(e) => return Err(e),
                    }
                }
                Ok(last)
            }

            Expr::Break(value, _) => {
                let val = match value {
                    Some(v) => self.eval(v)?,
                    None => Value::Nil,
                };
                Err(Signal::Break(val))
            }

            Expr::Continue(_) => {
                Err(Signal::Continue)
            }

            Expr::Fn { params, body, .. } => {
                Ok(Value::Fn {
                    params: params.clone(),
                    body: *body.clone(),
                    closure: self.env.clone(),
                })
            }

            Expr::Call { callee, args, .. } => {
                let func = self.eval(callee)?;
                let arg_vals: Vec<Value> = args.iter().map(|a| self.eval(a)).collect::<Result<_, _>>()?;
                self.call_function(&func, arg_vals)
            }

            Expr::ListLit(items, _) => {
                let vals: Vec<Value> = items.iter().map(|i| self.eval(i)).collect::<Result<_, _>>()?;
                Ok(Value::List(vals))
            }

            Expr::MapLit(fields, _) => {
                let mut map = BTreeMap::new();
                for (key, val_expr) in fields {
                    map.insert(key.clone(), self.eval(val_expr)?);
                }
                Ok(Value::Struct { type_name: None, fields: map })
            }

            Expr::SetLit(items, _) => {
                let mut set = std::collections::BTreeSet::new();
                for item in items {
                    let val = self.eval(item)?;
                    match val.to_sortable() {
                        Some(sv) => { set.insert(sv); }
                        None => return Err(rt_err(format!("cannot put {} in a set", val.type_name()))),
                    }
                }
                Ok(Value::Set(set))
            }

            Expr::StructDef { name, fields, .. } => {
                // Register struct definition in env for later use
                self.env.define(
                    format!("__struct__{}", name),
                    Value::List(fields.iter().map(|f| Value::Str(f.clone())).collect()),
                    false,
                );
                Ok(Value::Nil)
            }

            Expr::StructLit { name, fields, .. } => {
                let mut map = BTreeMap::new();
                for (key, val_expr) in fields {
                    map.insert(key.clone(), self.eval(val_expr)?);
                }
                Ok(Value::Struct { type_name: Some(name.clone()), fields: map })
            }

            Expr::EnumDef { name, variants, .. } => {
                // Register enum and its variants
                for variant in variants {
                    self.env.define(
                        format!("__enum__{}__{}", name, variant.name),
                        Value::List(variant.fields.iter().map(|f| Value::Str(f.clone())).collect()),
                        false,
                    );
                }
                Ok(Value::Nil)
            }

            Expr::EnumVariantLit { enum_name, variant, fields, .. } => {
                let mut field_map = BTreeMap::new();
                for (key, val_expr) in fields {
                    field_map.insert(key.clone(), self.eval(val_expr)?);
                }
                Ok(Value::EnumVariant {
                    enum_name: enum_name.clone(),
                    variant: variant.clone(),
                    fields: field_map,
                })
            }

            Expr::FieldAccess { object, field, .. } => {
                let val = self.eval(object)?;
                match &val {
                    Value::Struct { fields, .. } => {
                        fields.get(field).cloned().ok_or_else(|| {
                            rt_err(format!("no field '{}' on struct", field))
                        })
                    }
                    Value::EnumVariant { fields, .. } => {
                        fields.get(field).cloned().ok_or_else(|| {
                            rt_err(format!("no field '{}' on enum variant", field))
                        })
                    }
                    other => Err(rt_err(format!("cannot access field on {}", other.type_name()))),
                }
            }

            Expr::IndexAccess { object, indices, .. } => {
                let obj = self.eval(object)?;
                let idx_vals: Vec<Value> = indices.iter().map(|i| self.eval(i)).collect::<Result<_, _>>()?;

                match &obj {
                    Value::List(items) => {
                        if idx_vals.len() != 1 {
                            return Err(rt_err("List indexing takes exactly 1 index"));
                        }
                        match &idx_vals[0] {
                            Value::Int(i) => {
                                let i = resolve_index(*i, items.len());
                                items.get(i).cloned().ok_or_else(|| {
                                    rt_err(format!("index {} out of bounds (len {})", i, items.len()))
                                })
                            }
                            other => Err(rt_err(format!("cannot index List with {}", other.type_name()))),
                        }
                    }
                    Value::Str(s) => {
                        if idx_vals.len() != 1 {
                            return Err(rt_err("String indexing takes exactly 1 index"));
                        }
                        match &idx_vals[0] {
                            Value::Int(i) => {
                                let chars: Vec<char> = s.chars().collect();
                                let i = resolve_index(*i, chars.len());
                                chars.get(i)
                                    .map(|c| Value::Str(c.to_string()))
                                    .ok_or_else(|| rt_err(format!("index {} out of bounds (len {})", i, chars.len())))
                            }
                            other => Err(rt_err(format!("cannot index String with {}", other.type_name()))),
                        }
                    }
                    Value::Grid { cells, width, height } => {
                        match idx_vals.len() {
                            1 => {
                                // g[row] returns the row as a list
                                match &idx_vals[0] {
                                    Value::Int(r) => {
                                        let r = resolve_index(*r, *height);
                                        if r >= *height {
                                            return Err(rt_err(format!("row {} out of bounds (height {})", r, height)));
                                        }
                                        Ok(Value::List(cells[r].clone()))
                                    }
                                    other => Err(rt_err(format!("cannot index Grid with {}", other.type_name()))),
                                }
                            }
                            2 => {
                                // g[row, col] returns the cell
                                match (&idx_vals[0], &idx_vals[1]) {
                                    (Value::Int(r), Value::Int(c)) => {
                                        let r = resolve_index(*r, *height);
                                        let c = resolve_index(*c, *width);
                                        if r >= *height || c >= *width {
                                            return Err(rt_err(format!("grid index [{}, {}] out of bounds ({}x{})", r, c, width, height)));
                                        }
                                        Ok(cells[r][c].clone())
                                    }
                                    _ => Err(rt_err("Grid multi-index expects (Int, Int)")),
                                }
                            }
                            n => Err(rt_err(format!("Grid indexing takes 1 or 2 indices, got {}", n))),
                        }
                    }
                    Value::Map(entries) => {
                        if idx_vals.len() != 1 {
                            return Err(rt_err("Map indexing takes exactly 1 key"));
                        }
                        let key = match &idx_vals[0] {
                            Value::Str(s) => s.clone(),
                            other => format!("{}", other),
                        };
                        Ok(entries.get(&key).cloned().unwrap_or(Value::Nil))
                    }
                    Value::Struct { fields, .. } => {
                        if idx_vals.len() != 1 {
                            return Err(rt_err("Object/Struct indexing takes exactly 1 key"));
                        }
                        match &idx_vals[0] {
                            Value::Str(key) => Ok(fields.get(key).cloned().unwrap_or(Value::Nil)),
                            other => Err(rt_err(format!("cannot index Object/Struct with {}", other.type_name()))),
                        }
                    }
                    _ => Err(rt_err(format!(
                        "cannot index {}",
                        obj.type_name(),
                    ))),
                }
            }

            Expr::GridLit { source, mappings, .. } => {
                let src_val = self.eval(source)?;
                let src_str = match &src_val {
                    Value::Str(s) => s.clone(),
                    other => return Err(rt_err(format!("grid expects String, got {}", other.type_name()))),
                };

                let lines: Vec<&str> = src_str.lines().collect();
                let height = lines.len();
                let width = if height > 0 { lines[0].len() } else { 0 };

                // Validate all rows have the same width
                for (i, line) in lines.iter().enumerate() {
                    if line.len() != width {
                        return Err(rt_err(format!(
                            "grid: row {} has {} chars, expected {}", i, line.len(), width
                        )));
                    }
                }

                let mut cells = Vec::new();
                for line in &lines {
                    let mut row = Vec::new();
                    for ch in line.chars() {
                        let ch_val = Value::Str(ch.to_string());
                        let mut matched = false;
                        for (pattern, body) in mappings {
                            if let Some(bindings) = self.match_pattern(pattern, &ch_val)? {
                                self.push_scope();
                                // Bind the wildcard ident to the char value
                                for (name, bound_val) in bindings {
                                    self.env.define(name, bound_val, false);
                                }
                                let result = self.eval(body)?;
                                self.pop_scope();
                                row.push(result);
                                matched = true;
                                break;
                            }
                        }
                        if !matched {
                            return Err(rt_err(format!("grid: unmapped character '{}'", ch)));
                        }
                    }
                    cells.push(row);
                }

                Ok(Value::Grid { cells, width, height })
            }

            Expr::SliceAccess { object, start, end, .. } => {
                let obj = self.eval(object)?;
                let s = match start {
                    Some(e) => { let v = self.eval(e)?; match v { Value::Int(i) => Some(i), _ => return Err(rt_err("slice index must be Int")) } }
                    None => None,
                };
                let e = match end {
                    Some(e) => { let v = self.eval(e)?; match v { Value::Int(i) => Some(i), _ => return Err(rt_err("slice index must be Int")) } }
                    None => None,
                };
                match obj {
                    Value::List(items) => {
                        let (start, end) = resolve_slice_bounds(s, e, items.len());
                        Ok(Value::List(items[start..end].to_vec()))
                    }
                    Value::Str(ref str_val) => {
                        let chars: Vec<char> = str_val.chars().collect();
                        let (start, end) = resolve_slice_bounds(s, e, chars.len());
                        Ok(Value::Str(chars[start..end].iter().collect()))
                    }
                    other => Err(rt_err(format!("cannot slice {}", other.type_name()))),
                }
            }

            Expr::Cond { arms, .. } => {
                for (cond, body) in arms {
                    let val = self.eval(cond)?;
                    if val.is_truthy() {
                        return self.eval(body);
                    }
                }
                Err(rt_err("no match arm matched"))
            }

            Expr::Return(value, _) => {
                let val = self.eval(value)?;
                Err(Signal::Return(val))
            }

            Expr::Placeholder(_) => {
                Err(rt_err("unexpected '?' outside of implicit lambda context"))
            }

            Expr::Range { start, end, inclusive, .. } => {
                let start_val = match self.eval(start)? {
                    Value::Int(n) => n,
                    other => return Err(rt_err(format!("range start must be Int, got {}", other.type_name()))),
                };
                match end {
                    Some(end_expr) => {
                        let end_val = match self.eval(end_expr)? {
                            Value::Int(n) => n,
                            other => return Err(rt_err(format!("range end must be Int, got {}", other.type_name()))),
                        };
                        let items: Vec<Value> = if *inclusive {
                            (start_val..=end_val).map(Value::Int).collect()
                        } else {
                            (start_val..end_val).map(Value::Int).collect()
                        };
                        Ok(Value::List(items))
                    }
                    None => {
                        Err(rt_err("cannot materialize infinite range; use take to limit it"))
                    }
                }
            }

            Expr::StringInterp(parts, _) => {
                let mut result = String::new();
                for part in parts {
                    match part {
                        crate::ast::StringInterpPart::Lit(s) => result.push_str(s),
                        crate::ast::StringInterpPart::Expr(expr) => {
                            let val = self.eval(expr)?;
                            result.push_str(&format!("{}", val));
                        }
                    }
                }
                Ok(Value::Str(result))
            }

            Expr::Match { scrutinee, arms, .. } => {
                let val = self.eval(scrutinee)?;
                for (pattern, body) in arms {
                    if let Some(bindings) = self.match_pattern(pattern, &val)? {
                        self.push_scope();
                        for (name, bound_val) in bindings {
                            self.env.define(name, bound_val, false);
                        }
                        let result = self.eval(body);
                        self.pop_scope();
                        return result;
                    }
                }
                Err(rt_err("no match arm matched"))
            }
        }
    }

    fn match_pattern(&self, pattern: &Pattern, value: &Value) -> Result<Option<Vec<(String, Value)>>, Signal> {
        match pattern {
            Pattern::Wildcard(_) => Ok(Some(Vec::new())),

            Pattern::Ident(name, _) => {
                Ok(Some(vec![(name.clone(), value.clone())]))
            }

            Pattern::Literal(expr) => {
                let expected = match expr {
                    Expr::IntLit(n, _) => Value::Int(*n),
                    Expr::FloatLit(n, _) => Value::Float(*n),
                    Expr::StringLit(s, _) => Value::Str(s.clone()),
                    Expr::BoolLit(b, _) => Value::Bool(*b),
                    _ => return Ok(None),
                };
                if *value == expected { Ok(Some(Vec::new())) } else { Ok(None) }
            }

            Pattern::EnumVariant { enum_name, variant, fields, .. } => {
                match value {
                    Value::EnumVariant {
                        enum_name: val_enum,
                        variant: val_variant,
                        fields: val_fields,
                    } => {
                        if enum_name != val_enum || variant != val_variant {
                            return Ok(None);
                        }
                        let mut bindings = Vec::new();
                        for (field_name, sub_pattern) in fields {
                            if let Some(field_val) = val_fields.get(field_name) {
                                if let Some(sub_bindings) = self.match_pattern(sub_pattern, field_val)? {
                                    bindings.extend(sub_bindings);
                                } else {
                                    return Ok(None);
                                }
                            } else {
                                return Ok(None);
                            }
                        }
                        Ok(Some(bindings))
                    }
                    _ => Ok(None),
                }
            }
        }
    }

    fn call_function(&mut self, func: &Value, args: Vec<Value>) -> Result<Value, Signal> {
        match func {
            Value::BuiltinFn { name, func } => {
                // When input_data is set, intercept `input` calls
                if name == "input" {
                    if let Some(data) = &self.input_data {
                        return Ok(Value::Str(data.clone()));
                    }
                    // Resolve path relative to script directory
                    if let Some(dir) = &self.script_dir {
                        if let Some(Value::Str(path)) = args.first() {
                            let full_path = dir.join(path);
                            return std::fs::read_to_string(&full_path)
                                .map(Value::Str)
                                .map_err(|e| rt_err(format!("input: cannot read '{}': {}", full_path.display(), e)));
                        }
                    }
                }
                match func(&args) {
                    Ok(result) => {
                        if name == "print" {
                            let text = format!("{}", result);
                            println!("{}", text);
                            self.output.push(text);
                            return Ok(Value::Nil);
                        }
                        Ok(result)
                    }
                    Err(msg) => Err(rt_err(msg)),
                }
            }
            Value::CallbackBuiltin { name } => {
                self.eval_callback_builtin(name, args)
            }
            Value::Fn { params, body, closure } => {
                if args.len() != params.len() {
                    return Err(rt_err(format!(
                        "expected {} arguments, got {}", params.len(), args.len()
                    )));
                }
                let saved_env = std::mem::replace(&mut self.env, Env::with_parent(closure.clone()));
                for (param, arg) in params.iter().zip(args) {
                    self.env.define(param.clone(), arg, false);
                }
                let result = match self.eval(body) {
                    Err(Signal::Return(val)) => Ok(val),
                    other => other,
                };
                self.env = saved_env;
                result
            }
            other => Err(rt_err(format!("cannot call {}", other.type_name()))),
        }
    }

    fn eval_callback_builtin(&mut self, name: &str, args: Vec<Value>) -> Result<Value, Signal> {
        match name {
            "map" => {
                if args.len() != 2 { return Err(rt_err("map expects (List, Fn)")); }
                let list = args[0].as_list().ok_or_else(|| rt_err("map expects List or String as first arg"))?;
                let func = &args[1];
                let mut result = Vec::new();
                for item in &list {
                    result.push(self.call_function(func, vec![item.clone()])?);
                }
                Ok(Value::List(result))
            }
            "where" => {
                if args.len() != 2 { return Err(rt_err("where expects (List, Fn)")); }
                let is_str = matches!(&args[0], Value::Str(_));
                let list = args[0].as_list().ok_or_else(|| rt_err("where expects List or String"))?;
                let func = &args[1];
                let mut result = Vec::new();
                for item in &list {
                    let val = self.call_function(func, vec![item.clone()])?;
                    if val.is_truthy() { result.push(item.clone()); }
                }
                if is_str { Ok(Value::rejoin_chars(&result)) } else { Ok(Value::List(result)) }
            }
            "flat_map" => {
                if args.len() != 2 { return Err(rt_err("flat_map expects (List, Fn)")); }
                let list = args[0].as_list().ok_or_else(|| rt_err("flat_map expects List or String"))?;
                let func = &args[1];
                let mut result = Vec::new();
                for item in &list {
                    let val = self.call_function(func, vec![item.clone()])?;
                    match val {
                        Value::List(inner) => result.extend(inner),
                        other => result.push(other),
                    }
                }
                Ok(Value::List(result))
            }
            "find" => {
                if args.len() != 2 { return Err(rt_err("find expects (List, Fn)")); }
                let list = args[0].as_list().ok_or_else(|| rt_err("find expects List or String"))?;
                let func = &args[1];
                for item in &list {
                    if self.call_function(func, vec![item.clone()])?.is_truthy() {
                        return Ok(item.clone());
                    }
                }
                Ok(Value::Nil)
            }
            "any" => {
                if args.len() != 2 { return Err(rt_err("any expects (List, Fn)")); }
                let list = args[0].as_list().ok_or_else(|| rt_err("any expects List or String"))?;
                let func = &args[1];
                for item in &list {
                    if self.call_function(func, vec![item.clone()])?.is_truthy() {
                        return Ok(Value::Bool(true));
                    }
                }
                Ok(Value::Bool(false))
            }
            "all" => {
                if args.len() != 2 { return Err(rt_err("all expects (List, Fn)")); }
                let list = args[0].as_list().ok_or_else(|| rt_err("all expects List or String"))?;
                let func = &args[1];
                for item in &list {
                    if !self.call_function(func, vec![item.clone()])?.is_truthy() {
                        return Ok(Value::Bool(false));
                    }
                }
                Ok(Value::Bool(true))
            }
            "fold" => {
                if args.len() != 3 { return Err(rt_err("fold expects (List, init, Fn)")); }
                let list = args[0].as_list().ok_or_else(|| rt_err("fold expects List or String"))?;
                let mut acc = args[1].clone();
                let func = &args[2];
                for item in &list {
                    acc = self.call_function(func, vec![acc, item.clone()])?;
                }
                Ok(acc)
            }
            "reduce" => {
                if args.len() != 2 { return Err(rt_err("reduce expects (List, Fn)")); }
                let list = args[0].as_list().ok_or_else(|| rt_err("reduce expects List or String"))?;
                if list.is_empty() { return Err(rt_err("reduce: empty list")); }
                let func = &args[1];
                let mut acc = list[0].clone();
                for item in &list[1..] {
                    acc = self.call_function(func, vec![acc, item.clone()])?;
                }
                Ok(acc)
            }
            "min_by" => {
                if args.len() != 2 { return Err(rt_err("min_by expects (List, Fn)")); }
                let list = args[0].as_list().ok_or_else(|| rt_err("min_by expects List or String"))?;
                let func = &args[1];
                if list.is_empty() { return Err(rt_err("min_by: empty list")); }
                let mut best = list[0].clone();
                let mut best_key = self.call_function(func, vec![best.clone()])?;
                for item in &list[1..] {
                    let key = self.call_function(func, vec![item.clone()])?;
                    if cmp_values(&key, &best_key) == std::cmp::Ordering::Less {
                        best = item.clone();
                        best_key = key;
                    }
                }
                Ok(best)
            }
            "max_by" => {
                if args.len() != 2 { return Err(rt_err("max_by expects (List, Fn)")); }
                let list = args[0].as_list().ok_or_else(|| rt_err("max_by expects List or String"))?;
                let func = &args[1];
                if list.is_empty() { return Err(rt_err("max_by: empty list")); }
                let mut best = list[0].clone();
                let mut best_key = self.call_function(func, vec![best.clone()])?;
                for item in &list[1..] {
                    let key = self.call_function(func, vec![item.clone()])?;
                    if cmp_values(&key, &best_key) == std::cmp::Ordering::Greater {
                        best = item.clone();
                        best_key = key;
                    }
                }
                Ok(best)
            }
            "order_by" => {
                if args.len() != 2 { return Err(rt_err("order_by expects (List, Fn)")); }
                let is_str = matches!(&args[0], Value::Str(_));
                let list = args[0].as_list().ok_or_else(|| rt_err("order_by expects List or String"))?;
                let func = &args[1];
                let mut keyed: Vec<(Value, Value)> = Vec::new();
                for item in &list {
                    let key = self.call_function(func, vec![item.clone()])?;
                    keyed.push((key, item.clone()));
                }
                keyed.sort_by(|(a, _), (b, _)| cmp_values(a, b));
                let result: Vec<Value> = keyed.into_iter().map(|(_, v)| v).collect();
                if is_str { Ok(Value::rejoin_chars(&result)) } else { Ok(Value::List(result)) }
            }
            "group_by" => {
                if args.len() != 2 { return Err(rt_err("group_by expects (List, Fn)")); }
                let list = args[0].as_list().ok_or_else(|| rt_err("group_by expects List or String"))?;
                let func = &args[1];
                let mut key_order: Vec<Value> = Vec::new();
                let mut groups: Vec<(String, Vec<Value>)> = Vec::new();
                for item in &list {
                    let key = self.call_function(func, vec![item.clone()])?;
                    let key_str = format!("{}", key);
                    if let Some(pos) = groups.iter().position(|(k, _)| k == &key_str) {
                        groups[pos].1.push(item.clone());
                    } else {
                        key_order.push(key);
                        groups.push((key_str, vec![item.clone()]));
                    }
                }
                let pairs: Vec<Value> = key_order.into_iter().zip(groups)
                    .map(|(key, (_, vals))| Value::List(vec![key, Value::List(vals)]))
                    .collect();
                Ok(Value::List(pairs))
            }
            "bfs" => {
                // args: [config_struct] with fields: start, goal, neighbors
                if args.len() != 1 { return Err(rt_err("bfs expects a config struct")); }
                let config = match &args[0] {
                    Value::Struct { fields, .. } => fields,
                    _ => return Err(rt_err("bfs expects a struct with start, goal, neighbors")),
                };

                let start = config.get("start").ok_or_else(|| rt_err("bfs: missing 'start' field"))?.clone();
                let goal = config.get("goal").ok_or_else(|| rt_err("bfs: missing 'goal' field"))?.clone();
                let neighbors_fn = config.get("neighbors").ok_or_else(|| rt_err("bfs: missing 'neighbors' field"))?.clone();

                // Goal can be a value (equality check) or a function (predicate)
                let goal_is_fn = matches!(&goal, Value::Fn { .. } | Value::BuiltinFn { .. });

                use std::collections::{VecDeque, HashSet};
                let mut queue = VecDeque::new();
                let mut visited = HashSet::new();
                let start_key = format!("{}", start);
                visited.insert(start_key);
                queue.push_back(vec![start.clone()]);

                while let Some(path) = queue.pop_front() {
                    let current = path.last().unwrap().clone();

                    // Check goal
                    let reached = if goal_is_fn {
                        self.call_function(&goal, vec![current.clone()])?.is_truthy()
                    } else {
                        current == goal
                    };

                    if reached {
                        return Ok(Value::List(path));
                    }

                    // Get neighbors
                    let nbrs = self.call_function(&neighbors_fn, vec![current])?;
                    let nbr_list = match nbrs {
                        Value::List(l) => l,
                        _ => return Err(rt_err("bfs: neighbors function must return a List")),
                    };

                    for nbr in nbr_list {
                        let key = format!("{}", nbr);
                        if !visited.contains(&key) {
                            visited.insert(key);
                            let mut new_path = path.clone();
                            new_path.push(nbr);
                            queue.push_back(new_path);
                        }
                    }
                }

                Ok(Value::Nil) // no path found
            }
            "flood_fill" => {
                // args: [config_struct] with fields: grid, start, walkable
                if args.len() != 1 { return Err(rt_err("flood_fill expects a config struct")); }
                let config = match &args[0] {
                    Value::Struct { fields, .. } => fields,
                    _ => return Err(rt_err("flood_fill expects a struct with grid, start, walkable")),
                };

                let grid = config.get("grid").ok_or_else(|| rt_err("flood_fill: missing 'grid' field"))?.clone();
                let start = config.get("start").ok_or_else(|| rt_err("flood_fill: missing 'start' field"))?.clone();
                let walkable_fn = config.get("walkable").ok_or_else(|| rt_err("flood_fill: missing 'walkable' field"))?.clone();

                let (cells, width, height) = match &grid {
                    Value::Grid { cells, width, height } => (cells, *width, *height),
                    _ => return Err(rt_err("flood_fill: 'grid' must be a Grid")),
                };

                let (start_r, start_c) = match &start {
                    Value::List(v) if v.len() == 2 => {
                        match (&v[0], &v[1]) {
                            (Value::Int(r), Value::Int(c)) => (*r, *c),
                            _ => return Err(rt_err("flood_fill: start must be [row, col]")),
                        }
                    }
                    _ => return Err(rt_err("flood_fill: start must be [row, col]")),
                };

                use std::collections::{VecDeque, HashSet};
                let mut queue = VecDeque::new();
                let mut visited = HashSet::new();
                let mut result = Vec::new();

                // Check start cell is walkable
                if start_r >= 0 && start_c >= 0 && (start_r as usize) < height && (start_c as usize) < width {
                    let cell = &cells[start_r as usize][start_c as usize];
                    if self.call_function(&walkable_fn, vec![cell.clone()])?.is_truthy() {
                        let key = (start_r, start_c);
                        visited.insert(key);
                        queue.push_back(key);
                    }
                }

                while let Some((r, c)) = queue.pop_front() {
                    result.push(Value::List(vec![Value::Int(r), Value::Int(c)]));

                    for (dr, dc) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                        let nr = r + dr;
                        let nc = c + dc;
                        if nr >= 0 && nc >= 0 && (nr as usize) < height && (nc as usize) < width {
                            let key = (nr, nc);
                            if !visited.contains(&key) {
                                let cell = &cells[nr as usize][nc as usize];
                                if self.call_function(&walkable_fn, vec![cell.clone()])?.is_truthy() {
                                    visited.insert(key);
                                    queue.push_back(key);
                                }
                            }
                        }
                    }
                }

                Ok(Value::List(result))
            }
            "part" => {
                if args.len() != 2 { return Err(rt_err("part expects (Int, value)")); }
                match &args[0] {
                    Value::Int(n) => {
                        let text = format!("Part {}: {}", n, args[1]);
                        println!("{}", text);
                        self.output.push(text);
                        Ok(Value::Nil)
                    }
                    other => Err(rt_err(format!("part expects Int as first argument, got {}", other.type_name()))),
                }
            }
            _ => Err(rt_err(format!("unknown callback builtin '{}'", name))),
        }
    }

    fn bind_pattern(&mut self, pattern: &BindingPattern, value: &Value) -> Result<(), Signal> {
        match pattern {
            BindingPattern::Name(name) => {
                self.env.define(name.clone(), value.clone(), false);
            }
            BindingPattern::List(patterns) => {
                match value {
                    Value::List(items) => {
                        if items.len() != patterns.len() {
                            return Err(rt_err(format!(
                                "destructuring: expected {} elements, got {}",
                                patterns.len(), items.len()
                            )));
                        }
                        for (pat, val) in patterns.iter().zip(items.iter()) {
                            self.bind_pattern(pat, val)?;
                        }
                    }
                    other => return Err(rt_err(format!(
                        "cannot destructure {} as list", other.type_name()
                    ))),
                }
            }
            BindingPattern::Map(fields) => {
                match value {
                    Value::Struct { fields: map, .. } => {
                        for field in fields {
                            match map.get(field) {
                                Some(val) => self.env.define(field.clone(), val.clone(), false),
                                None => return Err(rt_err(format!(
                                    "destructuring: no field '{}' in map/struct", field
                                ))),
                            }
                        }
                    }
                    other => return Err(rt_err(format!(
                        "cannot destructure {} as map/struct", other.type_name()
                    ))),
                }
            }
        }
        Ok(())
    }

    fn push_scope(&mut self) {
        let parent = std::mem::replace(&mut self.env, Env::new());
        self.env = Env::with_parent(parent);
    }

    fn pop_scope(&mut self) {
        let inner = std::mem::replace(&mut self.env, Env::new());
        if let Some(parent) = inner.into_parent() {
            self.env = parent;
        }
    }

    fn eval_block_inner(&mut self, exprs: &[Expr]) -> Result<Value, Signal> {
        let mut result = Value::Nil;
        for expr in exprs { result = self.eval(expr)?; }
        Ok(result)
    }

    fn eval_binary_op(&self, op: &BinOp, left: &Value, right: &Value) -> Result<Value, Signal> {
        match (left, right) {
            (Value::Int(a), Value::Int(b)) => match op {
                BinOp::Add => Ok(Value::Int(a + b)),
                BinOp::Sub => Ok(Value::Int(a - b)),
                BinOp::Mul => Ok(Value::Int(a * b)),
                BinOp::Div => { if *b == 0 { return Err(rt_err("division by zero")); } Ok(Value::Int(a / b)) }
                BinOp::Mod => { if *b == 0 { return Err(rt_err("modulo by zero")); } Ok(Value::Int(a % b)) }
                BinOp::Eq => Ok(Value::Bool(a == b)),
                BinOp::NotEq => Ok(Value::Bool(a != b)),
                BinOp::Lt => Ok(Value::Bool(a < b)),
                BinOp::Gt => Ok(Value::Bool(a > b)),
                BinOp::LtEq => Ok(Value::Bool(a <= b)),
                BinOp::GtEq => Ok(Value::Bool(a >= b)),
                _ => Err(rt_err(format!("invalid op {:?} for Int", op))),
            },
            (Value::Float(a), Value::Float(b)) => self.eval_float_op(op, *a, *b),
            (Value::Int(a), Value::Float(b)) => self.eval_float_op(op, *a as f64, *b),
            (Value::Float(a), Value::Int(b)) => self.eval_float_op(op, *a, *b as f64),
            (Value::Str(a), Value::Str(b)) => match op {
                BinOp::Add => Ok(Value::Str(format!("{}{}", a, b))),
                BinOp::Eq => Ok(Value::Bool(a == b)),
                BinOp::NotEq => Ok(Value::Bool(a != b)),
                _ => Err(rt_err(format!("invalid op {:?} for String", op))),
            },
            (Value::Bool(a), Value::Bool(b)) => match op {
                BinOp::Eq => Ok(Value::Bool(a == b)),
                BinOp::NotEq => Ok(Value::Bool(a != b)),
                _ => Err(rt_err(format!("invalid op {:?} for Bool", op))),
            },

            // List operations
            (Value::List(a), Value::List(b)) => match op {
                BinOp::Add => {
                    let mut result = a.clone();
                    result.extend(b.iter().cloned());
                    Ok(Value::List(result))
                }
                BinOp::Mul => {
                    let mut result = Vec::new();
                    for x in a {
                        for y in b {
                            result.push(Value::List(vec![x.clone(), y.clone()]));
                        }
                    }
                    Ok(Value::List(result))
                }
                BinOp::Intersect => {
                    let set_a: std::collections::BTreeSet<_> = a.iter().filter_map(|v| v.to_sortable()).collect();
                    let set_b: std::collections::BTreeSet<_> = b.iter().filter_map(|v| v.to_sortable()).collect();
                    Ok(Value::Set(set_a.intersection(&set_b).cloned().collect()))
                }
                BinOp::Xor => {
                    let set_a: std::collections::BTreeSet<_> = a.iter().filter_map(|v| v.to_sortable()).collect();
                    let set_b: std::collections::BTreeSet<_> = b.iter().filter_map(|v| v.to_sortable()).collect();
                    Ok(Value::Set(set_a.symmetric_difference(&set_b).cloned().collect()))
                }
                BinOp::Eq => Ok(Value::Bool(a == b)),
                BinOp::NotEq => Ok(Value::Bool(a != b)),
                _ => Err(rt_err(format!("invalid op {:?} for List", op))),
            },

            // Set operations
            (Value::Set(a), Value::Set(b)) => match op {
                BinOp::Add => Ok(Value::Set(a.union(b).cloned().collect())),
                BinOp::Intersect => Ok(Value::Set(a.intersection(b).cloned().collect())),
                BinOp::Xor => Ok(Value::Set(a.symmetric_difference(b).cloned().collect())),
                BinOp::Eq => Ok(Value::Bool(a == b)),
                BinOp::NotEq => Ok(Value::Bool(a != b)),
                _ => Err(rt_err(format!("invalid op {:?} for Set", op))),
            },

            // List * Int: repeat
            (Value::List(a), Value::Int(n)) => match op {
                BinOp::Mul => {
                    let n = *n as usize;
                    Ok(Value::List(a.iter().cycle().take(a.len() * n).cloned().collect()))
                }
                _ => Err(rt_err(format!("invalid op {:?} for List * Int", op))),
            },

            _ => Err(rt_err(format!("cannot apply {:?} to {} and {}", op, left.type_name(), right.type_name()))),
        }
    }

    fn eval_float_op(&self, op: &BinOp, a: f64, b: f64) -> Result<Value, Signal> {
        match op {
            BinOp::Add => Ok(Value::Float(a + b)),
            BinOp::Sub => Ok(Value::Float(a - b)),
            BinOp::Mul => Ok(Value::Float(a * b)),
            BinOp::Div => Ok(Value::Float(a / b)),
            BinOp::Mod => Ok(Value::Float(a % b)),
            BinOp::Eq => Ok(Value::Bool(a == b)),
            BinOp::NotEq => Ok(Value::Bool(a != b)),
            BinOp::Lt => Ok(Value::Bool(a < b)),
            BinOp::Gt => Ok(Value::Bool(a > b)),
            BinOp::LtEq => Ok(Value::Bool(a <= b)),
            BinOp::GtEq => Ok(Value::Bool(a >= b)),
            _ => Err(rt_err(format!("invalid op {:?} for Float", op))),
        }
    }

    fn eval_unary_op(&self, op: &UnaryOp, val: &Value) -> Result<Value, Signal> {
        match (op, val) {
            (UnaryOp::Neg, Value::Int(n)) => Ok(Value::Int(-n)),
            (UnaryOp::Neg, Value::Float(n)) => Ok(Value::Float(-n)),
            (UnaryOp::Not, Value::Bool(b)) => Ok(Value::Bool(!b)),
            _ => Err(rt_err(format!("cannot apply {:?} to {}", op, val.type_name()))),
        }
    }
}

fn resolve_index(i: i64, len: usize) -> usize {
    if i < 0 {
        let positive = len as i64 + i;
        if positive < 0 { 0 } else { positive as usize }
    } else {
        i as usize
    }
}

fn resolve_slice_bounds(start: Option<i64>, end: Option<i64>, len: usize) -> (usize, usize) {
    let s = match start {
        Some(i) => resolve_index(i, len),
        None => 0,
    };
    let e = match end {
        Some(i) => resolve_index(i, len),
        None => len,
    };
    (s.min(len), e.min(len))
}

fn cmp_values(a: &Value, b: &Value) -> std::cmp::Ordering {
    match (a, b) {
        (Value::Int(a), Value::Int(b)) => a.cmp(b),
        (Value::Float(a), Value::Float(b)) => a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal),
        (Value::Str(a), Value::Str(b)) => a.cmp(b),
        (Value::Bool(a), Value::Bool(b)) => a.cmp(b),
        _ => std::cmp::Ordering::Equal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::Lexer;
    use crate::parser::Parser;

    fn run(input: &str) -> Vec<String> {
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();
        let mut parser = Parser::new(tokens);
        let exprs = parser.parse().unwrap();
        let mut interp = Interpreter::new();
        interp.run(&exprs).unwrap();
        interp.output().to_vec()
    }

    #[test] fn test_print_int() { assert_eq!(run("print(42)"), vec!["42"]); }
    #[test] fn test_print_string() { assert_eq!(run("print(\"hello\")"), vec!["hello"]); }
    #[test] fn test_print_bool() { assert_eq!(run("print(true)"), vec!["true"]); }
    #[test] fn test_addition() { assert_eq!(run("print(1 + 2)"), vec!["3"]); }
    #[test] fn test_precedence() { assert_eq!(run("print(2 + 3 * 4)"), vec!["14"]); }
    #[test] fn test_unary_neg() { assert_eq!(run("print(-5)"), vec!["-5"]); }
    #[test] fn test_let_and_use() { assert_eq!(run("let x = 42\nprint(x)"), vec!["42"]); }
    #[test] fn test_block() { assert_eq!(run("let r =\n\t1 + 2\nprint(r)"), vec!["3"]); }
    #[test] fn test_if_else() { assert_eq!(run("let r = if true\n\t1\nelse\n\t2\nr | print"), vec!["1"]); }
    #[test] fn test_for_loop() { assert_eq!(run("for x in [1, 2, 3]\n\tprint(x)"), vec!["1", "2", "3"]); }
    #[test] fn test_loop_break() { assert_eq!(run("let r = loop\n\tbreak 42\nr | print"), vec!["42"]); }
    #[test] fn test_fn_call() { assert_eq!(run("let f = x -> x * 2\nprint(f(5))"), vec!["10"]); }
    #[test] fn test_list() { assert_eq!(run("print([1, 2, 3])"), vec!["[1, 2, 3]"]); }
    #[test] fn test_pipeline() { assert_eq!(run("let f = x -> x * 2\nprint(5 | f)"), vec!["10"]); }
    #[test] fn test_map() { assert_eq!(run("let m = { x: 1, y: 2 }\nm.x | print"), vec!["1"]); }
    #[test] fn test_struct() { assert_eq!(run("struct P { x, y }\nlet p = P { x: 3, y: 4 }\np.y | print"), vec!["4"]); }
    #[test] fn test_index() { assert_eq!(run("[10, 20, 30][1] | print"), vec!["20"]); }
    #[test] fn test_set() { assert_eq!(run("{1, 2, 2, 3} | print"), vec!["{1, 2, 3}"]); }

    #[test]
    fn test_match_literal() {
        assert_eq!(run("match 1\n\t1 => \"one\"\n\t_ => \"other\"\n| print"), vec!["one"]);
    }

    #[test]
    fn test_match_enum() {
        assert_eq!(
            run("enum D { Up, Down }\nlet d = D::Up\nmatch d\n\tD::Up => 1\n\tD::Down => 2\n| print"),
            vec!["1"]
        );
    }
}
