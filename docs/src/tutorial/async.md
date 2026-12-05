# Async & Concurrency

```lp
async fn task(id: int, delay_ms: int) {
    print("Task {id} starting")
    sleep(Duration::from_millis(delay_ms)).await
    print("Task {id} done")
}

async fn main() {
    nursery! {
        spawn task(1, 100);
        spawn task(2, 200);
        spawn task(3, 50);
    }
    print("All tasks complete")
}
```