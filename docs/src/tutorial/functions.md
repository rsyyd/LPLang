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