//! Environments and control-flow signals for the Nova interpreter.
//!
//! A variable lives either in the global scope or in a local block scope
//! (`when`, `each`, `while`, `craft` bodies). Lookups walk from the
//! innermost scope outwards and finally fall back to the globals, which is
//! what makes a `craft` body see global names but not its caller's locals
//! (see `docs/DECISIONS.md` D7).

use std::collections::HashMap;
use std::rc::Rc;

use crate::parser::FuncDecl;

use super::value::Value;

/// A bound name: its value and whether it may be reassigned.
#[derive(Debug, Clone, PartialEq)]
pub struct Slot {
    pub value: Value,
    pub mutable: bool,
}

/// Runs to completion, or asks the enclosing construct to change the flow
/// of control. `stop`/`next`/`yield` are values, not panics (see
/// `docs/DECISIONS.md` D21).
#[derive(Debug, Clone, PartialEq)]
pub enum Flow {
    /// Fell off the end of the block.
    Normal,
    /// `stop`: leave the innermost loop.
    Stop,
    /// `next`: begin the next iteration of the innermost loop.
    Next,
    /// `yield`: return this value from the enclosing `craft`.
    Yield(Value),
}

/// Why an assignment failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignError {
    /// No binding with that name is visible.
    Unknown,
    /// The binding was declared with `core`.
    Immutable,
}

/// Scope stack, globals, and the table of user-defined functions.
#[derive(Debug, Default)]
pub struct Env {
    globals: HashMap<String, Slot>,
    funcs: HashMap<String, Rc<FuncDecl>>,
    scopes: Vec<HashMap<String, Slot>>,
}

impl Env {
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens a fresh local scope.
    pub fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    /// Closes the innermost local scope.
    pub fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    /// Declares `name` in the innermost scope, or globally when no local
    /// scope is open.
    pub fn declare(&mut self, name: &str, value: Value, mutable: bool) {
        let slot = Slot { value, mutable };
        match self.scopes.last_mut() {
            Some(scope) => {
                scope.insert(name.to_string(), slot);
            }
            None => {
                self.globals.insert(name.to_string(), slot);
            }
        }
    }

    /// Finds a visible binding: local scopes first, then globals.
    pub fn lookup(&self, name: &str) -> Option<&Slot> {
        for scope in self.scopes.iter().rev() {
            if let Some(slot) = scope.get(name) {
                return Some(slot);
            }
        }
        self.globals.get(name)
    }

    /// Reassigns an existing binding.
    pub fn assign(&mut self, name: &str, value: Value) -> Result<(), AssignError> {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(slot) = scope.get_mut(name) {
                if !slot.mutable {
                    return Err(AssignError::Immutable);
                }
                slot.value = value;
                return Ok(());
            }
        }
        match self.globals.get_mut(name) {
            Some(slot) if slot.mutable => {
                slot.value = value;
                Ok(())
            }
            Some(_) => Err(AssignError::Immutable),
            None => Err(AssignError::Unknown),
        }
    }

    /// Registers a `craft` definition, replacing any earlier one.
    pub fn define_fn(&mut self, decl: FuncDecl) {
        self.funcs.insert(decl.name.clone(), Rc::new(decl));
    }

    /// Looks a function up by name.
    pub fn function(&self, name: &str) -> Option<Rc<FuncDecl>> {
        self.funcs.get(name).cloned()
    }

    /// Detaches the local scope stack so a function call can run with a
    /// fresh one that only contains its parameters.
    pub fn take_scopes(&mut self) -> Vec<HashMap<String, Slot>> {
        std::mem::take(&mut self.scopes)
    }

    /// Restores the scope stack saved by [`Env::take_scopes`].
    pub fn restore_scopes(&mut self, scopes: Vec<HashMap<String, Slot>>) {
        self.scopes = scopes;
    }
}
