use lplang_compiler::ast::{AstNode, Item};
use lplang_compiler::lexer::Lexer;
use lplang_compiler::parser::Parser;

fn parse(source: &str) -> (Vec<AstNode<Item>>, bool) {
    let mut lexer = Lexer::new(source, "test.lp");
    let tokens = lexer.tokenize();
    let mut parser = Parser::new(tokens, "test.lp", source);
    let items = parser.parse();
    let errors = parser.take_diagnostics().has_errors();
    (items, errors)
}

#[test]
fn parses_hello_world() {
    let (items, errors) = parse("fn main() {\n    println(\"hello\")\n}\n");
    assert!(!errors, "hello world should parse without diagnostics");
    assert_eq!(items.len(), 1);
    match &items[0].node {
        Item::Fn(function) => {
            assert_eq!(function.name, "main");
            assert_eq!(function.body.stmts.len(), 1);
        }
        other => panic!("expected a function item, got {other:?}"),
    }
}

#[test]
fn reports_incomplete_let() {
    let (_, errors) = parse("fn main() {\n    let x = ;\n}\n");
    assert!(errors, "a missing initializer should be reported");
}

#[test]
fn parses_top_level_script() {
    let (items, errors) = parse("var count = 0\ncount = count + 1\nprintln(count)\n");
    assert!(!errors, "top-level statements should parse");
    assert_eq!(items.len(), 1);
    match &items[0].node {
        Item::Fn(function) => assert_eq!(function.body.stmts.len(), 3),
        other => panic!("expected a synthetic function, got {other:?}"),
    }
}
