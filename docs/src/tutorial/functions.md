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

## Method calls

Strings and lists have a small set of builtin methods:

```lp
let s = "  Hello LPLang  "
s.trim().upper()   // "HELLO LPLANG"
s.trim().lower()   // "hello lplang"
s.contains("LP")   // True
s.starts_with("  Hel")  // True
s.ends_with("ang  ")    // True
"a,b,c".split(",") // ["a", "b", "c"]

var xs = [1, 2]
xs.push(3)        // append to the list
xs.contains(3)    // True
```

Calling an unknown method is a compile error.

## Inherent methods

`impl Type { .. }` defines inherent methods on a struct. A method whose first
parameter is `self` receives the struct value:

```lp
struct Point {
    x: int,
    y: int,
}

impl Point {
    fn norm2(self) -> int {
        return self.x * self.x + self.y * self.y
    }
}

let p = Point { x: 3, y: 4 }
println(p.norm2())  // 25
```

Trait implementations (`impl Trait for Type`) parse, but trait dispatch is not
implemented yet.
