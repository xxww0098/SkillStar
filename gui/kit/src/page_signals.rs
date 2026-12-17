//! 比较页面展示所需的状态，避免无关更新触发重绘。

use std::collections::HashSet;
use std::hash::Hash;

/// 行投影按身份与次序比较（TS `sameElements`）。
pub fn same_elements<T: PartialEq>(a: &[T], b: &[T]) -> bool {
    a == b
}

/// `string[] | null` 的相等（TS `stringArraysEqual`）：两者都是 null 才相等。
pub fn string_arrays_equal(a: Option<&[String]>, b: Option<&[String]>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

/// 集合投影按成员比较，不看顺序（TS `setsEqual`）。
pub fn sets_equal<T: Eq + Hash>(a: &HashSet<T>, b: &HashSet<T>) -> bool {
    a == b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_compare_identity_and_order() {
        #[derive(Debug, PartialEq)]
        struct Row {
            id: &'static str,
        }
        let a = Row { id: "a" };
        let b = Row { id: "b" };
        assert!(same_elements(std::slice::from_ref(&a), std::slice::from_ref(&a)));
        assert!(!same_elements(&[&a, &b], &[&b, &a]));
    }

    #[test]
    fn null_and_empty_string_arrays_are_not_equal() {
        assert!(!string_arrays_equal(None, Some(&[])));
        assert!(string_arrays_equal(None, None));
        assert!(string_arrays_equal(Some(&["a".into()]), Some(&["a".into()])));
        assert!(!string_arrays_equal(Some(&["a".into()]), Some(&["b".into()])));
    }

    #[test]
    fn sets_compare_membership_not_order() {
        let a: HashSet<&str> = ["a", "b"].into_iter().collect();
        let b: HashSet<&str> = ["b", "a"].into_iter().collect();
        let c: HashSet<&str> = ["a"].into_iter().collect();
        assert!(sets_equal(&a, &b));
        assert!(!sets_equal(&a, &c));
    }
}
