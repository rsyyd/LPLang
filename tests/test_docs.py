import os
import re
import unittest

DOCS_SRC = os.path.join(
    os.path.dirname(os.path.abspath(__file__)), "..", "docs", "src"
)


def read(rel):
    with open(os.path.join(DOCS_SRC, rel), "r", encoding="utf-8") as f:
        return f.read()


class TestDocsSummary(unittest.TestCase):
    def test_every_summary_link_exists(self):
        summary = read("SUMMARY.md")
        missing = []
        for match in re.finditer(r"\]\(([^)]+\.md)\)", summary):
            target = os.path.join(DOCS_SRC, match.group(1))
            if not os.path.exists(target):
                missing.append(match.group(1))
        self.assertEqual(missing, [])

    def test_every_markdown_file_is_linked(self):
        summary = read("SUMMARY.md")
        linked = {
            os.path.normpath(match.group(1))
            for match in re.finditer(r"\]\(([^)]+\.md)\)", summary)
        }
        actual = set()
        for root, _, files in os.walk(DOCS_SRC):
            for name in files:
                if name.endswith(".md"):
                    rel = os.path.relpath(os.path.join(root, name), DOCS_SRC)
                    actual.add(os.path.normpath(rel))
        self.assertEqual(actual - linked - {"SUMMARY.md"}, set())


class TestDocsCodeFences(unittest.TestCase):
    def test_no_hash_comments_inside_code_fences(self):
        offenders = []
        for root, _, files in os.walk(DOCS_SRC):
            for name in files:
                if not name.endswith(".md"):
                    continue
                rel = os.path.relpath(os.path.join(root, name), DOCS_SRC)
                in_fence = False
                for number, line in enumerate(read(rel).split("\n"), start=1):
                    if line.strip().startswith("```"):
                        in_fence = not in_fence
                        continue
                    if in_fence and re.match(r"\s*#", line):
                        offenders.append(f"{rel}:{number}: {line.strip()}")
        self.assertEqual(offenders, [])


if __name__ == "__main__":
    unittest.main()
