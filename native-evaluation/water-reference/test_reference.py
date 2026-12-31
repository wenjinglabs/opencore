#!/usr/bin/env python3
"""Synthetic exact channel state and strict topology/provenance checks."""
import copy
import hashlib
import json
from pathlib import Path
import sys
import tempfile
import unittest
from verify_reference import prediction,compare_phase,execute,PHASES,scalar,verify_report,Invalid
BINARY=Path(sys.argv[1]) if __name__=="__main__" and len(sys.argv)>1 else None
def synthetic(phase):
    on=phase in ("flowing","restart_flowing")
    # Independent geometry and level formula, no native model data used.
    p=[scalar("air"),scalar("stone")]+[{"id":"minecraft:water","properties":{"level":str(i)}} for i in range(8)]
    cells=[0]*4096
    def put(x,y,z,k):cells[((y-192)*16+z)*16+x]=k
    for x in range(14):
        for z in (7,8,9):put(x,200,z,1)
        for z in (7,9):put(x,201,z,1)
    put(0,201,8,1);put(13,201,8,1)
    if on:
        for i in range(8):put(1+i,201,8,i+2)
    return {"schema_version":1,"origin":[0,192,0],"dimensions":[16,16,16],"order":"x-fastest,z-next,y-last",
            "palette":p,"states":cells,"properties_preserved":True}
def write(d,phase,s):
    f=d/f"water-private-{phase}-x0-y192-z0.json";f.write_text(json.dumps(s));return f
def setblock(s,pos,state):
    x,y,z=pos;s["palette"].append(state);s["states"][((y-192)*16+z)*16+x]=len(s["palette"])-1
@unittest.skipUnless(BINARY,"compiled Rust binary")
class Tests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):cls.pred=prediction(BINARY)
    def test_complete_snapshots(self):
        with tempfile.TemporaryDirectory(prefix="synthetic-water-") as t:
            d=Path(t)
            for phase in PHASES:write(d,phase,synthetic(phase))
            r=execute(BINARY,d);self.assertEqual(r["status"],"pass")
            self.assertEqual(r["total_target_cells_checked"],16384);self.assertEqual(r["mismatches"],0)
    def test_unsupported_topology_and_fluids(self):
        for pos,state,bad in [
            ((6,200,8),scalar("air"),"outside_channel_mismatches"),  # floor hole
            ((6,201,7),scalar("air"),"outside_channel_mismatches"),  # side hole
            ((6,201,9),{"id":"minecraft:water","properties":{"level":"1"}},"unexpected_outside_fluid"),
            ((6,201,8),{"id":"minecraft:water","properties":{"level":"0"}},"channel_state_mismatches"), # extra source
            ((3,201,8),{"id":"minecraft:water","properties":{"level":"8"}},"unsupported_channel_states"),
            ((3,201,8),{"id":"minecraft:water","properties":{"level":"02"}},"unsupported_channel_states"),
            ((3,201,8),{"id":"minecraft:water","properties":{"level":"2","falling":"false"}},"unsupported_channel_states"),
            ((9,201,8),{"id":"minecraft:water","properties":{"level":"7"}},"channel_state_mismatches"),
            ((8,202,8),{"id":"minecraft:oak_leaves","properties":{"distance":"1","persistent":"false","waterlogged":"true"}},"unexpected_outside_fluid"),
            ((0,192,0),scalar("cave_air"),"outside_channel_mismatches")]:
            with tempfile.TemporaryDirectory() as t:
                s=synthetic("flowing");setblock(s,pos,state)
                r=compare_phase(self.pred["flowing"],write(Path(t),"flowing",s))
                self.assertEqual(r["state_mismatches"],1,(pos,state,r));self.assertGreater(r[bad],0)
    def test_reject_wrong_origin_and_incomplete(self):
        for k,v in [("origin",[16,192,0]),("states",[0]*4095),("order","y-first")]:
            with tempfile.TemporaryDirectory() as t:
                s=synthetic("flowing");s[k]=v
                with self.assertRaises(Invalid):compare_phase(self.pred["flowing"],write(Path(t),"flowing",s))
    def test_strict_off_no_residue(self):
        with tempfile.TemporaryDirectory() as t:
            s=synthetic("removed");setblock(s,(8,201,8),{"id":"minecraft:water","properties":{"level":"7"}})
            r=compare_phase(self.pred["removed"],write(Path(t),"removed",s))
            self.assertEqual(r["state_mismatches"],1);self.assertEqual(r["dry_channel_cells"],11)
    def test_report_provenance(self):
        # Synthetic protocol fixture only, not game evidence.
        with tempfile.TemporaryDirectory() as t:
            d=Path(t);runs=[];rs=[]
            for phase in PHASES:
                c=compare_phase(self.pred[phase],write(d,phase,synthetic(phase)));rs.append(c)
                v={"phase":phase,"sha256":c["snapshot_sha256"],"snapshot_file":f"water-private-{phase}-x0-y192-z0.json",
                   "margin_origin":[-16,176,-16],"margin_dimensions":[48,48,48],"target_origin":[0,192,0],
                   "channel_positions":[[i+1,201,8] for i in range(12)],"comparison":"exact",
                   "margin_block_cells_verified":110592,"target_cells_verified":4096,"outside_channel_stone":72,
                   "outside_channel_fluid":0,"holes_or_other_blocks":0,"source_cells":c["source_cells"],"flowing_cells":c["flowing_cells"],
                   "dry_channel_cells":c["dry_channel_cells"],"falling_levels":0,"level_mismatches":0,
                   "observed_levels":c["observed_levels"],"expected_levels":c["expected_levels"]}
                runs.append({"phase":phase,"ready":True,"predicate_verified":True,"save_flush":True,"exit_code":0,
                    "reported_server_version":"1.21.8","preceding_flow_verified":True,"saved_water":v})
            report={"status":"pass","fixture":"water-channel","scope":"dedicated_server_no_players_no_rendering",
                    "jar":{"version":"1.21.8","sha1":"6bce4ef400e4efaa63a13d5e6f6b500be969ef81","size_bytes":57555044},"runs":runs}
            f=d/"synthetic_aggregate.json";f.write_text(json.dumps(report));self.assertEqual(verify_report(f,rs),(442368,True))
            for k,v in [("sha256","0"*64),("margin_block_cells_verified",110591),("target_origin",[0,192.0,0]),
                        ("channel_positions",[[0,0,0]]*12),("outside_channel_fluid",1),("observed_levels",[False]*12)]:
                bad=copy.deepcopy(report);bad["runs"][0]["saved_water"][k]=v;f.write_text(json.dumps(bad))
                with self.assertRaises(Invalid):verify_report(f,rs)
            bad=copy.deepcopy(report);bad["runs"][2]["preceding_flow_verified"]=False;f.write_text(json.dumps(bad))
            with self.assertRaises(Invalid):verify_report(f,rs)
            self.assertEqual(execute(BINARY,d,f)["status"],"rejected")
if __name__=="__main__":unittest.main(argv=[sys.argv[0]])
