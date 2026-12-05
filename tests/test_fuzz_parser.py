"""Randomized robustness checks for the Python Stage 0 frontend.

Arbitrary or malformed input must terminate with either a valid program or
diagnostics, never a hang or an unhandled crash. Mirrors the Rust fuzz test.
"""

import random
import subprocess
import sys
import os
import unittest

REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
ALPHABET = "fn let var (){}[]+-*/%=?!:;,.0123456789 abcxyz\"'\n\t"

PARSE_SCRIPT = (
    "import sys\n"
    "sys.path.insert(0, sys.argv[1])\n"
    "from compiler.lexer import tokenize\n"
    "from compiler.parser import Parser\n"
    "from compiler.diagnostics import DiagnosticBag\n"
    "src = sys.stdin.read()\n"
    "tokens, diags = tokenize(src)\n"
    "Parser(tokens, diags).parse_program()\n"
)


class TestFuzzParser(unittest.TestCase):
    def run_source(self, source):
        return subprocess.run(
            [sys.executable, "-c", PARSE_SCRIPT, REPO],
            input=source,
            capture_output=True,
            text=True,
            timeout=3,
        )

    def test_arbitrary_bytes_terminate(self):
        rng = random.Random(0xC0FFEE)
        for case in range(120):
            length = rng.randrange(0, 64)
            source = "".join(rng.choice(ALPHABET) for _ in range(length))
            try:
                result = self.run_source(source)
            except subprocess.TimeoutExpired:
                self.fail(f"lexer/parser hung on fuzz case {case}: {source!r}")
            self.assertIn(result.returncode, (0, 1))

    def test_malformed_statement_recovery(self):
        for source in (
            "fn bad() {\n    )\n}\n",
            "fn bad() {\n    let x = ;\n}\n",
            "fn main( {\n",
            "let x = 42?\n",
            "))))))",
            "fn f() { if ( } } {",
            "import\n",
        ):
            result = self.run_source(source)
            self.assertIn(result.returncode, (0, 1), source)


if __name__ == "__main__":
    unittest.main()
