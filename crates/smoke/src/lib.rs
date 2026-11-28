//! Minimal smoke-test library for the Catalysta workspace.
//!
//! This module contains one trivial, deterministic unit test. Its purpose is
//! to prove that the test infrastructure (`cargo test`) runs against the
//! pinned toolchain. It is intentionally isolated and carries no product
//! logic.

/// A trivial pure function used only to exercise the test pipeline.
pub fn add(a: i64, b: i64) -> i64 {
    a + b
}

#[cfg(test)]
mod tests {
    use super::add;

    #[test]
    fn add_positive_numbers() {
        assert_eq!(add(2, 3), 5);
    }

    #[test]
    fn add_negative_numbers() {
        assert_eq!(add(-2, -3), -5);
    }

    #[test]
    fn add_zero() {
        assert_eq!(add(0, 0), 0);
    }
}
