#!/usr/bin/env python3
"""Python contract tests for the installer/log gate, not Rust simulation tests."""
import unittest
from pathlib import Path
import sys
import zipfile
import io
sys.path.insert(0,str(Path(__file__).resolve().parent))
from prepare_native_smoke import entries, PREFIX, patches, BASE, replace_once
from run_native_smoke import validate_trace

GOOD=[
    "SKYLYN_SMOKE armed actor=7 from=2,3 to=5,3 tick=10",
    "SKYLYN_SMOKE staged actor=7 to=5,3 tick=10",
    "SKYLYN_SMOKE queued actor=7 to=5,3 tick=10",
    "SKYLYN_SMOKE arrived actor=7 to=5,3 tick=42",
]
class NativeContract(unittest.TestCase):
    def test_positive_and_noise(self):
        self.assertEqual(validate_trace(["engine boot",*GOOD,"match end"]),(7,(5,3),10,42))
    def test_missing_receipt(self):
        with self.assertRaises(ValueError): validate_trace([GOOD[0],GOOD[1],GOOD[3]])
    def test_receipt_not_arrival(self):
        with self.assertRaises(ValueError): validate_trace(GOOD[:-1])
    def test_duplicate_or_reordered(self):
        for lines in [GOOD+[GOOD[-1]], [GOOD[0],GOOD[2],GOOD[1],GOOD[3]]]:
            with self.assertRaises(ValueError): validate_trace(lines)
    def test_wrong_actor_or_cell(self):
        for bad in [GOOD[2].replace("actor=7","actor=8"), GOOD[2].replace("to=5,3","to=3,5")]:
            with self.assertRaises(ValueError): validate_trace([*GOOD[:2],bad,GOOD[3]])
    def test_late_or_same_tick(self):
        for t in [10,491]:
            with self.assertRaises(ValueError): validate_trace([*GOOD[:3],GOOD[3].replace("42",str(t))])
    def test_native_failure_never_passes(self):
        with self.assertRaises(ValueError): validate_trace(GOOD+["SKYLYN_SMOKE failed reason=native_refused"])
    def test_same_origin_not_move(self):
        with self.assertRaises(ValueError): validate_trace([GOOD[0].replace("from=2,3","from=5,3"),*GOOD[1:]])
    def test_changed_baseline_rejected(self):
        with self.assertRaises(ValueError): patches({name:b"wrong" for name in BASE})
    def test_ambiguous_anchor_rejected(self):
        with self.assertRaises(ValueError): replace_once("a a","a","b")
    def test_unsafe_zip_rejected(self):
        for name in [PREFIX+"/../escape", PREFIX+"/_skylyn_native/file", "unrelated/file"]:
            b=io.BytesIO()
            with zipfile.ZipFile(b,"w") as z: z.writestr(name,"a")
            with zipfile.ZipFile(b) as z:
                with self.assertRaises(ValueError): list(entries(z))
    def test_native_handoff_trace_never_passes(self):
        with self.assertRaises(ValueError): validate_trace([*GOOD[:3],"SKYLYN_SMOKE failed actor=7 to=5,3 reason=player_handoff"])
if __name__=="__main__": unittest.main()
