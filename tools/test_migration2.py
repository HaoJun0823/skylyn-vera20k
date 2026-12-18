import tempfile
import unittest
from pathlib import Path
import migration2_native_trace as native
import migration2_trace_compare as trace

class NativePatch(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.paths = (native.BRAIN, native.BOARD, native.ASSIST)
        for path in self.paths:
            target = self.root / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes((native.LEGACY / path).read_bytes())
    def tearDown(self):
        self.tmp.cleanup()
    def test_apply_revert(self):
        before = [(self.root / p).read_bytes() for p in self.paths]
        self.assertEqual(native.apply(self.root, check=True), 3)
        self.assertEqual([(self.root / p).read_bytes() for p in self.paths], before)
        self.assertEqual(native.apply(self.root), 3)
        self.assertEqual(native.apply(self.root), 0)
        self.assertEqual(native.apply(self.root, revert=True), 3)
        self.assertEqual([(self.root / p).read_bytes() for p in self.paths], before)
    def test_modified_source_refused_without_partial_writes(self):
        target = self.root / native.ASSIST
        target.write_bytes(target.read_bytes() + b"\n// unrelated change\n")
        before = [(self.root / p).read_bytes() for p in self.paths]
        with self.assertRaises(ValueError):
            native.apply(self.root)
        self.assertEqual([(self.root / p).read_bytes() for p in self.paths], before)
    def test_crlf_roundtrip(self):
        for p in self.paths:
            f = self.root / p
            f.write_bytes(f.read_bytes().replace(b"\r\n", b"\n").replace(b"\n", b"\r\n"))
        before = [(self.root / p).read_bytes() for p in self.paths]
        self.assertEqual(native.apply(self.root), 3)
        self.assertEqual(native.apply(self.root, revert=True), 3)
        self.assertEqual([(self.root / p).read_bytes() for p in self.paths], before)

class TraceCompare(unittest.TestCase):
    def test_compare(self):
        a = {("v4", "h", 1): [("input", "a")]}
        self.assertEqual(trace.compare(a, a)["status"], "same_recorded_payloads")
        self.assertEqual(trace.compare(a, {("skylyn", "h", 1): []})["status"], "incomparable")
        b = {("v4", "h", 1): [("input", "b")]}
        self.assertEqual(trace.compare(a, b)["frame"], ("v4", "h", 1))
        self.assertEqual(trace.compare(a, {("v4", "h", 2): []})["reason"], "missing frame")
    def test_load(self):
        with tempfile.TemporaryDirectory() as d:
            f = Path(d) / "trace.log"
            f.write_text("noise\n" + "".join(
                f"SKYLYN_M02\t1\tv4\th\t7\t{s}\tdata\n" for s in trace.REQUIRED["v4"]
            ), encoding="utf-8")
            self.assertEqual(len(trace.load(f)), 1)
            f.write_text(f.read_text() + "SKYLYN_M02\t1\tv4\th\t7\tqueued\tdata\n")
            with self.assertRaises(ValueError):
                trace.load(f)
    def test_empty_and_truncated(self):
        with tempfile.TemporaryDirectory() as d:
            f = Path(d) / "trace.log"
            f.write_text("noise")
            with self.assertRaises(ValueError):
                trace.load(f)
            f.write_text("SKYLYN_M02\t1\tskylyn\t1\t2\tinput\tdata\n")
            with self.assertRaises(ValueError):
                trace.load(f)

if __name__ == "__main__":
    unittest.main()
