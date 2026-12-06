# Changelog

All notable changes to LPLang will be documented in this file.

## [0.1.0-alpha.33] - 2026-12-06

### Added
- Bytecode serialization: `lp compile <file>` writes a `.lpbc` JSON document,
  and `lp run <file.lpbc>` loads and executes it without recompiling
- Roundtrip test covering compilation, serialization, deserialization, and
  execution for three examples

### Changed
- Inherent method registry is serialized as a flat list so it roundtrips
  through JSON
- Workspace and Stage 0 CLI aligned at `0.1.0-alpha.33`

## [0.1.0-alpha.32] - 2026-12-06

### Added
- Local variable slots in the bytecode VM: function locals are stored in an
  indexed slot vector instead of a named environment, so loads and stores no
  longer hash on every access
- Regression test for slot-local closure capture, and the existing spawn and
  closure tests now also run through slot allocation

### Changed
- Top-level script variables stay in the global environment (not slots), so
  spawned functions can see them
- Workspace and Stage 0 CLI aligned at `0.1.0-alpha.32`

## [0.1.0-alpha.31] - 2026-12-06

### Added
- Permission model with tests: imports are confined to the entry file's
  directory and the configured std directory; traversal and absolute paths
  are rejected during parsing
- `LPLANG_STD` override is now tested, and missing modules fail with a clear
  error
- Security page documents the permission model and its limits

### Changed
- Workspace and Stage 0 CLI aligned at `0.1.0-alpha.31`

## [0.1.0-alpha.30] - 2026-12-06

### Added
- Trait dispatch: `trait Shape { fn area(self) -> int }` plus `impl Shape for
  Rectangle { .. }` resolves instance methods on struct values in both
  runtimes, sharing the inherent-method registry
- Trait declarations without a trailing semicolon in trait bodies
- Regression test for one trait implemented for two struct types

### Changed
- Workspace and Stage 0 CLI aligned at `0.1.0-alpha.30`

## [0.1.0-alpha.29] - 2026-12-06

### Added
- Inherent methods on structs: `impl Type { fn method(self) .. }` with a
  `self` receiver, method calls like `p.norm2()`, and methods that return new
  struct values — in both runtimes
- Inherent `impl Type { .. }` parsing (previously only `impl Trait for Type`)
- Type annotations are optional on parameters, including `self` receivers
- Regression test for inherent methods, field access, and struct-returning
  methods on both runtimes

### Changed
- Workspace and Stage 0 CLI aligned at `0.1.0-alpha.29`

## [0.1.0-alpha.28] - 2026-12-06

### Added
- Method calls on strings and lists in both runtimes: `upper`, `lower`,
  `trim`, `contains`, `starts_with`, `ends_with`, `split`, and
  `append`/`push`/`contains` on lists
- Regression tests for builtin methods and for clear errors on unknown methods

### Changed
- Workspace and Stage 0 CLI aligned at `0.1.0-alpha.28`

## [0.1.0-alpha.27] - 2026-12-05

### Added
- Closures: `|params| expr`, `|params| { block }`, and the zero-parameter
  `|| expr` form, with lexical capture in both runtimes
- The type checker treats variables holding closures as callable, so
  higher-order functions like `apply(|x| x * 2, 21)` type-check
- Regression test covering capture, higher-order calls, block bodies, and
  empty parameter lists on both runtimes

### Changed
- Workspace and Stage 0 CLI aligned at `0.1.0-alpha.27`

## [0.1.0-alpha.26] - 2026-12-05

### Added
- Recursion depth guard in the C backend: native binaries fail with `maximum
  recursion depth exceeded` instead of overflowing the stack
- Out-of-range integer literals are rejected at parse time instead of
  silently wrapping to a negative value
- Unary negation of `i64::MIN` is a runtime error, not a panic or wrap
- Regression tests for native recursion, literal range, and negation overflow

### Changed
- Workspace and Stage 0 CLI aligned at `0.1.0-alpha.26`

## [0.1.0-alpha.25] - 2026-12-05

### Added
- Fuzz tests: 4000 random byte strings through the Rust lexer/parser and 120
  through the Python frontend, asserting no hangs and no panics
- Checked integer arithmetic: overflow becomes a runtime error instead of
  wrapping or panicking
- Task panic containment: a spawned task that fails (including a Rust panic)
  marks its handle as failed, and `await` raises the failure instead of
  hanging
- `forbid(unsafe_code)` in compiler and CLI crates; `deny(unsafe_code)` in
  `vm`, with raw pointers confined to the GC scaffold
- Security reference page listing tested guarantees and their limits

### Changed
- VM stack underflow is reported as a runtime error instead of a panic
- Workspace and Stage 0 CLI aligned at `0.1.0-alpha.25`

## [0.1.0-alpha.24] - 2026-12-05

