# Memory Model

> **Status: design target.** This page describes features that are not
> implemented in the Stage 0 subset yet. See [Status](../intro/status.md)
> for what works today.


LPLang uses **ARC (Atomic Reference Counting)** with a **cycle detector**.

- No GC pauses — deterministic drop
- No borrow checker — familiar for Python/JS devs
- Cycle detector runs incrementally (epoch-based)
- Escape hatch: `unsafe { ... }` for FFI