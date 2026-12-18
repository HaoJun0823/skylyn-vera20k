"""Pure Python tests: evidence gate and malformed/cross-world WASM input."""
import sys
import tempfile
import unittest
from pathlib import Path
from m10_acceptance import Gates, Reader, abi_names, inspect_wasm

def u(n):
    return bytes([n]) if n < 128 else bytes([(n & 127) | 128])+u(n>>7)
def name(s):
    s=s.encode();return u(len(s))+s
def section(i,b):
    return bytes([i])+u(len(b))+b
def binary(world="vera:sim@1.0",fn="frame",callbacks=("on_frame","on_events"),kind=0):
    imports=u(1)+name(world)+name(fn)+bytes([kind])+u(0)
    exports=u(len(callbacks)+1)+name("memory")+b"\x02\x00"+b"".join(name(c)+b"\x00\x00" for c in callbacks)
    return b"\0asm\x01\0\0\0"+section(2,imports)+section(7,exports)
class GateTest(unittest.TestCase):
    def inspect(self,b):
        return inspect_wasm(b,"vera:sim@1.0",["on_frame","on_events"],abi_names("vera:sim@1.0"))
    def test_names(self):
        self.assertEqual(self.inspect(binary())["imports"],["frame"])
        self.assertIn("client_frame",abi_names("vera:client@1.0"))
    def test_wrong_world_or_unknown_import(self):
        for b in (binary("vera:client@1.0"),binary(fn="action_unknown"),binary(kind=2)):
            with self.assertRaises(ValueError):self.inspect(b)
    def test_truncated_binary_and_missing_export(self):
        for b in (binary()[:-1],binary(callbacks=("on_frame",)),b"\0asm",binary()+section(7,b"\0")):
            with self.assertRaises(ValueError):self.inspect(b)
    def test_bad_uleb(self):
        with self.assertRaises(ValueError):Reader(b"\xff"*6).u32()
    def test_gate_does_not_overwrite_and_distinguishes_failure(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp)/"run";g=Gates(root)
            self.assertEqual(g.run("bad",[sys.executable,"-c","raise SystemExit(9)"]),"FAIL")
            self.assertEqual(g.run("missing",[root/"no-such-command"]),"BLOCKED")
            with self.assertRaises(FileExistsError):Gates(root)
            self.assertEqual(g.rows["bad"]["exit_code"],9)
if __name__=="__main__":
    unittest.main()
