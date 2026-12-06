#![allow(unsafe_code)]
use std::path::Path;

use anyhow::Result;

#[test]
fn runs_hello_world() -> Result<()> {
    lplang_vm::run_path(repo_file("examples/hello.lp"))
}

#[test]
fn runs_hello_world_on_the_tree_walk_interpreter() -> Result<()> {
    lplang_vm::run_tree_path(repo_file("examples/hello.lp"))
}

#[test]
fn runs_basic_example() -> Result<()> {
    lplang_vm::run_path(repo_file("examples/01_basics.lp"))
}

#[test]
fn runs_structs_enums_lists_tuples_and_try() -> Result<()> {
    for example in [
        "examples/02_structs.lp",
        "examples/03_enums.lp",
        "examples/06_lists.lp",
        "examples/09_try_operator.lp",
        "examples/12_for_in_loop.lp",
        "examples/13_tuples.lp",
        "examples/fibonacci.lp",
    ] {
        lplang_vm::run_path(repo_file(example))
            .unwrap_or_else(|err| panic!("{example} should run: {err}"));
    }
    Ok(())
}

#[test]
fn runs_async_examples() -> Result<()> {
    for example in ["examples/08_async.lp", "examples/async_demo.lp"] {
        lplang_vm::run_path(repo_file(example))
            .unwrap_or_else(|err| panic!("{example} should run: {err}"));
    }
    Ok(())
}

#[test]
fn spawned_tasks_share_the_global_environment() -> Result<()> {
    let source = "var xs = []\n\
                  fn add_to(v: int) {\n    append(xs, v)\n}\n\
                  let t1 = spawn add_to(1)\n\
                  let t2 = spawn add_to(2)\n\
                  await t1\n\
                  await t2\n\
                  assert(len(xs) == 2, \"both appends must run\")\n";
    let temp = std::env::temp_dir().join("lplang-spawn.lp");
    std::fs::write(&temp, source)?;
    lplang_vm::run_path(&temp)
}

#[test]
fn closures_capture_lexical_scope() -> Result<()> {
    let source = "var n = 10\n\
                  let addn = |x| x + n\n\
                  println(addn(1))\n\
                  fn apply(f: int, v: int) -> int {\n    return f(v)\n}\n\
                  println(apply(|x| x * 2, 21))\n\
                  let blocky = |x| { return x + 1 }\n\
                  println(blocky(41))\n\
                  let constant = || 7\n\
                  println(constant())\n";
    let temp = std::env::temp_dir().join("lplang-closures.lp");
    std::fs::write(&temp, source)?;
    // Both runtimes must accept the same closure forms.
    lplang_vm::run_path(&temp)?;
    lplang_vm::run_tree_path(&temp)
}

#[test]
fn unary_negation_does_not_exit_the_enclosing_function() -> Result<()> {
    let source = "let a = -1\n\
                  assert(a == -1, \"negation must not end the function\")\n\
                  println(a + 2)\n\
                  let b = 3\n\
                  println(b - -1)\n";
    let temp = std::env::temp_dir().join("lplang-negation.lp");
    std::fs::write(&temp, source)?;
    lplang_vm::run_path(&temp)?;
    lplang_vm::run_tree_path(&temp)
}

#[test]
fn builtin_methods_work_on_strings_and_lists() -> Result<()> {
    let source = "let s = \"  Hello LPLang  \"\n\
                  assert(s.trim().upper() == \"HELLO LPLANG\", \"upper\")\n\
                  assert(s.trim().lower() == \"hello lplang\", \"lower\")\n\
                  assert(s.contains(\"LP\"), \"contains\")\n\
                  assert(s.starts_with(\"  Hel\"), \"starts_with\")\n\
                  assert(s.ends_with(\"ang  \"), \"ends_with\")\n\
                  let parts = \"a,b,c\".split(\",\")\n\
                  assert(len(parts) == 3, \"split\")\n\
                  var xs = [1, 2]\n\
                  xs.push(3)\n\
                  assert(xs.contains(3), \"list contains\")\n\
                  println(parts)\n\
                  println(xs)\n";
    let temp = std::env::temp_dir().join("lplang-methods.lp");
    std::fs::write(&temp, source)?;
    lplang_vm::run_path(&temp)?;
    lplang_vm::run_tree_path(&temp)
}

