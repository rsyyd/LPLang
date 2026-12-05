//! Randomized robustness check: arbitrary input must never panic the lexer
//! or parser, regardless of whether it is valid LPLang.

use lplang_compiler::lexer::Lexer;
use lplang_compiler::parser::Parser;

const ALPHABET: &[u8] =
    b"fn let var ( ) { } [ ] + - * / % = ? ! : ; , . 0 1 2 3 4 5 6 7 8 9 a b c x y z \" ' \n \t";

/// Deterministic LCG so failures are reproducible without a fuzzing corpus.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0
    }

    fn byte(&mut self) -> u8 {
        ALPHABET[(self.next() % ALPHABET.len() as u64) as usize]
    }
}

#[test]
fn arbitrary_input_never_panics_the_lexer_or_parser() {
    let mut rng = Rng(0x5eed);
    for case in 0..4000 {
        let len = (rng.next() % 96) as usize;
        let source: String = (0..len).map(|_| rng.byte() as char).collect();
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut lexer = Lexer::new(&source, "fuzz.lp");
            let tokens = lexer.tokenize();
            let mut parser = Parser::new(tokens, "fuzz.lp", &source);
            let _ = parser.parse();
        }));
        assert!(
            outcome.is_ok(),
            "lexer/parser panicked on fuzz case {case}: {source:?}"
        );
    }
}

#[test]
fn malformed_statement_recovery_does_not_hang_or_panic() {
    // Regression coverage for the parser recovery work: stray closers and
    // half-formed statements must produce diagnostics, never a hang or panic.
    for source in [
        "fn bad() {\n    )\n}\n",
        "fn bad() {\n    let x = ;\n}\n",
        "fn main( {\n",
        "let x = 42?\n",
        "))))))",
        "fn f() { if ( } } {",
        "import\n",
        "enum E { A(int, int) }\nfn f(x: E) { match x { A(a, b) => { return a + b } } }",
    ] {
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut lexer = Lexer::new(source, "bad.lp");
            let tokens = lexer.tokenize();
            let mut parser = Parser::new(tokens, "bad.lp", source);
            let _ = parser.parse();
        }));
        assert!(outcome.is_ok(), "parser panicked on {source:?}");
    }
}
