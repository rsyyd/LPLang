use lplang_compiler::{CompileOptions, compile_source};

fn check(source: &str) -> anyhow::Result<()> {
    compile_source(
        source,
        "test.lp",
        CompileOptions {
            check_only: true,
            ..Default::default()
        },
    )
}

#[test]
fn accepts_hello_world() {
    assert!(check("fn main() {\n    println(\"hello\")\n}\n").is_ok());
}

#[test]
fn rejects_unclosed_function() {
    assert!(check("fn main( {\n").is_err());
}

#[test]
fn run_is_not_implemented() {
    let result = compile_source("fn main() {}\n", "test.lp", CompileOptions::default());
    assert!(
        result.is_err(),
        "the Rust driver cannot execute programs yet"
    );
}
