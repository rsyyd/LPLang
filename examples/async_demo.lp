// LPLang: async tasks running on threads

async fn task(id: int, delay_ms: int) {
    println("Task", id, "starting")
    sleep(delay_ms)
    println("Task", id, "done")
}

let t1 = spawn task(1, 100)
let t2 = spawn task(2, 200)
let t3 = spawn task(3, 50)

await t1
await t2
await t3

println("All tasks complete")
