"""Offline regression for the byte-preserving archival repair tool."""
import hashlib
import json
import tempfile
import unittest
from pathlib import Path

from restore_legacy_line_endings import restore


class LegacyRepairTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        (self.root / 'legacy/vera20k').mkdir(parents=True)
        self.entries = []

    def add(self, name, actual, expected):
        rel = 'legacy/vera20k/' + name
        path = self.root / rel
        path.write_bytes(actual)
        self.entries.append({'path': rel, 'bytes': len(expected), 'sha256': hashlib.sha256(expected).hexdigest()})
        (self.root / 'legacy/source-manifest.json').write_text(json.dumps({'files': self.entries}), encoding='utf-8')
        return path

    def test_dry_run_then_exact_restore_and_idempotence(self):
        a = self.add('a.rs', b'a\nb\n', b'a\r\nb\r\n')
        b = self.add('b.rs', b'keep\n', b'keep\n')
        self.assertEqual(restore(self.root), ['legacy/vera20k/a.rs'])
        self.assertEqual(a.read_bytes(), b'a\nb\n')
        self.assertEqual(restore(self.root, True), ['legacy/vera20k/a.rs'])
        self.assertEqual(a.read_bytes(), b'a\r\nb\r\n')
        self.assertEqual(b.read_bytes(), b'keep\n')
        self.assertEqual(restore(self.root, True), [])

    def test_unrelated_change_prevents_all_writes(self):
        a = self.add('a.rs', b'a\n', b'a\r\n')
        b = self.add('b.rs', b'changed\n', b'original\r\n')
        with self.assertRaises(ValueError):
            restore(self.root, True)
        self.assertEqual(a.read_bytes(), b'a\n')
        self.assertEqual(b.read_bytes(), b'changed\n')

    def test_invalid_manifest_path_refused(self):
        self.add('a.rs', b'a\n', b'a\r\n')
        self.entries[0]['path'] = 'outside.rs'
        (self.root / 'legacy/source-manifest.json').write_text(json.dumps({'files': self.entries}), encoding='utf-8')
        with self.assertRaises(ValueError):
            restore(self.root, True)


if __name__ == '__main__':
    unittest.main()
