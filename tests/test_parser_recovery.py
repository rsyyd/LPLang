import unittest
import sys
import os

sys.path.insert(0, os.path.abspath(os.path.join(os.path.dirname(__file__), "..")))

from compiler.lexer import tokenize
from compiler.parser import Parser
from compiler.typechecker import TypeChecker
from compiler.interpreter import Interpreter


def parse_and_check(source):
    tokens, diags = tokenize(source)
    parser = Parser(tokens, diags)
    ast = parser.parse_program()
    tc = TypeChecker(diags)
    tc.check_program(ast)
    return ast, diags


class TestParserRecovery(unittest.TestCase):
    def test_try_on_int_literal_reports_type_error(self):
        src = """
        fn bad() -> int {
            let x = 42?;
            return x;
        }
        """
        _, diags = parse_and_check(src)
        self.assertTrue(diags.has_errors())
        self.assertTrue(
            any("operator '?' can only be used on Result or Option" in d.message
                for d in diags.items),
            [d.message for d in diags.items],
        )

    def test_try_on_parenthesized_expr_reports_type_error(self):
        src = """
        fn bad() -> int {
            let x = (1 + 2)?;
            return x;
        }
        """
        _, diags = parse_and_check(src)
        self.assertTrue(diags.has_errors())
        self.assertTrue(
            any("operator '?' can only be used on Result or Option" in d.message
                for d in diags.items),
            [d.message for d in diags.items],
        )

    def test_stray_closing_paren_is_a_syntax_error(self):
        src = """
        fn bad() {
            )
        }
        """
        _, diags = parse_and_check(src)
        self.assertTrue(diags.has_errors())
        self.assertFalse(
            any(d.message.startswith("operator '?'") for d in diags.items),
            [d.message for d in diags.items],
        )

    def test_postfix_index_on_string_literal(self):
        src = """
        let first = "abc"[0];
        assert(first == "a", "string index");
        """
        tokens, diags = tokenize(src)
        self.assertFalse(diags.has_errors(), [d.message for d in diags.items])
        parser = Parser(tokens, diags)
        ast = parser.parse_program()
        self.assertFalse(diags.has_errors(), [d.message for d in diags.items])
        Interpreter().eval_program(ast)


if __name__ == "__main__":
    unittest.main()
