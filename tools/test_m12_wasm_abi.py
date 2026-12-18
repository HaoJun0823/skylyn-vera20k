import unittest
from m12_wasm_abi import inspect_full,sdk_signatures
from test_m10_acceptance import u,name,section
def binary(world="vera:sim@1.0",bad_import=False,bad_callback=False,imported_callback=False,bad_memory=False):
    callbacks=["on_frame","on_events"] if world=="vera:sim@1.0" else ["client_on_start","client_on_render","client_on_events"]
    def typ(args,ret):return b"\x60"+u(len(args))+bytes(args)+u(len(ret))+bytes(ret)
    ts=[typ([],[] if bad_import else [0x7f]),typ([],[]),
        typ([0x7f,0x7f],[] if not bad_callback else [0x7f]),typ([0x7d,0x7d],[])]
    ids=[1,2] if len(callbacks)==2 else [1,3,2]
    fn="frame" if len(callbacks)==2 else "client_frame"
    im=u(1)+name(world)+name(fn)+b"\0\0"
    ex=u(len(callbacks)+1)+name("memory")+b"\2"+u(int(bad_memory))
    ex+=b"".join(name(c)+b"\0"+u(0 if imported_callback and i==0 else 1+i) for i,c in enumerate(callbacks))
    return b"\0asm\x01\0\0\0"+section(1,u(len(ts))+b"".join(ts))+section(2,im)+section(3,u(len(ids))+bytes(ids))+section(5,b"\1\0\1")+section(7,ex)+section(10,u(len(ids))+b"\2\0\x0b"*len(ids))
class TestM12Abi(unittest.TestCase):
    def test_both_worlds(self):
        for world,callbacks in [("vera:sim@1.0",["on_frame","on_events"]),("vera:client@1.0",["client_on_start","client_on_render","client_on_events"])]:
            r=inspect_full(binary(world),world,callbacks)
            self.assertEqual(set(r["callback_signatures"]),set(callbacks))
            self.assertGreater(len(sdk_signatures(world)),15)
    def test_wrong_boundary(self):
        for flags in ["bad_import","bad_callback","imported_callback","bad_memory"]:
            with self.subTest(flags=flags),self.assertRaises(ValueError):
                inspect_full(binary(**{flags:True}),"vera:sim@1.0",["on_frame","on_events"])
    def test_sdk_pointers_wasm32(self):
        self.assertEqual(sdk_signatures("vera:sim@1.0")["get"],((0x7e,0x7f,0x7f),(0x7f,)))
if __name__=="__main__":unittest.main()
