use std::collections::HashMap;

use crate::error::SlopError;
use crate::value::Value;

#[derive(Debug, Clone)]
struct Binding {
    value: Value,
    mutable: bool,
}

#[derive(Debug, Clone)]
pub struct Env {
    bindings: HashMap<String, Binding>,
    parent: Option<Box<Env>>,
}

impl Env {
    pub fn new() -> Self {
        Env {
            bindings: HashMap::new(),
            parent: None,
        }
    }

    pub fn with_parent(parent: Env) -> Self {
        Env {
            bindings: HashMap::new(),
            parent: Some(Box::new(parent)),
        }
    }

    pub fn get(&self, name: &str) -> Result<&Value, SlopError> {
        if let Some(binding) = self.bindings.get(name) {
            Ok(&binding.value)
        } else if let Some(parent) = &self.parent {
            parent.get(name)
        } else {
            Err(SlopError::Runtime(format!("undefined variable '{}'", name)))
        }
    }

    pub fn define(&mut self, name: String, value: Value, mutable: bool) {
        self.bindings.insert(name, Binding { value, mutable });
    }

    pub fn assign(&mut self, name: &str, value: Value) -> Result<(), SlopError> {
        if let Some(binding) = self.bindings.get_mut(name) {
            if !binding.mutable {
                return Err(SlopError::Runtime(format!(
                    "cannot assign to immutable variable '{}'",
                    name
                )));
            }
            binding.value = value;
            Ok(())
        } else if let Some(parent) = &mut self.parent {
            parent.assign(name, value)
        } else {
            Err(SlopError::Runtime(format!("undefined variable '{}'", name)))
        }
    }

    pub fn into_parent(self) -> Option<Env> {
        self.parent.map(|p| *p)
    }
}