### Added
- Bytecode compiler and stack-machine VM: `lp run` compiles the Stage 0
  subset to a flat instruction stream (constants, jumps, frames, pattern
  match, iterators, native spawn/await) and executes it; all 17 examples
  produce output identical to the Python runtime and the tree-walk
  interpreter
- `lp run --tree` selects the tree-walk interpreter
- Concurrency regression coverage now runs through the bytecode VM

### Changed
- Workspace and Stage 0 CLI aligned at `0.1.0-alpha.24`

## [0.1.0-alpha.23] - 2026-12-05

### Changed
- Docs sweep: every aspirational page carries a "design target" notice, the
  type reference describes the real primitives (`int`, `float`, `bool`,
  `string`, `list`, `tuple`), the lexical reference documents `//` comments
  and the actual keywords, and tutorial examples use the working subset
  (`int`/`string`, `Result` without generics)
- Tooling reference describes the real `lp check`/`run`/`fmt`/`build`
- Three docs tests added to the Python suite: SUMMARY links resolve, every
  page is linked, and no `#` comments appear inside code fences
- Workspace and Stage 0 CLI aligned at `0.1.0-alpha.23`

## [0.1.0-alpha.22] - 2026-12-05

### Added
- Native C backend in Rust: `lp build <file>` emits C for the Stage 0 subset
  (integers, floats, bools, strings, arithmetic, comparisons, `if`/`else`,
  `while`, functions with recursion, `println`/`print`/`assert`) and compiles
  it with `cc`/`gcc`/`clang`; unsupported constructs fail with a clear
  `CodegenError`
- `lp build` now takes a file argument; `--target` accepts `native`
- Five codegen tests, including a build-and-run check of `07_native.lp`

### Changed
- Workspace and Stage 0 CLI aligned at `0.1.0-alpha.22`

## [0.1.0-alpha.21] - 2026-12-05

### Added
- Real `lp fmt`: normalizes indentation by brace depth, trims trailing
  whitespace, converts stale `#` comments to `//`, collapses blank-line runs,
  and keeps comments attached to the code that follows them; `--check` exits
  nonzero when a file needs formatting
- Formatter tests for indentation, comment placement, strings with braces,
  idempotency, and malformed input

### Changed
- Examples now end with a newline, which is what `lp fmt --check` flagged
- Workspace and Stage 0 CLI aligned at `0.1.0-alpha.21`

## [0.1.0-alpha.20] - 2026-12-05

### Added
- Real concurrency in the Rust runtime: `spawn` runs the task on its own
  thread, `await` blocks on a condvar, and task errors propagate to the
  awaiting side
- Spawned functions can read script-level variables because top-level
  statements now run in the global environment, like the Python runtime
- Concurrency regression test: two spawned tasks appending to one list

### Changed
- Runtime values moved from `Rc`/`RefCell` to `Arc`/`Mutex` so they can cross
  thread boundaries
- Workspace and Stage 0 CLI aligned at `0.1.0-alpha.20`

## [0.1.0-alpha.19] - 2026-12-05

### Added
- Rust type checker: `lp check` reports undefined variables and functions,
  arity and argument mismatches, let/assignment and return type mismatches,
  non-bool conditions, unknown type names, and enum constructor errors, with
  the same messages as the Python checker
- Module loading moved into the compiler crate so `lp check` resolves imports
  (same directory, then `std/`) before checking

### Changed
- Workspace and Stage 0 CLI aligned at `0.1.0-alpha.19`

## [0.1.0-alpha.18] - 2026-12-05

### Added
- Rust runtime: `lp run` executes the Stage 0 subset with a tree-walk
  interpreter in the `vm` crate; all 17 examples run and match the Python
  Stage 0 output
- Imports are resolved the same way as the Python loader: same directory,
  then the repository's `std/` directory
- New `lplang-cli` crate owns the `lp` binary so the compiler and VM stay
  separate

### Fixed
- String escapes in the Rust lexer now match the Python lexer (`\\n` stays a
  literal backslash and `n`)
- `?` propagates the whole `Err`/`None` value instead of its payload

### Changed
- Spawned tasks run eagerly on the calling thread; true concurrency is still
  pending
- Workspace and Stage 0 CLI aligned at `0.1.0-alpha.18`

## [0.1.0-alpha.17] - 2026-12-05

### Added
- Rust parser enabled; `lp check` now parses items and reports syntax errors
- Top-level scripts are wrapped into a synthetic `__top_level` function
- Parser tests for hello world, top-level scripts, and malformed input
- Lexer tokens for `var`, `extern`, `static`, `&`, and `@`
- Parser support for struct literals, enum paths and constructors, `match`
  scrutinees, list and tuple literals, ranges, indexing, method calls, the
  `?` operator, `import`, `async fn`, and generic functions
