//! Shared runtime semantics: diagnostics, arithmetic and iterators.
//!
//! Both the tree-walking interpreter ([`crate::interp`]) and the bytecode
//! virtual machine ([`crate::vm`]) run on top of these helpers, so a
//! program prints the same bytes and reports the same error text no matter
//! which engine executes it. Keeping one copy of the semantics is what
//! makes the two engines interchangeable.

use std::cmp::Ordering;

use crate::error::{NovaError, Pos};
use crate::parser::BinaryOp;
use crate::value::Value;

/// Prefix every runtime error carries, as required by the diagnostics
/// format (see `docs/DECISIONS.md` D24).
pub const RUNTIME_PREFIX: &str = "runtime error: ";

/// Builds a runtime error at `pos`.
pub fn runtime(pos: Pos, message: impl Into<String>) -> NovaError {
    NovaError::new(pos, format!("{RUNTIME_PREFIX}{}", message.into()))
}

/// Applies a non-logical binary operator to two already evaluated values.
pub fn apply_binary(op: BinaryOp, left: Value, right: Value, pos: Pos) -> Result<Value, NovaError> {
    match op {
        BinaryOp::Add => add_values(left, right, pos),
        BinaryOp::Sub => numeric_binary(left, right, pos, '-', i64::checked_sub, |a, b| a - b),
        BinaryOp::Mul => numeric_binary(left, right, pos, '*', i64::checked_mul, |a, b| a * b),
        BinaryOp::Div => divide(left, right, pos),
        BinaryOp::Rem => remainder(left, right, pos),
        BinaryOp::Eq => equality(left, right, pos, false),
        BinaryOp::Ne => equality(left, right, pos, true),
        BinaryOp::Lt => ordering(left, right, pos, Ordering::is_lt),
        BinaryOp::Gt => ordering(left, right, pos, Ordering::is_gt),
        BinaryOp::Le => ordering(left, right, pos, Ordering::is_le),
        BinaryOp::Ge => ordering(left, right, pos, Ordering::is_ge),
        // `and`/`or` short-circuit; they never reach this helper.
        BinaryOp::And | BinaryOp::Or => Ok(Value::None),
    }
}

/// `+`: numeric addition (int/float mixing yields float) or string
/// concatenation.
fn add_values(left: Value, right: Value, pos: Pos) -> Result<Value, NovaError> {
    match (left, right) {
        (Value::Int(a), Value::Int(b)) => a
            .checked_add(b)
            .map(Value::Int)
            .ok_or_else(|| runtime(pos, "integer overflow")),
        (Value::Str(a), Value::Str(b)) => Ok(Value::Str(a + &b)),
        (Value::Int(a), Value::Float(b)) => Ok(Value::Float(a as f64 + b)),
        (Value::Float(a), Value::Int(b)) => Ok(Value::Float(a + b as f64)),
        (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a + b)),
        (a, b) => Err(type_error('+', &a, &b, pos)),
    }
}

/// `-` and `*`: numbers only.
fn numeric_binary(
    left: Value,
    right: Value,
    pos: Pos,
    symbol: char,
    int_op: impl Fn(i64, i64) -> Option<i64>,
    float_op: impl Fn(f64, f64) -> f64,
) -> Result<Value, NovaError> {
    match (left, right) {
        (Value::Int(a), Value::Int(b)) => int_op(a, b)
            .map(Value::Int)
            .ok_or_else(|| runtime(pos, "integer overflow")),
        (Value::Int(a), Value::Float(b)) => Ok(Value::Float(float_op(a as f64, b))),
        (Value::Float(a), Value::Int(b)) => Ok(Value::Float(float_op(a, b as f64))),
        (Value::Float(a), Value::Float(b)) => Ok(Value::Float(float_op(a, b))),
        (a, b) => Err(type_error(symbol, &a, &b, pos)),
    }
}

/// `/`: integer division truncates toward zero, float division is exact.
/// Dividing by zero is an error for both.
fn divide(left: Value, right: Value, pos: Pos) -> Result<Value, NovaError> {
    match (left, right) {
        (Value::Int(a), Value::Int(b)) => {
            if b == 0 {
                return Err(runtime(pos, "division by zero"));
            }
            a.checked_div(b)
                .map(Value::Int)
                .ok_or_else(|| runtime(pos, "integer overflow"))
        }
        (Value::Int(a), Value::Float(b)) => float_divide(a as f64, b, pos),
        (Value::Float(a), Value::Int(b)) => float_divide(a, b as f64, pos),
        (Value::Float(a), Value::Float(b)) => float_divide(a, b, pos),
        (a, b) => Err(type_error('/', &a, &b, pos)),
    }
}

fn float_divide(a: f64, b: f64, pos: Pos) -> Result<Value, NovaError> {
    if b == 0.0 {
        return Err(runtime(pos, "division by zero"));
    }
    Ok(Value::Float(a / b))
}

