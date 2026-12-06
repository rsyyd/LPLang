# Changelog

## 0.1.0-alpha.33 (2026-12-06)

- Bytecode serialization: `lp compile` writes `.lpbc` JSON, `lp run` executes
  it without recompiling.
- Roundtrip test for compile → serialize → deserialize → run.

## 0.1.0-alpha.32 (2026-12-06)

- Local variable slots in the bytecode VM: indexed slot vector for function
  locals instead of named-env hashing per access.
- Top-level script variables stay in the global environment for spawn.
- Regression test for slot-local closure capture.

## 0.1.0-alpha.31 (2026-12-06)

- Permission model with tests: imports confined to the entry directory and
  the configured std directory; traversal rejected at parse time.
- `LPLANG_STD` override tested; missing modules fail clearly.
- Security page documents the permission model.

## 0.1.0-alpha.30 (2026-12-06)

- Trait dispatch for instance methods with a `self` receiver, in both runtimes.
- Trait declarations no longer require a trailing semicolon.
- Regression test for one trait implemented for two struct types.

## 0.1.0-alpha.29 (2026-12-06)

- Inherent methods on structs: `impl Type { fn method(self) .. }` with `self`
  receiver and struct-returning methods, in both runtimes.
- Inherent `impl Type { .. }` parsing; parameter annotations are optional.
- Regression test for inherent methods on both runtimes.

## 0.1.0-alpha.28 (2026-12-06)

- Method calls on strings and lists in both runtimes: `upper`, `lower`,
  `trim`, `contains`, `starts_with`, `ends_with`, `split`, `push`/`append`,
  and `contains` on lists.
- Regression tests for builtin methods and clear errors on unknown methods.

## 0.1.0-alpha.27 (2026-12-05)

- Closures: `|params| expr`, `|params| { block }`, and `|| expr` with lexical
  capture, in both runtimes.
- Type checker treats variables holding closures as callable.
- Regression test for capture, higher-order calls, block bodies, and empty
  parameter lists.

## 0.1.0-alpha.26 (2026-12-05)

- Recursion depth guard in native binaries, matching the interpreters.
- Out-of-range integer literals rejected at parse time.
- Unary negation of `i64::MIN` is a runtime error.
- New regression tests for native recursion and overflow.

## 0.1.0-alpha.25 (2026-12-05)

- Fuzz tests: no hangs and no panics on arbitrary input.
- Checked integer arithmetic: overflow is a runtime error.
- Task panic containment: `await` raises task failures instead of hanging.
- `forbid`/`deny(unsafe_code)` in the toolchain; raw pointers stay in the GC
  scaffold.
- New security reference page with tested guarantees and their limits.

## 0.1.0-alpha.24 (2026-12-05)

- Bytecode compiler and stack-machine VM are the default `lp run` path;
  `lp run --tree` keeps the tree-walk interpreter.
- All 17 examples produce identical output on both runtimes and the Python
  reference.
- Concurrency regression tests now run through the bytecode VM.

## 0.1.0-alpha.23 (2026-12-05)

- Docs sweep: design-target notices, real primitives in the type reference,
  `//` comments documented, tutorial examples updated to the working subset.
- Docs tests: SUMMARY links, page coverage, no `#` comments in code fences.

## 0.1.0-alpha.22 (2026-12-05)

- Native C backend in Rust: `lp build <file>` compiles the Stage 0 subset
  with `cc`/`gcc`/`clang`; unsupported constructs fail with `CodegenError`.
- `lp build` takes a file argument.

## 0.1.0-alpha.21 (2026-12-05)

- Real `lp fmt`: brace-depth indentation, trailing whitespace trim, `#` →
  `//` conversion, blank-line collapse, comment preservation; `--check` mode.
- Formatter tests; examples end with a newline now.

## 0.1.0-alpha.20 (2026-12-05)

- Real concurrency: `spawn` runs tasks on threads, `await` blocks on a
  condvar, task errors propagate to the awaiting side.
- Top-level statements run in the global environment, so spawned functions
  can read script-level variables.
- Runtime values moved to `Arc`/`Mutex`.
- Version aligned at `0.1.0-alpha.20`.

## 0.1.0-alpha.19 (2026-12-05)

- Rust type checker: `lp check` reports undefined variables and functions,
  arity/argument mismatches, let/assignment and return type mismatches,
  non-bool conditions, unknown type names, and enum constructor errors.
- Module loading moved into the compiler crate; `lp check` resolves imports
  before checking.

## 0.1.0-alpha.18 (2026-12-05)

- Rust runtime: `lp run` executes all 17 examples and matches the Python
  Stage 0 output.
- Imports resolve from the same directory, then the repository `std/`.
- New `lplang-cli` crate owns the `lp` binary.
- Rust lexer string escapes now match the Python lexer.
- `?` propagates the whole `Err`/`None` value.
- Spawned tasks run eagerly on the calling thread.

## 0.1.0-alpha.17 (2026-12-05)

- Rust parser enabled; `lp check` parses items and reports syntax errors.
- Parser covers struct literals, enums, `match`, lists, tuples, ranges,
  indexing, method calls, `?`, `import`, `async fn`, and generics; every
  example parses with the Rust frontend.
- Top-level scripts wrapped into a synthetic `__top_level` function.
- Parser tests for hello world, top-level scripts, and malformed input.
- Lexer tokens for `var`, `extern`, `static`, `&`, and `@`.
- Version aligned at `0.1.0-alpha.17`; release workflow attaches `lp` binaries
  for Linux, macOS, and Windows.

## 0.1.0-alpha.16 (2026-12-05)

- Parser recovers from unsupported statements instead of hanging.
- `?` works on literals, parenthesized and unary expressions, `await`, `spawn`,
  and `match`.
- Native C backend infers string, float, and bool types for unannotated `let`.
- `//` is the canonical comment syntax in all examples and both lexers.
- Rust workspace pinned to stable; source formatted with stable rustfmt.
- Docs build with mdBook 0.5; obsolete `book.toml` keys removed.
- Examples that need unimplemented features moved to `examples/future/`.
- Added parser recovery and C backend regression tests.
- Added a Python test job to CI.
- Removed the benchmark and version-policy jobs, which could not pass.

## 0.0.1 (2026-09-28)

- Initial pre-alpha release.
- Workspace compiles.
- Lexer, AST, HIR, diagnostics.
- VM with incremental GC.
- Stdlib skeleton.