- Every example in `examples/` now parses with the Rust frontend

### Changed
- Parser diagnostics use AST spans; assignment has an explicit `Expr::Assign`
  node instead of an expression span hack
- Workspace and Stage 0 CLI aligned at `0.1.0-alpha.17`
- Release workflow builds `lp` binaries for Linux, macOS, and Windows and
  attaches them to the GitHub Release; crate publishing is removed until the
  crates are real

## [0.1.0-alpha.16] - 2026-12-05

### Fixed
- Parser no longer hangs on unsupported statements; block bodies always make
  progress and recover at the next statement boundary
- `?` now applies to literals, parenthesized expressions, unary expressions,
  `await`, `spawn`, and `match`
- Native C backend infers `string`, `float`, and `bool` types for unannotated
  `let` bindings instead of emitting everything as `int`
- Native C backend prints string bindings with `%s` and reports clear errors
  for destructuring and method calls

### Changed
- `//` is the canonical comment syntax in every example, the README, and both
  lexers
- `fibonacci.lp` uses `int` instead of the unsupported `u64`
- `async_demo.lp` uses `async`/`await`/`spawn` instead of `nursery!`
- Examples that need unimplemented features moved to `examples/future/`
- Workspace version aligned with the Stage 0 CLI at `0.1.0-alpha.16`
- Rust workspace pinned to stable; source formatted with stable rustfmt
- CI clippy runs as a warning until the Rust scaffold is implemented
- Docs build with mdBook 0.5; obsolete `book.toml` keys removed

### Added
- Regression tests for parser recovery and for C backend literal types
- `docs/src/intro/status.md` describing what currently works
- Python test job in CI

### Removed
- Nightly benchmark workflow that ran a benchmark suite that does not exist
- Version Policy job that required the excluded `lplang-versioning` package

## [0.1.0-alpha.15] - 2026-09-23

### Added
- Generic functions with call-site type inference (`fn name<T>(...)`)
- Generic struct declarations and inferred instantiation (`struct Box<T>`)
- For-in loop and inclusive range operator (`for x in 0..5 { ... }`)
- Tuple literals, indexing, and function returns (`(a, b)`, `t[0]`)

### Changed
- Struct type registration now tracks `type_params`
- TypeChecker `_LIT_TYPES` extended with `TupleLit` and `ListLit`
- IndexAccess now supports tuple, list, and string targets
- Interpreter `TupleLit` evaluates to Python tuple

### Fixed
- Fixed `unwrap_or_404` returning `None` bug (debugging + correct `match` payload extraction)
- Fixed `safe_compute(0)` zero-division case
- Fixed `match` exhaustiveness checking edge cases
- Fixed parser tuple literal grammar without commas (parenthesized expression)

### Deprecated
- None

### Removed
- None

## [0.1.0-alpha.14] - 2026-09-23

### Added
- For-in loop (`for VAR in EXPR { BODY }`)
- Inclusive range operator (`..` in `0..5`)

### Fixed
- None

## [0.1.0-alpha.13] - 2026-09-23

### Added
- Generic functions (`fn identity<T>(x: T) -> T`)

### Fixed
- None

## [0.1.0-alpha.12] - 2026-09-23

### Added
- Exhaustiveness checking for enum `match` statements

### Fixed
- None

## [0.1.0-alpha.11] - 2026-09-23

### Added
- `?` operator for Result/Option error propagation

### Fixed
- Fixed math error in example `09_try_operator.lp` (12 → 4)
- Fixed `unwrap_or_404` returning `None` bug

## [0.1.0-alpha.10] - 2026-09-23

### Added
- Match expressions (`match expr { ... }`)

### Fixed
- None

## [0.1.0-alpha.9] - 2026-09-23

### Added
- Native C backend (experimental)

### Fixed
- None

## [0.1.0-alpha.8] - 2026-09-23

### Added
- Collections (List literals, indexing, mutation, `len`/`append`)

### Fixed
- None

## [0.1.0-alpha.7] - 2026-09-23

### Added
- Modules/import system with stdlib path resolution

### Fixed
- None

## [0.1.0-alpha.6] - 2026-09-23

### Added
- Result/Option error handling stdlib

### Fixed
- None

## [0.1.0-alpha.5] - 2026-09-23

### Added
- Enums + pattern matching

### Fixed
- None

## [0.1.0-alpha.4] - 2026-09-23

### Added
- Struct declarations, literals, field access

### Fixed
- None

## [0.1.0-alpha.3] - 2026-09-23

### Added
- Static primitive type checker

### Fixed
- None

## [0.1.0-alpha.2] - 2026-09-23

### Added
- Parser and lexer stage 0 bootstrap

### Fixed
- None

## [0.1.0-alpha.1] - 2026-09-23

### Added
- Initial repository foundation

