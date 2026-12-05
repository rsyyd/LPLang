# Lexical Structure

## Comments

`//` starts a line comment. There are no block comments and no `#` comments.

```lp
// this is a comment
let x = 1 // comments may follow code
```

## Keywords

`fn`, `let`, `var`, `mut`, `const`, `struct`, `enum`, `trait`, `impl`, `use`,
`import`, `mod`, `pub`, `async`, `await`, `return`, `if`, `else`, `match`,
`for`, `while`, `loop`, `break`, `continue`, `spawn`, `unsafe`, `extern`,
`static`, `comptime`, `type`, `as`, `is`, `in`, `true`, `false`, `_`

Keywords such as `trait`, `impl`, `nursery`, and `comptime` parse but are not
part of the working runtime subset — see [Status](../intro/status.md).

## Operators

`+`, `-`, `*`, `/`, `%`, `==`, `!=`, `<`, `<=`, `>`, `>=`, `&&`, `&`, `||`,
`!`, `=`, `+=`, `-=`, `*=`, `/=`, `.`, `..`, `...`, `,`, `:`, `::`, `;`,
`->`, `=>`, `|`, `?`, `@`

## Literals

- Integers: `42`, `1_000_000` (64-bit signed)
- Floats: `3.14`, `1.5e-10`
- Strings: `"hello"`, `"line1\nline2"` with escapes `\n`, `\t`, `\r`, `\0`,
  `\\`, `\"`, `\'`
- Chars: `'a'`, `'\n'`
- Booleans: `true`, `false`
