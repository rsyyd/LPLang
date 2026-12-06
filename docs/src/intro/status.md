# Status

LPLang is pre-alpha. This page describes what runs today so the rest of the
book does not promise more than the code delivers.

## Two implementations

The repository holds two codebases:

- `compiler/*.py` is the Stage 0 interpreter. It parses, type-checks, and runs
  the examples in `examples/`. It is the reference for the current subset.
- `compiler/src/` is the Rust compiler. Its lexer and parser handle every
  Stage 0 example, the type checker mirrors the Python checker, and `vm/`
  compiles the programs to bytecode and executes them on a stack-machine VM
  (`lp run --tree` selects the older tree-walk interpreter). The resolver is
  still a stub.

The `tools/lp` command uses the Python implementation. The Rust `lp` binary
parses and runs the same files.

## Supported by the Stage 0 interpreter

- functions, recursion, `let`, and `var`
- integers, floats, strings, booleans, lists, and tuples
- structs and field access
- enums, `match`, and exhaustiveness checks
- generic functions and generic structs
- `for ... in`, ranges, and `while`
- `Result`, `Option`, and the `?` operator
- `async`, `await`, and `spawn`, backed by threads
- closures with lexical capture (`|x| expr`, `|| expr`)
- imports from the same directory and from `std/`

## Not implemented

The book also describes ARC memory management, cycle detection, nurseries,
comptime, WebAssembly and JavaScript output, Cranelift AOT compilation, a
package manager, and a language server. These are design goals. They are not
part of the working subset, and the Rust crates that would host them are
stubs.

`examples/future/` contains programs that depend on missing features. They are
kept as design targets and are not expected to pass `lp check`.

## Rust runtime limits

The Rust runtime mirrors the Python Stage 0 runtime. `spawn` runs each task
on its own thread and `await` blocks until it finishes. Closures run as
first-class functions with lexical capture. Method calls on strings and lists
work: `upper`, `lower`, `trim`, `contains`, `starts_with`, `ends_with`,
`split`, `append`/`push`. Inherent methods on structs work too:

```lp
impl Point {
    fn norm2(self) -> int {
        return self.x * self.x + self.y * self.y
    }
}
```

Trait declarations and `impl Trait for Type` also dispatch instance methods
with a `self` receiver. Unknown methods are reported as compile errors.

## Native backend

`lp build` compiles a small subset to a native binary through C: integers,
floats, booleans, strings, arithmetic, comparisons, `if`/`else`, `while`,
functions with recursion, and `println`. It needs `cc`, `gcc`, or `clang` on
`PATH`. Anything outside that subset — imports, lists, structs, enums,
tuples, and `match` — is reported as a `CodegenError`; it is not silently
miscompiled.

## Versioning

The Stage 0 CLI and the Cargo workspace share version `0.1.0-alpha.31`. The
version is pre-release and changes without notice.