/// `%`: ints only; the sign follows the dividend.
fn remainder(left: Value, right: Value, pos: Pos) -> Result<Value, NovaError> {
    match (left, right) {
        (Value::Int(a), Value::Int(b)) => {
            if b == 0 {
                return Err(runtime(pos, "modulo by zero"));
            }
            a.checked_rem(b)
                .map(Value::Int)
                .ok_or_else(|| runtime(pos, "integer overflow"))
        }
        (Value::Int(_) | Value::Float(_), Value::Int(_) | Value::Float(_)) => {
            Err(runtime(pos, "'%' is not defined for float"))
        }
        (a, b) => Err(type_error('%', &a, &b, pos)),
    }
}

/// `==` / `!=`: same types compare, and int/float mix numerically.
fn equality(left: Value, right: Value, pos: Pos, negate: bool) -> Result<Value, NovaError> {
    let equal = match (&left, &right) {
        (Value::Int(a), Value::Int(b)) => a == b,
        (Value::Int(a), Value::Float(b)) => *a as f64 == *b,
        (Value::Float(a), Value::Int(b)) => *a == *b as f64,
        (Value::Float(a), Value::Float(b)) => a == b,
        (Value::Str(a), Value::Str(b)) => a == b,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::List(a), Value::List(b)) => *a.borrow() == *b.borrow(),
        (Value::None, Value::None) => true,
        (a, b) => {
            return Err(runtime(
                pos,
                format!("cannot compare {} with {}", a.type_name(), b.type_name()),
            ))
        }
    };
    Ok(Value::Bool(equal != negate))
}

/// `<` `>` `<=` `>=`: numbers (int/float may mix) or strings compare.
fn ordering(
    left: Value,
    right: Value,
    pos: Pos,
    accept: impl Fn(Ordering) -> bool,
) -> Result<Value, NovaError> {
    let order = match (&left, &right) {
        (Value::Int(a), Value::Int(b)) => Some(a.cmp(b)),
        (Value::Int(a), Value::Float(b)) => (*a as f64).partial_cmp(b),
        (Value::Float(a), Value::Int(b)) => a.partial_cmp(&(*b as f64)),
        (Value::Float(a), Value::Float(b)) => a.partial_cmp(b),
        (Value::Str(a), Value::Str(b)) => Some(a.cmp(b)),
        (a, b) => {
            return Err(runtime(
                pos,
                format!("cannot compare {} with {}", a.type_name(), b.type_name()),
            ))
        }
    };
    match order {
        Some(order) => Ok(Value::Bool(accept(order))),
        None => Err(runtime(pos, "cannot order these values")),
    }
}

/// Builds the "cannot apply '<op>' to X and Y" runtime error.
fn type_error(symbol: char, left: &Value, right: &Value, pos: Pos) -> NovaError {
    runtime(
        pos,
        format!(
            "cannot apply '{symbol}' to {} and {}",
            left.type_name(),
            right.type_name()
        ),
    )
}

/// Coerces a value to `bool`, or reports where a bool was expected.
pub fn require_bool(value: Value, pos: Pos, what: &str) -> Result<bool, NovaError> {
    match value {
        Value::Bool(value) => Ok(value),
        other => Err(runtime(
            pos,
            format!("{what} must be bool, found {}", other.type_name()),
        )),
    }
}

/// Unary `-`: negates an int or a float, and rejects every other type.
pub fn negate(value: Value, pos: Pos) -> Result<Value, NovaError> {
    match value {
        Value::Int(n) => n
            .checked_neg()
            .map(Value::Int)
            .ok_or_else(|| runtime(pos, "integer overflow")),
        Value::Float(f) => Ok(Value::Float(-f)),
        other => Err(runtime(pos, format!("cannot negate {}", other.type_name()))),
    }
}

/// Unary `not`: flips a bool, and rejects every other type.
pub fn logical_not(value: Value, pos: Pos) -> Result<Value, NovaError> {
    Ok(Value::Bool(!require_bool(value, pos, "operand of 'not'")?))
}

// --- list support -------------------------------------------------------

/// Reads `container[index]`.
///
/// Only a `list` can be indexed, and only with an `int`. A negative index
/// or one past the end is reported as out of range; negative indexing is
/// not supported.
pub fn index_get(container: &Value, index: &Value, pos: Pos) -> Result<Value, NovaError> {
    let Value::List(items) = container else {
        return Err(runtime(
            pos,
            format!("value of type {} cannot be indexed", container.type_name()),
        ));
    };
    let Value::Int(index) = index else {
        return Err(runtime(
            pos,
            format!("list index must be int, found {}", index.type_name()),
        ));
    };
    let items = items.borrow();
    if *index < 0 || *index as usize >= items.len() {
        return Err(runtime(
            pos,
            format!(
                "list index {} is out of range (length {})",
                index,
                items.len()
            ),
        ));
    }
    Ok(items[*index as usize].clone())
}

