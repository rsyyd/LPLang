# Why LPLang?

> **Status: design target.** This page describes features that are not
> implemented in the Stage 0 subset yet. See [Status](../intro/status.md)
> for what works today.


LPLang is a pragmatic programming language designed for developers who want:

- Python-like syntax with Rust-style type annotations
- Deterministic memory through ARC plus a cycle detector, without a tracing GC
- Structured concurrency through nurseries rather than bare threads
- Types where they help, dynamic behavior where they do not
- HTTP, JSON, and crypto in the standard library

These are the project's goals, not its current feature list. The status page
tracks what is implemented.