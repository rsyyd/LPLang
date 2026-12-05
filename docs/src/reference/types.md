# Types

## Primitives

- `int` — 64-bit signed integer
- `float` — 64-bit float
- `bool`
- `string`
- `list`
- `tuple`

There are no sized integer variants (`u8`, `i32`, …) in the working subset.

## Compound

- Tuples: `(int, string)`
- Structs and enums, including generic ones (`struct Point<T>`)
- Ranges: `0..5` (inclusive), used by `for ... in`

- Functions: `fn(i32) -> String`