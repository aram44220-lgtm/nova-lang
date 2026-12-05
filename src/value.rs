//! Runtime values shared by every engine.
//!
//! The tree-walking interpreter and the bytecode virtual machine both use
//! this value set, so `echo` prints exactly the same text and every type
//! error names the same type.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::parser::TypeName;

/// A value produced during execution.
///
/// The set is deliberately small (see `docs/DECISIONS.md`): `None` is the
/// result of a function that returns nothing (D7). A `list` is a shared,
/// mutable vector so that `push` and indexed assignment are visible
/// through every reference to the same list.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(String),
    List(Rc<RefCell<Vec<Value>>>),
    None,
}

impl Value {
    /// Builds a fresh `list` value from its items.
    pub fn list(items: Vec<Value>) -> Self {
        Value::List(Rc::new(RefCell::new(items)))
    }

    /// Name of the value's type, as used in diagnostics.
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Int(_) => "int",
            Value::Float(_) => "float",
            Value::Bool(_) => "bool",
            Value::Str(_) => "string",
            Value::List(_) => "list",
            Value::None => "none",
        }
    }

    /// True when the value's type is exactly `ty`.
    pub fn matches_type(&self, ty: TypeName) -> bool {
        matches!(
            (self, ty),
            (Value::Int(_), TypeName::Int)
                | (Value::Float(_), TypeName::Float)
                | (Value::Bool(_), TypeName::Bool)
                | (Value::Str(_), TypeName::String)
                | (Value::List(_), TypeName::List)
        )
    }

    /// True for `int` and `float`, the two types the arithmetic operators
    /// treat numerically.
    pub fn is_number(&self) -> bool {
        matches!(self, Value::Int(_) | Value::Float(_))
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Int(value) => write!(f, "{value}"),
            Value::Float(value) => f.write_str(&format_float(*value)),
            Value::Bool(value) => f.write_str(if *value { "true" } else { "false" }),
            Value::Str(value) => f.write_str(value),
            Value::List(items) => {
                f.write_str("[")?;
                for (index, item) in items.borrow().iter().enumerate() {
                    if index > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{item}")?;
                }
                f.write_str("]")
            }
            Value::None => f.write_str("none"),
        }
    }
}

/// Formats a float the way `echo` prints it.
///
/// Whole values keep a `.0` so that `6.0 / 2.0` prints as `3.0` rather
/// than `3`, which would be indistinguishable from an `int`.
pub fn format_float(value: f64) -> String {
    let text = value.to_string();
    if value.is_finite() && !text.contains('.') && !text.contains('e') && !text.contains('E') {
        format!("{text}.0")
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_names_are_the_language_spelling() {
        assert_eq!(Value::Int(1).type_name(), "int");
        assert_eq!(Value::Float(1.0).type_name(), "float");
        assert_eq!(Value::Bool(true).type_name(), "bool");
        assert_eq!(Value::Str("x".into()).type_name(), "string");
        assert_eq!(Value::None.type_name(), "none");
    }

    #[test]
    fn matches_type_is_exact() {
        assert!(Value::Int(1).matches_type(TypeName::Int));
        assert!(!Value::Int(1).matches_type(TypeName::Float));
        assert!(!Value::None.matches_type(TypeName::Int));
    }

    #[test]
    fn only_int_and_float_are_numbers() {
        assert!(Value::Int(1).is_number());
        assert!(Value::Float(1.0).is_number());
        assert!(!Value::Bool(true).is_number());
        assert!(!Value::Str("1".into()).is_number());
        assert!(!Value::list(vec![Value::Int(1)]).is_number());
        assert!(!Value::None.is_number());
    }

    #[test]
    fn lists_report_and_match_their_type() {
        let list = Value::list(vec![Value::Int(1)]);
        assert_eq!(list.type_name(), "list");
        assert!(list.matches_type(TypeName::List));
        assert!(!list.matches_type(TypeName::Int));
    }

    #[test]
    fn lists_print_like_source_without_string_quotes() {
        assert_eq!(Value::list(vec![]).to_string(), "[]");
        assert_eq!(
            Value::list(vec![Value::Int(1), Value::Int(2)]).to_string(),
            "[1, 2]"
        );
        assert_eq!(
            Value::list(vec![Value::Str("a".into()), Value::Int(1)]).to_string(),
            "[a, 1]"
        );
        assert_eq!(
            Value::list(vec![
                Value::list(vec![Value::Int(1)]),
                Value::list(vec![Value::Int(2)]),
            ])
            .to_string(),
            "[[1], [2]]"
        );
    }

    #[test]
    fn lists_compare_by_deep_contents() {
        let a = Value::list(vec![Value::Int(1), Value::Int(2)]);
        let b = Value::list(vec![Value::Int(1), Value::Int(2)]);
        let c = Value::list(vec![Value::Int(2), Value::Int(1)]);
        assert_eq!(a, b);
        assert_ne!(a, c);
        // Comparing a list with itself must not panic on the borrow.
        assert_eq!(a, a.clone());
    }

    #[test]
    fn display_uses_source_like_spelling() {
        assert_eq!(Value::Int(42).to_string(), "42");
        assert_eq!(Value::Bool(true).to_string(), "true");
        assert_eq!(Value::Bool(false).to_string(), "false");
        assert_eq!(Value::Str("hi".into()).to_string(), "hi");
        assert_eq!(Value::None.to_string(), "none");
    }

    #[test]
    fn whole_floats_keep_a_fractional_part() {
        assert_eq!(Value::Float(3.0).to_string(), "3.0");
        assert_eq!(Value::Float(0.5).to_string(), "0.5");
        assert_eq!(Value::Float(-2.0).to_string(), "-2.0");
    }
}
