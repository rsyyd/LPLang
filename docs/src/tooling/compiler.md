# Compiler

The `lp` binary drives the Rust compiler.

```bash
lp check file.lp      # Parse and type-check
lp run file.lp        # Execute with the Stage 0 interpreter
lp fmt file.lp        # Format in place (or a directory)
lp fmt --check dir/   # Exit nonzero when files need formatting
lp build file.lp      # Compile the native subset to a binary
```

`lp check` resolves imports (same directory, then the repository's `std/`
directory) before checking, and prints type errors with the same messages as
the Python checker.

`lp run` compiles the Stage 0 subset to bytecode and executes it on a
stack-machine VM. `spawn` runs tasks on real threads and `await` blocks until
they finish. `lp run --tree file.lp` selects the older tree-walk interpreter
instead.

`lp build` emits C for the native subset (integers, floats, bools, strings,
arithmetic, `if`/`else`, `while`, functions, `println`) and compiles it with
`cc`, `gcc`, or `clang`. Imports and unsupported constructs fail with a
clear error.

`lp compile file.lp` compiles a file to a `.lpbc` JSON document, which `lp run
file.lpbc` loads and executes without recompiling. The serialized form covers
code, constants (including match patterns and closure bodies), functions, and
inherent methods.

Backends other than `native` and bytecode (WASM, JS) are not implemented yet.
