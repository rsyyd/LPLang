# Functions

```lp
fn add(a: i64, b: i64) -> i64 {
    a + b
}

// Async functions
async fn fetch(url: string) -> Result {
    http::get(url).await
}
```
## Closures

Closures are first-class functions with lexical capture. The syntax is
`|params| expr`, or `|params| { block }`; `|| expr` takes no parameters.

```lp
var n = 10
let addn = |x| x + n
println(addn(1))  // 11

fn apply(f: int, v: int) -> int {
    return f(v)
}
println(apply(|x| x * 2, 21))  // 42
```

A block form is available when the body needs statements:

```lp
let increment = |x| { return x + 1 }
```
