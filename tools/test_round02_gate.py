import unittest
from round02_gate import gate

class GateTests(unittest.TestCase):
    def report(self, status="defeat"):
        return {"records": [{"seed": 1, "audit_status": status, "issues": []}],
                "bot_hashes_in_terminal_logs": {"hash": 1}}

    def test_valid_defeat_is_valid_evidence(self):
        self.assertEqual(gate(self.report(), [1]), [])

    def test_invalid_outcomes(self):
        for status in ("bot_stopped", "launch_failure", "wall_timeout",
                       "tick_limit_unresolved", "missing_log"):
            with self.subTest(status=status):
                self.assertTrue(gate(self.report(status), [1]))

    def test_wrong_seed(self):
        self.assertTrue(gate(self.report(), [2]))

    def test_mixed_hash(self):
        r = self.report()
        r["bot_hashes_in_terminal_logs"]["other"] = 1
        self.assertTrue(gate(r, [1]))

    def test_inconsistent_evidence(self):
        r = self.report()
        r["records"][0]["issues"] = ["mismatch"]
        self.assertTrue(gate(r, [1]))
