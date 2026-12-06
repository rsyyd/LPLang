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

## Permission model

The runtime enforces these boundaries, and they are covered by tests:

- **Imports are confined.** Module names are identifiers, so they cannot
  contain `/`, `\`, or `..`. An import only resolves to `name.lp` in the
  importing file's directory or in the configured standard-library directory.
- **The standard-library directory is explicit.** `LPLANG_STD` overrides it;
  otherwise the loader searches the repository's `std/` by walking up from the
  working directory and the executable's directory. A missing module fails
  with a clear error instead of silently falling back to arbitrary files.
- **File writes happen only on explicit invocation.** `lp fmt` writes when you
  ask it to format (not with `--check`), and `lp build` writes the generated
  `.c` file and binary in the working directory and runs the host C compiler.
- **No arbitrary code execution from data.** Programs cannot evaluate strings
  as code, open network connections, or read arbitrary filesystem paths.

What this is not: a full capability sandbox with OS-level isolation. Programs
can still read any `.lp` file next to the entry file, and the toolchain runs
the host C compiler when you ask it to build.

## What is not guaranteed

- **Proof of correctness.** The runtime is validated by tests, not by formal
  verification.
