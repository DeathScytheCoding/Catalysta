"""Test the docs-only classifier against real disposable Git histories."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

CLASSIFIER = Path(__file__).resolve().parent / 'classify-changes.py'
ALLOW = json.dumps(['README.md', 'docs/*.md'])


class ClassifierTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.git('init', '-q', '-b', 'main')
        self.git('config', 'user.name', 'Test')
        self.git('config', 'user.email', 'test@example.invalid')
        self.write('README.md', 'title')
        self.write('src/code.py', 'pass')
        self.write('docs/guide.md', 'guide')
        self.base = self.commit()

    def git(self, *args):
        return subprocess.check_output(['git', *args], cwd=self.root, text=True, stderr=subprocess.DEVNULL).strip()

    def write(self, path, contents):
        file = self.root / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(contents)

    def commit(self):
        self.git('add', '-A')
        self.git('commit', '-qm', 'test')
        return self.git('rev-parse', 'HEAD')

    def classify(self, head, patterns=ALLOW, base=None):
        return subprocess.check_output([sys.executable, str(CLASSIFIER), base or self.base, head, patterns],
                                       cwd=self.root, text=True).strip()

    def test_docs_only(self):
        self.write('README.md', 'new title')
        self.write('docs/nested/guide with space.md', 'doc')
        self.assertEqual(self.classify(self.commit()), 'docs')

    def test_code_and_latest_docs_commit(self):
        self.write('src/code.py', 'print(1)')
        self.commit()
        self.write('docs/guide.md', 'new guide')
        self.assertEqual(self.classify(self.commit()), 'full')

    def test_unknown_markdown_is_not_docs(self):
        self.write('src/description.md', 'runtime input')
        self.assertEqual(self.classify(self.commit()), 'full')

    def test_rename_code_to_docs_is_not_docs(self):
        self.git('mv', 'src/code.py', 'docs/code.md')
        self.assertEqual(self.classify(self.commit()), 'full')

    def test_rename_docs_to_code_is_not_docs(self):
        self.git('mv', 'docs/guide.md', 'src/guide.py')
        self.assertEqual(self.classify(self.commit()), 'full')

    def test_no_diff_is_full(self):
        self.assertEqual(self.classify(self.base), 'full')

    def test_executable_bit_on_allowlisted_markdown_is_full(self):
        self.git('update-index', '--chmod=+x', 'docs/guide.md')
        self.git('commit', '-qm', 'change mode')
        self.assertEqual(self.classify(self.git('rev-parse', 'HEAD')), 'full')

    def test_missing_ref_and_bad_allowlist_are_full(self):
        self.write('README.md', 'new title')
        head = self.commit()
        self.assertEqual(self.classify(head, base='a' * 40), 'full')
        for bad in ('[]', 'not JSON', '{}', '[1]', '["*"]'):
            with self.subTest(bad=bad):
                self.assertEqual(self.classify(head, bad), 'full')

    def test_workflow_and_version_changes(self):
        self.write('.github/workflows/ci.yml', 'name: ci')
        self.write('VERSION', '1.2.0')
        self.assertEqual(self.classify(self.commit()), 'full')

    def test_merge_base_excludes_unrelated_base_changes(self):
        self.git('switch', '-qc', 'work')
        self.write('README.md', 'new title')
        head = self.commit()
        self.git('switch', '-q', 'main')
        self.write('src/code.py', 'print(2)')
        new_base = self.commit()
        self.assertEqual(self.classify(head, base=new_base), 'docs')


if __name__ == '__main__':
    unittest.main()
