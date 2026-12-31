#!/usr/bin/env python3
"""Synthetic exact nibble/fixture protocol tests, no official game execution."""
import copy
import json
from pathlib import Path
import sys
import tempfile
import unittest
from verify_reference import prediction,compare_phase,execute,PHASES,nibble,Invalid,verify_report
BINARY=Path(sys.argv[1]) if __name__=="__main__" and len(sys.argv)>1 else None
def packed(values):
    return {"present":True,"encoding":"nibble-low-even","packed_hex":bytes(a|(b<<4) for a,b in zip(values[::2],values[1::2])).hex(),"values":list(values)}
def absent():
    return {"present":False,"encoding":"nibble-low-even","packed_hex":None,"values":None}
def section(pred):
    return {"schema_version":1,"origin":[0,192,0],"dimensions":[16,16,16],"order":"x-fastest,z-next,y-last",
            "palette":[{"id":"minecraft:"+n,"properties":{}} for n in ("air","stone","glowstone")],
            "states":list(pred["block_ids"]),"properties_preserved":True,"data_version":4440,"chunk_status":"minecraft:full","is_light_on":True,
            "block_light":packed(pred["values"]),"sky_light":absent()}
def write(d,phase,s):
    f=d/f"block-light-private-{phase}-x0-y192-z0.json";f.write_text(json.dumps(s));return f
class Tests(unittest.TestCase):
    def test_nibbles_and_types(self):
        v=[i%16 for i in range(4096)];p=packed(v);self.assertEqual(p["packed_hex"][:4],"1032");self.assertEqual(nibble(p),v)
        self.assertIsNone(nibble(absent()))
        for k,x in [("present",1),("encoding","high-first"),("packed_hex","00"*2048),("values",[True]*4096),("values",[16]*4096),("values",[0]*4095)]:
            q=copy.deepcopy(p);q[k]=x
            with self.assertRaises(Invalid):nibble(q)
    @unittest.skipUnless(BINARY,"compiled Rust fixture binary")
    def test_complete_explicit_and_absent_zero(self):
        pred=prediction(BINARY)
        with tempfile.TemporaryDirectory(prefix="synthetic-light-") as t:
            d=Path(t)
            for phase in PHASES:write(d,phase,section(pred[phase]))
            r=execute(BINARY,d);self.assertEqual(r["status"],"pass");self.assertEqual(r["explicit_block_light_cells_compared"],16384)
            s=section(pred["removed"]);s["block_light"]=absent();write(d,"removed",s)
            r=execute(BINARY,d);self.assertEqual(r["status"],"partial_explicit_only")
            self.assertEqual(r["explicit_block_light_cells_compared"],12288)
            self.assertIsNone(r["phases"][2]["block_light_mismatches"])
            s=section(pred["open"]);s["block_light"]=absent();write(d,"open",s)
            with self.assertRaises(Invalid):execute(BINARY,d)
    @unittest.skipUnless(BINARY,"compiled Rust fixture binary")
    def test_explicit_value_and_material_mutation(self):
        pred=prediction(BINARY)["open"]
        with tempfile.TemporaryDirectory() as t:
            d=Path(t);s=section(pred);values=list(pred["values"]);values[0]=(values[0]+1)%16;s["block_light"]=packed(values)
            s["states"][0]=1
            r=compare_phase(pred,write(d,"open",s));self.assertEqual(r["block_light_mismatches"],1);self.assertEqual(r["block_id_mismatches"],1)
            s["palette"][1]["id"]="minecraft:water"
            with self.assertRaises(Invalid):compare_phase(pred,write(d,"open",s))
    @unittest.skipUnless(BINARY,"compiled Rust fixture binary")
    def test_provenance_mismatch(self):
        # Synthetic report used only to exercise structural cross-checks.
        pred=prediction(BINARY)
        with tempfile.TemporaryDirectory() as t:
            d=Path(t);runs=[];comparisons=[]
            for phase,count in zip(PHASES,[1,82,81,81]):
                c=compare_phase(pred[phase],write(d,phase,section(pred[phase])));comparisons.append(c)
                v={"phase":phase,"sha256":c["snapshot_sha256"],"snapshot_file":f"block-light-private-{phase}-x0-y192-z0.json",
                   "origin":[0,192,0],"target_dimensions":[16,16,16],"margin_origin":[-16,176,-16],"margin_dimensions":[48,48,48],
                   "margin_block_cells_verified":110592,"non_air_blocks_in_margin":count,"data_version":4440,"chunk_status":"minecraft:full",
                   "is_light_on":True,"sky_light_compared":False,"block_light_present":True,"explicit_cells_verified":4096,
                   "comparison":"explicit_nibbles_exact","measured_nonzero_cells":c["observed_nonzero_cells"]}
                runs.append({"phase":phase,"reported_server_version":"1.21.8","ready":True,"blocks_verified":True,"exit_code":0,
                    "block_light_phase":{"phase":phase,"blocks_verified":True,"save_flush":True,"saved_light":v}})
            report={"status":"pass","fixture":"block-light","scope":"dedicated_server_no_players_no_rendering",
                "jar":{"version":"1.21.8","sha1":"6bce4ef400e4efaa63a13d5e6f6b500be969ef81","size_bytes":57555044},"runs":runs}
            f=d/"synthetic_aggregate.json";f.write_text(json.dumps(report));self.assertEqual(verify_report(f,comparisons),442368)
            for key,value in [("sha256","0"*64),("margin_block_cells_verified",110591),("margin_origin",[-16.0,176,-16])]:
                bad=copy.deepcopy(report);bad["runs"][0]["block_light_phase"]["saved_light"][key]=value;f.write_text(json.dumps(bad))
                with self.assertRaises(Invalid):verify_report(f,comparisons)
if __name__=="__main__":unittest.main(argv=[sys.argv[0]])
