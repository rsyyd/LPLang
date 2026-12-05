# Error Handling

```lp
// Result - no exceptions
fn read_file(path: string) -> Result {
    match File::open(path) {
        Ok(mut f) => Ok(f.read_to_string()?),
        Err(e) => Err(e),
    }
}

// ? operator for propagation
fn main() {
    let content = read_file("config.toml")?;
    print(content);
    Ok(())
}
```