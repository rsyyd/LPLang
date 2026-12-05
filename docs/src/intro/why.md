# Why LPLang?

> **Status: design target.** This page describes features that are not
> implemented in the Stage 0 subset yet. See [Status](../intro/status.md)
> for what works today.


LPLang is a pragmatic programming language designed for developers who want:

- **Familiar syntax** — Python-like with Rust-style types
- **No GC pauses** — ARC + cycle detector for deterministic memory
- **Structured concurrency** — Nurseries instead of goroutines
- **Gradual typing** — Types when you want them, dynamic when you don't
- **Batteries included** — HTTP, JSON, crypto in stdlib