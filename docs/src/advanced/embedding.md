# Embedding LPLang

> **Status: design target.** This page describes features that are not
> implemented in the Stage 0 subset yet. See [Status](../intro/status.md)
> for what works today.


```rust
use lplang_compiler::Compiler;

let compiler = Compiler::new();
let hir = compiler.check("main.lp")?;
```