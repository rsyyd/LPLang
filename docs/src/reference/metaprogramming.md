# Metaprogramming

> **Status: design target.** This page describes features that are not
> implemented in the Stage 0 subset yet. See [Status](../intro/status.md)
> for what works today.


## Comptime
Code that runs at compile time:

```lp
comptime {
    const TABLE: [u8; 256] = generate_lookup_table();
}
```

## Proc Macros
Custom derive macros for code generation.