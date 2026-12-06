# LPLang

LPLang is a small programming language and compiler. The working toolchain is
written in Rust: it parses and type-checks programs, runs them on a bytecode
VM, formats source, and builds native binaries through C. A Python
implementation of the same Stage 0 subset lives in `compiler/` for comparison.

[![CI](https://github.com/rsyyd/LPLang/workflows/CI/badge.svg)](https://github.com/rsyyd/LPLang/actions)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)

## Status

LPLang is pre-alpha. The repository contains two implementations:

- `compiler/src/` plus `vm/`, `cli/`, and `fmt/` are the Rust toolchain. It
  parses, type-checks, runs, formats, and builds the current subset.
- `compiler/*.py` is the Python Stage 0 reference. It runs the same examples
  and is used to compare behavior and output.

## Quickstart

```bash
git clone https://github.com/rsyyd/LPLang.git
cd LPLang

# Rust toolchain (stable)
cargo build --release
./target/release/lp run examples/hello.lp
./target/release/lp check examples/01_basics.lp

# Python reference implementation (needs Python 3.11+)
python3 tools/lp run examples/hello.lp
python3 tools/lp check examples/01_basics.lp
python3 -m unittest discover -s tests
```

`lp build` compiles a small subset to a native binary through C. It needs
`cc`, `gcc`, or `clang` on `PATH`:

```bash
lp build examples/07_native.lp
./07_native
```

## What works today

The Stage 0 interpreter supports:

- functions, recursion, `let`, and `var`
- integers, floats, strings, booleans, lists, and tuples
- structs and field access
- enums, `match`, and exhaustiveness checks
- generic functions and structs
- `for ... in`, ranges, and `while`
- `Result`, `Option`, and the `?` operator
- `async`, `await`, and `spawn` backed by threads
- closures with lexical capture (`|x| expr`, `|| expr`)
- imports from the same directory and from `std/`

`examples/` contains runnable programs. `examples/future/` contains design
targets that need features which are not implemented yet.

## Example

```lp
fn add(a: int, b: int) -> int {
    return a + b
}

println("2 + 3 =", add(2, 3))
```

Output:

```text
2 + 3 = 5
```

## Project layout

```text
compiler/          Python Stage 0 compiler and Rust scaffold
compiler/src/      Rust workspace: compiler, vm, stdlib, fmt
tools/lp           Python CLI used by the examples
examples/          runnable Stage 0 programs
examples/future/   design targets that need unimplemented features
docs/              mdBook documentation
tests/             Python unittest suite
```

## Rust compiler

The Rust workspace builds a binary named `lp`. It lexes and parses every
example, and `lp run` executes them on a bytecode VM whose semantics mirror
the Python Stage 0 runtime (`--tree` selects the tree-walk interpreter).

```bash
cargo build --release
./target/release/lp run examples/hello.lp
./target/release/lp check examples/01_basics.lp
```

Limits of the Rust toolchain: `lp check` type-checks with the same rules as
the Python checker, but the resolver is still a stub. `spawn` runs each task
on its own thread. Strings and lists have builtin methods (`upper`, `lower`,
`trim`, `contains`, `starts_with`, `ends_with`, `split`, `push`/`append`).

| Part | State |
|------|-------|
| Python Stage 0 interpreter | Works for the examples |
| Rust Stage 0 runtime | Bytecode VM + tree-walk (`--tree`) |
| Rust type checker | Minimal, mirrors the Python checker |
| Native backend (`lp build`) | Rust, small subset |
| Rust lexer, parser, bytecode compiler, AST, HIR | Present |
| Rust resolver | Stub |
| Formatter (`lp fmt`) | Works, line-based |
| LSP, package manager | Stubs |

## Goals

The long-term design:

- syntax close to Python and Rust
- gradual typing, with static checks where types are written
- deterministic memory management through ARC plus a cycle detector, not a
  tracing GC
- structured concurrency through nurseries
- comptime metaprogramming
- a standard library with HTTP, JSON, crypto, and other common tools
- tooling as part of the language: formatter, test runner, LSP, package manager

These are goals. Most of them are not implemented yet.

## Contributing

The project is maintained by one person. Open an issue or discussion if you
want to talk about the language or the compiler.

## License

MIT. See [LICENSE](LICENSE).
