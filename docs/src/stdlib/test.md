# Testing

> **Status: design target.** This page describes features that are not
> implemented in the Stage 0 subset yet. See [Status](../intro/status.md)
> for what works today.


```lp
//[test]
fn test_addition() {
    assert_eq!(add(2, 3), 5);
}

fn run_tests() {
    // Runs all #[test] functions
}
```