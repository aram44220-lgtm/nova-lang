//! Built-in iterable support (`range`).
//!
//! `range` is not a first-class value: the MVP value set is fixed at
//! `int/float/bool/string/none`, so `range(...)` is only recognised as the
//! iterable of an `each` statement (see `docs/DECISIONS.md` D22).

use crate::error::{NovaError, Pos};

use super::value::Value;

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
    use crate::error::Pos;

    fn pos() -> Pos {
        Pos::new(1, 1)
    }

    fn collect(args: &[Value], from: i64, to_exclusive: i64, step: i64) -> Vec<i64> {
        let mut range = range_from_args(args, pos()).expect("range should build");
        let mut out = Vec::new();
        while let Some(value) = range.next_value() {
            out.push(value);
            assert!(out.len() < 10_000, "range {from}..{to_exclusive} by {step}");
        }
        out
    }

    #[test]
    fn one_argument_starts_at_zero() {
        assert_eq!(collect(&[Value::Int(4)], 0, 4, 1), vec![0, 1, 2, 3]);
    }

    #[test]
    fn two_arguments_are_start_and_end() {
        assert_eq!(
            collect(&[Value::Int(2), Value::Int(5)], 2, 5, 1),
            vec![2, 3, 4]
        );
    }

    #[test]
    fn three_arguments_add_a_step() {
        assert_eq!(
            collect(&[Value::Int(0), Value::Int(10), Value::Int(3)], 0, 10, 3),
            vec![0, 3, 6, 9]
        );
    }

    #[test]
    fn negative_step_counts_down() {
        assert_eq!(
            collect(&[Value::Int(5), Value::Int(0), Value::Int(-2)], 5, 0, -2),
            vec![5, 3, 1]
        );
    }

    #[test]
    fn empty_range_yields_nothing() {
        assert!(collect(&[Value::Int(0)], 0, 0, 1).is_empty());
        assert!(collect(&[Value::Int(3), Value::Int(1)], 3, 1, 1).is_empty());
    }

    #[test]
    fn zero_step_is_rejected() {
        let err = range_from_args(&[Value::Int(0), Value::Int(3), Value::Int(0)], pos())
            .expect_err("zero step must fail");
        assert_eq!(err.msg, "range() step cannot be zero");
    }

    #[test]
    fn non_int_argument_is_rejected() {
        let err = range_from_args(&[Value::Float(1.0)], pos()).expect_err("float must fail");
        assert_eq!(err.msg, "range() expects int arguments, found float");
    }

    #[test]
    fn wrong_argument_count_is_rejected() {
        let err = range_from_args(&[], pos()).expect_err("no args must fail");
        assert_eq!(err.msg, "range() expects 1 to 3 arguments, found 0");
    }
}
