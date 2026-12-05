use lplang_fmt::formatter::format;

#[test]
fn indents_nested_blocks_and_dedents_else() {
    let source = "fn f(x: int) {\nif x {\nprintln(1)\n} else {\nprintln(2)\n}\n}\n";
    let expected = "fn f(x: int) {\n    if x {\n        println(1)\n    } else {\n        println(2)\n    }\n}\n";
    assert_eq!(format(source).unwrap(), expected);
}

#[test]
fn keeps_comments_with_the_next_code_line() {
    let source = "// header\nfn main() {\n// note about x\nlet x = 1\n// trailing\n}\n";
    let formatted = format(source).unwrap();
    let expected =
        "// header\nfn main() {\n    // note about x\n    let x = 1\n    // trailing\n}\n";
    assert_eq!(formatted, expected);
}

#[test]
fn converts_hash_comments_to_slashes() {
    let formatted = format("# old style\nfn main() {\n}\n").unwrap();
    assert_eq!(formatted, "// old style\nfn main() {\n}\n");
}

#[test]
fn ignores_braces_inside_strings() {
    let source = "fn main() {\nprintln(\"Point { x: 1, y: 2 }\")\n}\n";
    let formatted = format(source).unwrap();
    assert_eq!(
        formatted,
        "fn main() {\n    println(\"Point { x: 1, y: 2 }\")\n}\n"
    );
}

#[test]
fn collapses_blank_runs_and_trims() {
    let source = "\n\nfn a() {\n}\n\n\n   \nfn b() {\n}\n\n\n";
    let formatted = format(source).unwrap();
    assert_eq!(formatted, "fn a() {\n}\n\nfn b() {\n}\n");
}

#[test]
fn is_idempotent() {
    let source = "fn main() {\n// c\nlet x = { 1 }\n}\n";
    let once = format(source).unwrap();
    let twice = format(&once).unwrap();
    assert_eq!(once, twice);
}

#[test]
fn clamps_negative_levels_on_malformed_input() {
    let formatted = format("}\n}\nfn main() {\n}\n").unwrap();
    assert!(formatted.starts_with("}\n}\nfn main() {\n}\n"));
}
