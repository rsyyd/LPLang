# Formatter

```bash
lp fmt               # Format in place
lp fmt --check       # Check formatting
```

Zero configuration. `lp fmt` normalizes indentation by brace depth, trims
trailing whitespace, converts stale `#` comments to `//`, and collapses
blank-line runs. Comments stay attached to the code that follows them, and
braces inside string literals are ignored. `--check` exits nonzero when a
file still needs formatting.
