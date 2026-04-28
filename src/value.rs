use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::ast::Expr;
use crate::env::Env;

#[derive(Debug, Clone)]
pub enum Value {
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
    List(Vec<Value>),
    Map(BTreeMap<String, Value>),
    Set(BTreeSet<SortableValue>),
    Struct {
        type_name: Option<String>, // None for anonymous maps
        fields: BTreeMap<String, Value>,
    },
    EnumVariant {
        enum_name: String,
        variant: String,
        fields: BTreeMap<String, Value>,
    },
    Fn {
        params: Vec<String>,
        body: Expr,
        closure: Env,
    },
    BuiltinFn {
        name: String,
        func: fn(&[Value]) -> Result<Value, String>,
    },
    CallbackBuiltin {
        name: String,
    },
    Grid {
        cells: Vec<Vec<Value>>, // rows of columns
        width: usize,
        height: usize,
    },
    Nil,
}

// Wrapper for set elements that implements Ord
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SortableValue {
    Int(i64),
    Str(String),
    Bool(bool),
}

impl PartialOrd for SortableValue {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for SortableValue {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        match (self, other) {
            (SortableValue::Int(a), SortableValue::Int(b)) => a.cmp(b),
            (SortableValue::Str(a), SortableValue::Str(b)) => a.cmp(b),
            (SortableValue::Bool(a), SortableValue::Bool(b)) => a.cmp(b),
            // cross-type ordering for deterministic display
            (SortableValue::Int(_), _) => std::cmp::Ordering::Less,
            (_, SortableValue::Int(_)) => std::cmp::Ordering::Greater,
            (SortableValue::Str(_), _) => std::cmp::Ordering::Less,
            (_, SortableValue::Str(_)) => std::cmp::Ordering::Greater,
        }
    }
}

impl fmt::Display for SortableValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SortableValue::Int(n) => write!(f, "{}", n),
            SortableValue::Str(s) => write!(f, "\"{}\"", s),
            SortableValue::Bool(b) => write!(f, "{}", b),
        }
    }
}

impl Value {
    pub fn to_sortable(&self) -> Option<SortableValue> {
        match self {
            Value::Int(n) => Some(SortableValue::Int(*n)),
            Value::Str(s) => Some(SortableValue::Str(s.clone())),
            Value::Bool(b) => Some(SortableValue::Bool(*b)),
            _ => None,
        }
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Float(a), Value::Float(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::List(a), Value::List(b)) => a == b,
            (Value::Nil, Value::Nil) => true,
            (
                Value::EnumVariant { enum_name: e1, variant: v1, fields: f1 },
                Value::EnumVariant { enum_name: e2, variant: v2, fields: f2 },
            ) => e1 == e2 && v1 == v2 && f1 == f2,
            _ => false,
        }
    }
}

impl Value {
    pub fn is_truthy(&self) -> bool {
        match self {
            Value::Bool(b) => *b,
            Value::Nil => false,
            Value::Int(0) => false,
            _ => true,
        }
    }

    /// Coerce to a list of values: List passes through, String becomes single-char strings.
    pub fn as_list(&self) -> Option<Vec<Value>> {
        match self {
            Value::List(items) => Some(items.clone()),
            Value::Str(s) => Some(s.chars().map(|c| Value::Str(c.to_string())).collect()),
            _ => None,
        }
    }

    /// If all items are single-char strings, rejoin into a String; otherwise return as List.
    pub fn rejoin_chars(items: &[Value]) -> Value {
        let mut s = String::new();
        for item in items {
            match item {
                Value::Str(c) if c.len() == 1 => s.push_str(c),
                _ => return Value::List(items.to_vec()),
            }
        }
        Value::Str(s)
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Int(_) => "Int",
            Value::Float(_) => "Float",
            Value::Str(_) => "String",
            Value::Bool(_) => "Bool",
            Value::List(_) => "List",
            Value::Map(_) => "Object",
            Value::Set(_) => "Set",
            Value::Struct { .. } => "Struct",
            Value::EnumVariant { .. } => "EnumVariant",
            Value::Grid { .. } => "Grid",
            Value::Fn { .. } => "Fn",
            Value::BuiltinFn { .. } => "BuiltinFn",
            Value::CallbackBuiltin { .. } => "BuiltinFn",
            Value::Nil => "Nil",
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Int(n) => write!(f, "{}", n),
            Value::Float(n) => write!(f, "{}", n),
            Value::Str(s) => write!(f, "{}", s),
            Value::Bool(b) => write!(f, "{}", b),
            Value::List(items) => {
                write!(f, "[")?;
                for (i, item) in items.iter().enumerate() {
                    if i > 0 { write!(f, ", ")?; }
                    write!(f, "{}", item)?;
                }
                write!(f, "]")
            }
            Value::Map(entries) => {
                write!(f, "{{")?;
                for (i, (k, v)) in entries.iter().enumerate() {
                    if i > 0 { write!(f, ", ")?; }
                    write!(f, "{}: {}", k, v)?;
                }
                write!(f, "}}")
            }
            Value::Set(items) => {
                write!(f, "{{")?;
                for (i, item) in items.iter().enumerate() {
                    if i > 0 { write!(f, ", ")?; }
                    write!(f, "{}", item)?;
                }
                write!(f, "}}")
            }
            Value::Struct { type_name, fields } => {
                if let Some(name) = type_name {
                    write!(f, "{} ", name)?;
                }
                write!(f, "{{")?;
                for (i, (k, v)) in fields.iter().enumerate() {
                    if i > 0 { write!(f, ", ")?; }
                    write!(f, "{}: {}", k, v)?;
                }
                write!(f, "}}")
            }
            Value::EnumVariant { enum_name, variant, fields } => {
                write!(f, "{}::{}", enum_name, variant)?;
                if !fields.is_empty() {
                    write!(f, " {{ ")?;
                    for (i, (k, v)) in fields.iter().enumerate() {
                        if i > 0 { write!(f, ", ")?; }
                        write!(f, "{}: {}", k, v)?;
                    }
                    write!(f, " }}")?;
                }
                Ok(())
            }
            Value::Grid { cells, width, height } => {
                write!(f, "Grid({}x{})", width, height)?;
                for row in cells {
                    write!(f, "\n  ")?;
                    for cell in row {
                        write!(f, "{} ", cell)?;
                    }
                }
                Ok(())
            }
            Value::Fn { params, .. } => write!(f, "fn({})", params.join(", ")),
            Value::BuiltinFn { name, .. } => write!(f, "<builtin:{}>", name),
            Value::CallbackBuiltin { name } => write!(f, "<builtin:{}>", name),
            Value::Nil => write!(f, "nil"),
        }
    }
}