/// Writes `container[index] = value`, with the same checks as
/// [`index_get`].
pub fn index_set(
    container: &Value,
    index: &Value,
    value: Value,
    pos: Pos,
) -> Result<(), NovaError> {
    let Value::List(items) = container else {
        return Err(runtime(
            pos,
            format!("value of type {} cannot be indexed", container.type_name()),
        ));
    };
    let Value::Int(index) = index else {
        return Err(runtime(
            pos,
            format!("list index must be int, found {}", index.type_name()),
        ));
    };
    let mut items = items.borrow_mut();
    if *index < 0 || *index as usize >= items.len() {
        return Err(runtime(
            pos,
            format!(
                "list index {} is out of range (length {})",
                index,
                items.len()
            ),
        ));
    }
    items[*index as usize] = value;
    Ok(())
}

/// `len(x)`: the number of items in a `list`, or the number of Unicode
/// scalar values in a `string`.
pub fn length(value: &Value, pos: Pos) -> Result<Value, NovaError> {
    match value {
        Value::List(items) => Ok(Value::Int(items.borrow().len() as i64)),
        Value::Str(text) => Ok(Value::Int(text.chars().count() as i64)),
        other => Err(runtime(
            pos,
            format!(
                "len() expects a list or string, found {}",
                other.type_name()
            ),
        )),
    }
}

/// `push(list, value)`: appends `value` to `list` and returns `none`.
pub fn push(list: &Value, value: Value, pos: Pos) -> Result<Value, NovaError> {
    match list {
        Value::List(items) => {
            items.borrow_mut().push(value);
            Ok(Value::None)
        }
        other => Err(runtime(
            pos,
            format!(
                "push() expects a list as its first argument, found {}",
                other.type_name()
            ),
        )),
    }
}

// --- iterable support (`range`) -----------------------------------------

/// Lowest accepted argument count of `range`.
pub const MIN_ARGS: usize = 1;
/// Highest accepted argument count of `range`.
pub const MAX_ARGS: usize = 3;

/// A half-open arithmetic progression of ints: `start, start+step, …`
/// while the value stays strictly below (or above, for a negative step)
/// `end`.
#[derive(Debug, Clone)]
pub struct IntRange {
    next: i64,
    end: i64,
    step: i64,
}

impl IntRange {
    pub fn new(start: i64, end: i64, step: i64) -> Self {
        Self {
            next: start,
            end,
            step,
        }
    }

    /// Yields the next value, or `None` once the range is exhausted.
    pub fn next_value(&mut self) -> Option<i64> {
        if self.step > 0 {
            if self.next >= self.end {
                return None;
            }
        } else if self.next <= self.end {
            return None;
        }
        let value = self.next;
        self.next = self.next.wrapping_add(self.step);
        Some(value)
    }
}

