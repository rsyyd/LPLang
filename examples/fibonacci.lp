// LPLang: Fibonacci

fn fib(n: int) -> int {
    match n {
        0 => { return 0 },
        1 => { return 1 },
        _ => { return fib(n - 1) + fib(n - 2) },
    }
    return 0
}

for i in 0..20 {
    println(fib(i))
}
