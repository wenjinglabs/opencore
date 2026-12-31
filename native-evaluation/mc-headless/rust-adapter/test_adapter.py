#!/usr/bin/env python3
"""Synthetic protocol tests and real Rust process; does not read Minecraft files."""
import copy, pathlib, tempfile, unittest, subprocess, json, sys
from adapter import validate, analyze, Invalid
RUST_BIN=None
def section():
    p=[{"id":x,"properties":{}} for x in ["minecraft:air","minecraft:cave_air","minecraft:void_air","minecraft:grass_block","minecraft:dirt","minecraft:stone","minecraft:sand","minecraft:oak_log","minecraft:oak_leaves"]]
    return {"schema_version":1,"origin":[0,96,0],"dimensions":[16,16,16],"order":"x-fastest,z-next,y-last","palette":p,
            "states":[(i*11+i//16)%len(p) for i in range(4096)],"properties_preserved":True}
class Tests(unittest.TestCase):
    def test_strict_and_lossy(self):
        a=section();self.assertEqual(analyze(validate(a))["status"],"ready_for_native_projection")
        a["palette"][7]["properties"]={"axis":"x"}
        r=analyze(validate(a));self.assertEqual(r["reason"],"block_properties_not_represented");self.assertGreater(r["cells_with_nonempty_properties"],0)
        self.assertEqual(analyze(validate(a),True)["status"],"ready_for_native_projection")
    def test_unsupported(self):
        a=section();a["palette"][5]["id"]="minecraft:emerald_block"
        r=analyze(validate(a),True);self.assertEqual(r["reason"],"unsupported_material_ids")
        self.assertGreater(r["unsupported_ids"]["minecraft:emerald_block"],0)
        self.assertTrue(r["occupancy_only"]["complete"]);self.assertFalse(r["native_import_attempted"])
        a["palette"][5]["id"]="minecraft:water"
        r=analyze(validate(a));self.assertFalse(r["occupancy_only"]["complete"]);self.assertIn("minecraft:water",r["occupancy_only"]["unclassified_ids"])
    def test_invalid(self):
        for k,v in [("states",[0]*4095),("states",[False]*4096),("dimensions",[16,16,True]),("order","y-first"),("properties_preserved",False),("origin",[1,0,0])]:
            a=section();a[k]=v
            with self.assertRaises(Invalid):validate(a)
    def test_rust_cli(self):
        if RUST_BIN is None:self.skipTest("optional compiled Rust adapter path")
        with tempfile.TemporaryDirectory(prefix="synthetic-section-") as t:
            f=pathlib.Path(t)/"fixture.json";f.write_text(json.dumps(section()))
            p=subprocess.run([sys.executable,str(pathlib.Path(__file__).with_name("adapter.py")),"--section",str(f),"--rust-bin",RUST_BIN],capture_output=True,text=True)
            self.assertEqual(p.returncode,0,p.stdout);r=json.loads(p.stdout)
            self.assertEqual(r["native"]["section_cells_verified"],4096);self.assertEqual(r["native"]["native_world_cells_verified"],24576)
if __name__=="__main__":
    RUST_BIN=sys.argv[1] if len(sys.argv)>1 else None
    unittest.main(argv=[sys.argv[0]])
