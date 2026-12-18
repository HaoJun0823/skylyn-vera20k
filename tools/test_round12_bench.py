import unittest
from round12_bench import parse, command
H="a"*64
LOG=f"""bot seat=1 house=Computer1 sha256={H} stopped=no stop_tick=-
bot_audit seat=1 add_money=0 add_money_credits=0 ignore_prerequisites=0 instant_production=0 ignore_prerequisites_end=0 instant_production_end=0x0
computer Computer1 (computer, bot) defeated=false
computer Computer2 (computer, Original AI) defeated=true
"""
class TestBench(unittest.TestCase):
    def test_win(self): self.assertEqual(parse(LOG,H,0),"victory")
    def test_stop(self): self.assertEqual(parse(LOG.replace("stopped=no","stopped=yes"),H,0),"bot_evidence_failure")
    def test_hash(self): self.assertEqual(parse(LOG,"b"*64,0),"bot_evidence_failure")
    def test_cheat(self): self.assertEqual(parse(LOG.replace("add_money=0","add_money=1"),H,0),"audit_failure")
    def test_timeout(self): self.assertEqual(parse(LOG,H,None),"wall_timeout")
    def test_unresolved(self): self.assertEqual(parse(LOG.replace("defeated=true","defeated=false"),H,0),"unresolved")
    def test_launch(self): self.assertEqual(parse(LOG,H,1),"launch_or_runtime_failure")
    def test_missing(self): self.assertEqual(parse("",H,0),"bot_evidence_failure")