#[test]
fn trait_impl_dispatch_on_structs() -> Result<()> {
    let source = "trait Shape {\n    fn area(self) -> int\n}\n\
                  struct Rectangle { w: int, h: int }\n\
                  impl Shape for Rectangle {\n\
                      fn area(self) -> int {\n\
                          return self.w * self.h\n\
                      }\n\
                  }\n\
                  struct Square { side: int }\n\
                  impl Shape for Square {\n\
                      fn area(self) -> int {\n\
                          return self.side * self.side\n\
                      }\n\
                  }\n\
                  let r = Rectangle { w: 4, h: 6 }\n\
                  let s = Square { side: 5 }\n\
                  assert(r.area() == 24, \"trait impl for Rectangle\")\n\
                  assert(s.area() == 25, \"trait impl for Square\")\n\
                  println(r.area())\n\
                  println(s.area())\n";
    let temp = std::env::temp_dir().join("lplang-trait.lp");
    std::fs::write(&temp, source)?;
    lplang_vm::run_path(&temp)?;
    lplang_vm::run_tree_path(&temp)
}

#[test]
fn imports_cannot_escape_the_module_root() {
    // Module names are identifiers, so traversal and absolute paths never
    // reach the filesystem: they fail during parsing.
    for source in ["import ..\n", "import /etc/passwd\n", "import a/b\n"] {
        let temp = std::env::temp_dir().join("lplang-escape.lp");
        std::fs::write(&temp, source).unwrap();
        assert!(
            lplang_vm::run_path(&temp).is_err(),
            "import must be rejected: {source:?}"
        );
    }
}

#[test]
fn lplang_std_env_selects_the_std_directory() {
    let std_dir = std::env::temp_dir().join("lplang-std-override");
    std::fs::create_dir_all(&std_dir).unwrap();
    std::fs::write(
        std_dir.join("sandboxmod.lp"),
        "fn marker() -> int {\n    return 41\n}\n",
    )
    .unwrap();
    let program = std::env::temp_dir().join("lplang-std-program.lp");
    std::fs::write(&program, "import sandboxmod\nprintln(marker())\n").unwrap();

    unsafe { std::env::set_var("LPLANG_STD", &std_dir) };
    let result = lplang_vm::run_path(&program);
    unsafe { std::env::remove_var("LPLANG_STD") };
    assert!(result.is_ok(), "std override must resolve: {result:?}");
}

#[test]
fn missing_modules_fail_with_a_clear_error() {
    let temp = std::env::temp_dir().join("lplang-missing.lp");
    std::fs::write(&temp, "import definitely_not_a_module\n").unwrap();
    let err = lplang_vm::run_path(&temp).expect_err("missing module must error");
    let message = err.to_string();
    assert!(
        message.contains("module file not found") || message.contains("not found"),
        "unexpected error: {message}"
    );
}

#[test]
fn slot_locals_and_closure_capture() -> Result<()> {
    let source = "fn outer(n: int) -> int {\n\
                      let f = |x| x + n\n\
                      return f(1)\n\
                  }\n\
                  assert(outer(10) == 11, \"slot-local closure must capture n\")\n\
                  println(outer(10))\n";
    let temp = std::env::temp_dir().join("lplang-slot-closure.lp");
    std::fs::write(&temp, source)?;
    lplang_vm::run_path(&temp)?;
    lplang_vm::run_tree_path(&temp)
}

#[test]
fn bytecode_roundtrips_through_json() -> Result<()> {
    for example in [
        "examples/hello.lp",
        "examples/01_basics.lp",
        "examples/fibonacci.lp",
    ] {
        let modules = lplang_compiler::loader::load_programs(repo_file(example))?;
        let programs: Vec<_> = modules.into_iter().map(|m| m.items).collect();
        let compiled = lplang_vm::compile::compile_programs(&programs)
            .map_err(|err| anyhow::anyhow!(err.to_string()))?;
        let json = compiled
            .to_json()
            .map_err(|e| anyhow::anyhow!(e.to_string()))?;
        let loaded = lplang_vm::compile::Compiled::from_json(&json)
            .map_err(|err| anyhow::anyhow!(err.to_string()))?;
        lplang_vm::vm::Vm::new(loaded)
            .run()
            .map_err(|err| anyhow::anyhow!(err.to_string()))?;
    }
    Ok(())
}

