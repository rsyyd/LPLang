use lplang_compiler::ast::{AstNode, Expr, Item, Pattern};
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

fn top_level_statements<'a>(items: &'a [AstNode<Item>]) -> &'a [lplang_compiler::ast::Stmt] {
    match &items.last().expect("script should exist").node {
        Item::Fn(function) => &function.body.stmts,
        other => panic!("expected a synthetic function, got {other:?}"),
    }
}

#[test]
fn parses_struct_literals_and_field_access() {
    let source = "struct Point {\n    x: int,\n    y: int,\n}\n\
                  fn make(x: int) -> Point {\n    return Point { x: x, y: x }\n}\n\
                  let p = make(1)\nprintln(p.x)\n";
    let (items, errors) = parse(source);
    assert!(!errors, "struct example should parse");
    assert_eq!(items.len(), 3);
    let stmts = top_level_statements(&items);
    assert_eq!(stmts.len(), 2);
    match &stmts[1] {
        lplang_compiler::ast::Stmt::Expr(Expr::Call(_, args)) => match &args[0] {
            Expr::Field(base, name) => {
                assert!(matches!(base.as_ref(), Expr::Var(v) if v == "p"));
                assert_eq!(name, "x");
            }
            other => panic!("expected a field access, got {other:?}"),
        },
        other => panic!("expected an expression statement, got {other:?}"),
    }
}

#[test]
fn parses_enums_paths_and_match() {
    let source = "enum Shape {\n    Circle(int),\n    Rectangle(int, int),\n    Point,\n}\n\
                  fn area(s: Shape) -> int {\n    match s {\n        Circle(r) => { return 3 * r }\n        Point => { return 0 }\n    }\n    return 0\n}\n\
                  let c = Shape::Circle(5)\n";
    let (items, errors) = parse(source);
    assert!(!errors, "enum example should parse");
    assert_eq!(items.len(), 3);
    match &items[0].node {
        Item::Enum(declaration) => {
            assert_eq!(declaration.variants.len(), 3);
            assert_eq!(declaration.variants[1].args.len(), 2);
        }
        other => panic!("expected an enum, got {other:?}"),
    }
    let match_expr = match &items[1].node {
        Item::Fn(function) => match function.body.stmts.first() {
            Some(lplang_compiler::ast::Stmt::Expr(Expr::Match(scrutinee, arms))) => {
                assert!(matches!(scrutinee.as_ref(), Expr::Var(v) if v == "s"));
                arms
            }
            other => panic!("expected a match expression, got {other:?}"),
        },
        other => panic!("expected a function, got {other:?}"),
    };
    assert_eq!(match_expr.len(), 2);
    match &match_expr[0].pattern {
        Pattern::Constructor { path, args } => {
            assert_eq!(path.segments, vec!["Circle".to_string()]);
            assert_eq!(args.len(), 1);
        }
        other => panic!("expected a constructor pattern, got {other:?}"),
    }
    let stmts = top_level_statements(&items);
    match &stmts[0] {
        lplang_compiler::ast::Stmt::Let { value, .. } => {
            assert!(
                matches!(value, Expr::Call(callee, _) if matches!(callee.as_ref(), Expr::Var(v) if v == "Shape::Circle"))
            );
        }
        other => panic!("expected a let statement, got {other:?}"),
    }
}

#[test]
fn parses_lists_tuples_ranges_and_try() {
    let source = "var xs = [1, 2]\nxs[0] = 9\nlet t = (1, \"a\")\nlet e = ()\n\
                  for i in 0..3 { println(i) }\nlet r = fall()?\n";
    let (items, errors) = parse(source);
    assert!(!errors, "collection example should parse");
    let stmts = top_level_statements(&items);
    assert_eq!(stmts.len(), 6);
    assert!(matches!(
        &stmts[0],
        lplang_compiler::ast::Stmt::Let {
            value: Expr::ArrayLit(_),
            ..
        }
    ));
    assert!(matches!(
        &stmts[1],
        lplang_compiler::ast::Stmt::Expr(Expr::Assign(target, _))
            if matches!(target.as_ref(), Expr::Index(_, _))
    ));
    assert!(matches!(
        &stmts[2],
        lplang_compiler::ast::Stmt::Let { value: Expr::TupleLit(values), .. } if values.len() == 2
    ));
    assert!(matches!(
        &stmts[3],
        lplang_compiler::ast::Stmt::Let { value: Expr::TupleLit(values), .. } if values.is_empty()
    ));
    match &stmts[4] {
        lplang_compiler::ast::Stmt::Expr(Expr::For(_, iter, _)) => {
            assert!(matches!(iter.as_ref(), Expr::Range(_, _)));
        }
        other => panic!("expected a for loop, got {other:?}"),
    }
    assert!(matches!(
        &stmts[5],
        lplang_compiler::ast::Stmt::Let {
            value: Expr::Try(_),
            ..
        }
    ));
}

#[test]
fn parses_import_and_async_functions() {
    let source = "import result\n\
                  async fn job(x: int) -> int {\n    return x\n}\n\
                  let t = spawn job(1)\nawait t\n";
    let (items, errors) = parse(source);
    assert!(!errors, "async example should parse");
    assert_eq!(items.len(), 3);
    assert!(matches!(&items[0].node, Item::Use(_)));
    match &items[1].node {
        Item::Fn(function) => assert!(function.is_async),
        other => panic!("expected an async function, got {other:?}"),
    }
    let stmts = top_level_statements(&items);
    assert!(matches!(
        &stmts[0],
        lplang_compiler::ast::Stmt::Let {
            value: Expr::Spawn(_),
            ..
        }
    ));
    assert!(matches!(
        &stmts[1],
        lplang_compiler::ast::Stmt::Expr(Expr::Await(_))
    ));
}

#[test]
fn parses_generic_functions() {
    let (items, errors) = parse("fn identity<T>(x: T) -> T {\n    return x\n}\n");
    assert!(!errors, "generic function should parse");
    match &items[0].node {
        Item::Fn(function) => {
            assert_eq!(function.generics.len(), 1);
            assert_eq!(function.generics[0].name, "T");
        }
        other => panic!("expected a function, got {other:?}"),
    }
}