/// Builds an [`IntRange`] from already evaluated `range(...)` arguments.
pub fn range_from_args(args: &[Value], pos: Pos) -> Result<IntRange, NovaError> {
    if args.len() < MIN_ARGS || args.len() > MAX_ARGS {
        return Err(NovaError::new(
            pos,
            format!("range() expects 1 to 3 arguments, found {}", args.len()),
        ));
    }
    let mut numbers = Vec::with_capacity(args.len());
    for arg in args {
        match arg {
            Value::Int(n) => numbers.push(*n),
            other => {
                return Err(NovaError::new(
                    pos,
                    format!("range() expects int arguments, found {}", other.type_name()),
                ))
            }
        }
    }
    let (start, end, step) = match numbers.as_slice() {
        [end] => (0, *end, 1),
        [start, end] => (*start, *end, 1),
        [start, end, step] => (*start, *end, *step),
        _ => return Err(NovaError::new(pos, "range() expects 1 to 3 arguments")),
    };
    if step == 0 {
        return Err(NovaError::new(pos, "range() step cannot be zero"));
    }
    Ok(IntRange::new(start, end, step))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos() -> Pos {
        Pos::new(1, 1)
    }

    fn collect(args: &[Value]) -> Vec<i64> {
        let mut range = range_from_args(args, pos()).expect("range should build");
        let mut out = Vec::new();
        while let Some(value) = range.next_value() {
            out.push(value);
            assert!(out.len() < 10_000, "range should terminate");
        }
        out
    }

    #[test]
    fn one_argument_starts_at_zero() {
        assert_eq!(collect(&[Value::Int(4)]), vec![0, 1, 2, 3]);
    }

    #[test]
    fn two_arguments_are_start_and_end() {
        assert_eq!(collect(&[Value::Int(2), Value::Int(5)]), vec![2, 3, 4]);
    }

    #[test]
    fn three_arguments_add_a_step() {
        assert_eq!(
            collect(&[Value::Int(0), Value::Int(10), Value::Int(3)]),
            vec![0, 3, 6, 9]
        );
    }

    #[test]
    fn negative_step_counts_down() {
        assert_eq!(
            collect(&[Value::Int(5), Value::Int(0), Value::Int(-2)]),
            vec![5, 3, 1]
        );
    }

    #[test]
    fn zero_step_is_rejected() {
        let err = range_from_args(&[Value::Int(0), Value::Int(3), Value::Int(0)], pos())
            .expect_err("zero step must fail");
        assert_eq!(err.msg, "range() step cannot be zero");
    }

    #[test]
    fn non_int_argument_is_rejected() {
        let err = range_from_args(&[Value::Float(1.5)], pos()).expect_err("float must fail");
        assert_eq!(err.msg, "range() expects int arguments, found float");
    }

    // --- lists ---------------------------------------------------------

    fn list(items: &[i64]) -> Value {
        Value::list(items.iter().map(|n| Value::Int(*n)).collect())
    }

    #[test]
    fn index_get_reads_a_list_item() {
        assert_eq!(
            index_get(&list(&[10, 20, 30]), &Value::Int(1), pos()).unwrap(),
            Value::Int(20)
        );
    }

    #[test]
    fn index_get_rejects_a_non_int_index() {
        let err = index_get(&list(&[1]), &Value::Str("x".into()), pos()).unwrap_err();
        assert_eq!(
            err.msg,
            "runtime error: list index must be int, found string"
        );
    }

    #[test]
    fn index_get_rejects_a_non_list_container() {
        let err = index_get(&Value::Int(1), &Value::Int(0), pos()).unwrap_err();
        assert_eq!(
            err.msg,
            "runtime error: value of type int cannot be indexed"
        );
    }

    #[test]
    fn index_get_reports_out_of_range() {
        let err = index_get(&list(&[1, 2]), &Value::Int(5), pos()).unwrap_err();
        assert_eq!(
            err.msg,
            "runtime error: list index 5 is out of range (length 2)"
        );
        let err = index_get(&list(&[1, 2]), &Value::Int(-1), pos()).unwrap_err();
        assert_eq!(
            err.msg,
            "runtime error: list index -1 is out of range (length 2)"
        );
    }

    #[test]
    fn index_set_writes_a_list_item() {
        let list = list(&[1, 2, 3]);
        index_set(&list, &Value::Int(1), Value::Int(9), pos()).unwrap();
        assert_eq!(list.to_string(), "[1, 9, 3]");
    }

    #[test]
    fn index_set_rejects_bad_index_and_container() {
        let err = index_set(&list(&[1]), &Value::Int(3), Value::Int(0), pos()).unwrap_err();
        assert_eq!(
            err.msg,
            "runtime error: list index 3 is out of range (length 1)"
        );
        let err = index_set(&Value::Bool(true), &Value::Int(0), Value::Int(0), pos()).unwrap_err();
        assert_eq!(
            err.msg,
            "runtime error: value of type bool cannot be indexed"
        );
    }

    #[test]
    fn length_counts_list_items_and_string_characters() {
        assert_eq!(length(&list(&[1, 2, 3]), pos()).unwrap(), Value::Int(3));
        assert_eq!(length(&Value::list(vec![]), pos()).unwrap(), Value::Int(0));
        assert_eq!(
            length(&Value::Str("нова".into()), pos()).unwrap(),
            Value::Int(4)
        );
    }

    #[test]
    fn length_rejects_other_types() {
        let err = length(&Value::Int(1), pos()).unwrap_err();
        assert_eq!(
            err.msg,
            "runtime error: len() expects a list or string, found int"
        );
    }

    #[test]
    fn push_appends_and_returns_none() {
        let list = list(&[1]);
        let result = push(&list, Value::Int(2), pos()).unwrap();
        assert_eq!(result, Value::None);
        assert_eq!(list.to_string(), "[1, 2]");
    }

    #[test]
    fn push_rejects_a_non_list_first_argument() {
        let err = push(&Value::Int(1), Value::Int(2), pos()).unwrap_err();
        assert_eq!(
            err.msg,
            "runtime error: push() expects a list as its first argument, found int"
        );
    }

    #[test]
    fn lists_compare_equally_by_contents() {
        assert_eq!(
            equality(list(&[1, 2]), list(&[1, 2]), pos(), false).unwrap(),
            Value::Bool(true)
        );
        let err = ordering(list(&[1]), list(&[2]), pos(), Ordering::is_lt).unwrap_err();
        assert_eq!(err.msg, "runtime error: cannot compare list with list");
    }
}