#[test]
fn unknown_methods_fail_clearly() {
    let temp = std::env::temp_dir().join("lplang-bad-method.lp");
    std::fs::write(&temp, "let s = \"x\"\ns.nope()\n").unwrap();
    let err = lplang_vm::run_path(&temp).expect_err("unknown method must error");
    assert!(
        err.to_string().contains("unknown method 'nope'"),
        "unexpected: {err}"
    );
}

#[test]
fn inherent_methods_on_structs() -> Result<()> {
    let source = "struct Point {\n    x: int,\n    y: int,\n}\n\
                  impl Point {\n\
                      fn norm2(self) -> int {\n\
                          return self.x * self.x + self.y * self.y\n\
                      }\n\
                      fn scaled(self, factor: int) -> Point {\n\
                          return Point { x: self.x * factor, y: self.y * factor }\n\
                      }\n\
                  }\n\
                  let p = Point { x: 3, y: 4 }\n\
                  assert(p.norm2() == 25, \"inherent method\")\n\
                  let q = p.scaled(2)\n\
                  assert(q.x == 6 && q.y == 8, \"method returning a struct\")\n\
                  println(p.norm2())\n\
                  println(q.x)\n";
    let temp = std::env::temp_dir().join("lplang-impl.lp");
    std::fs::write(&temp, source)?;
    lplang_vm::run_path(&temp)?;
    lplang_vm::run_tree_path(&temp)
}

#[test]
fn integer_overflow_is_an_error_not_a_wrap_or_panic() {
    let temp = std::env::temp_dir().join("lplang-overflow.lp");
    std::fs::write(&temp, "let x = 9223372036854775807\nprintln(x + 1)\n").unwrap();
    let err = lplang_vm::run_path(&temp).expect_err("overflow must be reported");
    assert!(
        err.to_string().contains("integer overflow"),
        "unexpected error: {err}"
    );
}

#[test]
fn task_failures_reach_the_awaiting_side() {
    let source = "fn boom() {\n    return 1 / 0\n}\nlet t = spawn boom()\nawait t\n";
    let temp = std::env::temp_dir().join("lplang-task-failure.lp");
    std::fs::write(&temp, source).unwrap();
    let err = lplang_vm::run_path(&temp).expect_err("await must surface the failure");
    assert!(
        err.to_string().contains("division by zero"),
        "unexpected error: {err}"
    );
}

#[test]
fn reports_parse_errors() {
    let temp = std::env::temp_dir().join("lplang-broken.lp");
    std::fs::write(&temp, "fn main( {\n").unwrap();
    let result = lplang_vm::run_path(&temp);
    assert!(result.is_err(), "malformed input must fail");
}

#[test]
fn reports_assertion_failures() {
    let temp = std::env::temp_dir().join("lplang-assert.lp");
    std::fs::write(&temp, "assert(1 == 2, \"math is broken\")\n").unwrap();
    let err = lplang_vm::run_path(&temp).expect_err("failing assert must error");
    assert!(
        err.to_string().contains("assert failed: math is broken"),
        "unexpected error: {err}"
    );
}

#[test]
fn reports_undefined_variables() {
    let temp = std::env::temp_dir().join("lplang-undefined.lp");
    std::fs::write(&temp, "println(mystery)\n").unwrap();
    let err = lplang_vm::run_path(&temp).expect_err("undefined variable must error");
    assert!(
        err.to_string().contains("undefined variable 'mystery'"),
        "unexpected error: {err}"
    );
}

fn repo_file(relative: &str) -> &'static Path {
    // Tests run from the crate directory; examples live two levels up.
    let absolute = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(relative)
        .canonicalize()
        .expect("example file should exist");
    Box::leak(absolute.into_boxed_path())
}
