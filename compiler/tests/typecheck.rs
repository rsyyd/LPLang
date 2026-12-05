use lplang_compiler::{CompileOptions, compile_source};
use std::path::Path;

fn check(source: &str) -> Result<(), anyhow::Error> {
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
fn accepts_annotated_lets_and_calls() {
    let source = "let a: int = 10\n\
                  let b: float = 3.14\n\
                  fn add(x: int, y: int) -> int {\n    return x + y\n}\n\
                  let res: int = add(a, 5)\n";
    check(source).expect("valid program should type-check");
}

#[test]
fn rejects_let_type_mismatch() {
    let err = check("let a: int = \"wrong\"\n").expect_err("mismatch must fail");
    assert!(err.to_string().contains("Type errors"));
}

#[test]
fn rejects_reassigning_immutable_variable() {
    let source = "let x = 10\nx = 20\n";
    let err = check(source).expect_err("immutable reassign must fail");
    assert!(
        err.to_string()
            .contains("cannot reassign immutable variable 'x'")
    );
}

#[test]
fn rejects_wrong_argument_type() {
    let source = "fn double(n: int) -> int {\n    return n * 2\n}\n\
                  let res = double(\"string_arg\")\n";
    let err = check(source).expect_err("argument mismatch must fail");
    assert!(err.to_string().contains("argument mismatch"));
}

#[test]
fn rejects_return_type_mismatch() {
    let source = "fn answer() -> int {\n    return \"nope\"\n}\n";
    let err = check(source).expect_err("return mismatch must fail");
    assert!(err.to_string().contains("return type mismatch"));
}

#[test]
fn rejects_non_bool_condition() {
    let source = "fn f(x: int) {\n    if x {\n        println(1)\n    }\n}\n";
    let err = check(source).expect_err("non-bool condition must fail");
    assert!(
        err.to_string()
            .contains("if condition must be bool, got 'int'")
    );
}

#[test]
fn rejects_unknown_type_names() {
    let source = "fn fib(n: u64) -> u64 {\n    return n\n}\n";
    let err = check(source).expect_err("unknown type must fail");
    assert!(err.to_string().contains("unknown type 'u64'"));
}

#[test]
fn rejects_undefined_function_and_variable() {
    let err = check("nope(1)\n").expect_err("undefined function must fail");
    assert!(
        err.to_string()
            .contains("call to undefined function 'nope'")
    );

    let err = check("println(mystery)\n").expect_err("undefined variable must fail");
    assert!(
        err.to_string()
            .contains("undefined variable or enum variant 'mystery'")
    );
}

#[test]
fn checks_enum_constructors() {
    let source = "enum Result {\n    Ok(int),\n    Err(string),\n}\n\
                  fn divide(a: int, b: int) -> Result {\n    return Result::Err(\"zero\")\n}\n\
                  let too_many = Result::Err(\"a\", \"b\")\n";
    let err = check(source).expect_err("enum arity error must fail");
    assert!(
        err.to_string()
            .contains("enum constructor 'Result::Err' expects 1 argument(s), got 2")
    );
}

#[test]
fn accepts_result_with_try_operator() {
    let source = "enum Result {\n    Ok(int),\n    Err(string),\n}\n\
                  fn divide(a: int, b: int) -> Result {\n    if b == 0 {\n        return Result::Err(\"zero\")\n    }\n    return Result::Ok(a / b)\n}\n\
                  fn pipeline(a: int, b: int) -> Result {\n    let r = divide(a, b)?\n    return Result::Ok(r)\n}\n";
    check(source).expect("Result with ? should type-check");
}

#[test]
fn checks_every_example() {
    let examples_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples");
    let mut checked = 0;
    for entry in std::fs::read_dir(&examples_dir).expect("examples dir") {
        let entry = entry.expect("readable entry");
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("lp") {
            let mut driver = lplang_compiler::CompilerDriver::new(CompileOptions {
                check_only: true,
                ..Default::default()
            });
            driver
                .compile_file(&path)
                .unwrap_or_else(|err| panic!("{} should type-check: {err}", path.display()));
            checked += 1;
        }
    }
    assert!(
        checked >= 15,
        "expected the full example set, got {checked}"
    );
}
