# Compiler Internals

> **Status: design target.** This page describes features that are not
> implemented in the Stage 0 subset yet. See [Status](../intro/status.md)
> for what works today.


Pipeline: Source → Lexer → Parser → AST → Resolver → HIR → Typecheck → MIR → Codegen