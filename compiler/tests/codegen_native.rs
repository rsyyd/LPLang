use lplang_compiler::ast::AstNode;
use lplang_compiler::lexer::Lexer;
use lplang_compiler::parser::Parser;
use std::path::Path;

fn parse(source: &str) -> Vec<AstNode<lplang_compiler::ast::Item>> {
    let mut lexer = Lexer::new(source, "test.lp");
    let tokens = lexer.tokenize();
    let mut parser = Parser::new(tokens, "test.lp", source);
    let items = parser.parse();
    let diagnostics = parser.take_diagnostics();
    assert!(!diagnostics.has_errors(), "test source must parse");
    items
}

#[test]
fn emits_functions_and_printf() {
    let source = "fn square(x: int) -> int {\n    return x * x\n}\n\
                  let n = square(7)\nprintln(\"square:\", n)\n";
    let c_code = lplang_compiler::codegen::native::generate(&parse(source))
        .expect("subset program should compile");
    assert!(c_code.contains("int square(int x)"));
    assert!(c_code.contains("int square(int x);"));
    assert!(c_code.contains("int n = square(7);"));
    assert!(c_code.contains("printf(\"%s %lld\\n\", \"square:\", (long long)(n));"));
}

#[test]
fn bools_print_as_true_false() {
    let source = "let ready = true\nprintln(ready)\n";
    let c_code = lplang_compiler::codegen::native::generate(&parse(source))
        .expect("bool program should compile");
    assert!(c_code.contains("(ready ? \"true\" : \"false\")"));
}

#[test]
fn rejects_structs_and_lists_with_clear_errors() {
    let err = lplang_compiler::codegen::native::generate(&parse("struct Point { x: int }\n"))
        .expect_err("structs must be rejected");
    assert!(err.to_string().contains("top-level declarations"));

    let err = lplang_compiler::codegen::native::generate(&parse("let xs = [1]\n"))
        .expect_err("lists must be rejected");
    assert!(err.to_string().contains("list literals"));
}

#[test]
fn rejects_string_concatenation() {
    let err =
        lplang_compiler::codegen::native::generate(&parse("let a = \"x\"\nlet b = a + \"y\"\n"))
            .expect_err("string concatenation must be rejected");
    assert!(err.to_string().contains("string concatenation"));
}

#[test]
fn emitted_functions_have_a_recursion_guard() {
    let source = "fn r(n: int) -> int {\n    return r(n + 1)\n}\nlet x = r(0)\n";
    let c_code = lplang_compiler::codegen::native::generate(&parse(source))
        .expect("recursive subset program should compile");
    assert!(c_code.contains("static long lp_depth = 0;"));
    assert!(c_code.contains("LP_ENTER();"));
    assert!(c_code.contains("lp_depth--;"));
    assert!(c_code.contains("int lp_ret = r((n + 1));"));
}

#[test]
fn deep_recursion_fails_instead_of_blowing_the_stack() {
    let has_cc = ["cc", "gcc", "clang"].iter().any(|cc| {
        std::env::var_os("PATH")
            .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join(cc).is_file()))
            .unwrap_or(false)
    });
    if !has_cc {
        eprintln!("skipping: no C compiler on PATH");
        return;
    }

    let source = "fn r(n: int) -> int {\n    return r(n + 1)\n}\nlet x = r(0)\n";
    let c_code = lplang_compiler::codegen::native::generate(&parse(source)).unwrap();
    let dir = std::env::temp_dir().join("lplang-recursion-test");
    std::fs::create_dir_all(&dir).unwrap();
    let c_path = dir.join("r.c");
    let bin_path = dir.join("r");
    std::fs::write(&c_path, c_code).unwrap();

    let cc = ["cc", "gcc", "clang"]
        .iter()
        .find(|cc| {
            std::env::var_os("PATH")
                .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join(cc).is_file()))
                .unwrap_or(false)
        })
        .unwrap();
    let status = std::process::Command::new(cc)
        .args([
            "-O2",
            "-o",
            bin_path.to_str().unwrap(),
            c_path.to_str().unwrap(),
        ])
        .status()
        .expect("C compiler should run");
    assert!(status.success());

    let output = std::process::Command::new(&bin_path)
        .output()
        .expect("binary should run");
    assert!(!output.status.success(), "deep recursion must fail");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("maximum recursion depth exceeded"),
        "stderr: {stderr}"
    );
}

#[test]
fn builds_and_runs_the_native_example() {
    // Skip when no C compiler is available (e.g. Windows runners).
    let has_cc = ["cc", "gcc", "clang"].iter().any(|cc| {
        std::env::var_os("PATH")
            .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join(cc).is_file()))
            .unwrap_or(false)
    });
    if !has_cc {
        eprintln!("skipping: no C compiler on PATH");
        return;
    }

    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/07_native.lp");
    let source = std::fs::read_to_string(&example).expect("example exists");
    let c_code = lplang_compiler::codegen::native::generate(&parse(&source))
        .expect("07_native must compile");

    let dir = std::env::temp_dir().join("lplang-native-test");
    std::fs::create_dir_all(&dir).unwrap();
    let c_path = dir.join("07_native.c");
    let bin_path = dir.join("07_native");
    std::fs::write(&c_path, c_code).unwrap();

    let cc = ["cc", "gcc", "clang"]
        .iter()
        .find(|cc| {
            std::env::var_os("PATH")
                .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join(cc).is_file()))
                .unwrap_or(false)
        })
        .unwrap();
    let status = std::process::Command::new(cc)
        .args([
            "-O2",
            "-o",
            bin_path.to_str().unwrap(),
            c_path.to_str().unwrap(),
        ])
        .status()
        .expect("C compiler should run");
    assert!(status.success(), "gcc should compile the generated C");

    let output = std::process::Command::new(&bin_path)
        .output()
        .expect("binary should run");
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        stdout,
        "Sum 1..10: 55\nsquare(7): 49\nfib(10): 55\nConditions OK\n"
    );
}
