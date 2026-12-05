# Security

LPLang is pre-alpha. This page lists the runtime properties that are tested,
and the ones that are not. No language or runtime is bug-free, and this one
does not claim to be.

## Tested guarantees

- **No panics on arbitrary input.** A deterministic fuzz test drives thousands
  of random byte strings through the Rust lexer and parser, and a subprocess
  fuzz test does the same for the Python frontend. Every input either parses
  or produces diagnostics.
- **No hangs on malformed input.** Parser recovery advances on every failed
  statement, so a malformed block cannot spin forever. This is covered by
  dedicated regression tests in both implementations.
- **Integer overflow is an error, not a wrap.** `int` arithmetic is checked:
  `9223372036854775807 + 1` fails with `integer overflow` instead of wrapping
  silently or panicking.
- **Task failures are contained.** A spawned task that fails (including a Rust
  panic) marks its handle as failed, and `await` raises the failure instead of
  hanging or aborting the process.
- **VM stack underflow is an error.** The bytecode VM reports `stack
  underflow` as a runtime error instead of panicking.
- **No `unsafe` code in the compiler and CLI.** The `vm` crate also denies
  `unsafe` outside the GC scaffold, which is the only place raw pointers are
  allowed and is not part of the runtime path.

- **Native binaries enforce the same recursion limit as the interpreters.**
  `lp build` emits a depth guard, so deep recursion fails with `maximum
  recursion depth exceeded` instead of overflowing the stack.
- **Out-of-range integer literals are rejected at parse time.** Values larger
  than a 64-bit signed int produce a diagnostic instead of wrapping.

## What is not guaranteed

- **Sandboxing.** LPLang programs can read files and call the host C compiler
  during `lp build`. There is no sandbox or permission model.
- **Proof of correctness.** The runtime is validated by tests, not by formal
  verification.
