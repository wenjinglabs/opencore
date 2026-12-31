#!/usr/bin/env python3
"""Independent synthetic frozen trace and hostile protocol tests."""
import copy
import hashlib
import json
from pathlib import Path
import sys
import tempfile
import unittest
from verify_reference import trace,model,execute,Invalid
BINARY=Path(sys.argv[1]) if __name__=="__main__" and len(sys.argv)>1 else None
def command(t,on):
    return {"source_on":on,"game_time":t,"after_game_time":t,"response":"Changed the block at 8, 200, 8"}
def obs(t,on,lit,token,offset=None,step=False):
    d={"game_time":t,"game_time_after":t,"game_time_before":t,"lamp_lit":lit,"source_on":on,
       "predicate_count":1,"source_predicate_verified":True,"token":token}
    if offset is not None:d["offset_ticks"]=offset
    if step:d["step"]={"request":"tick step 1t","response":"Stepping 1 tick(s)","before_game_time":t-1,"after_game_time":t,"stable_game_time":t}
    return d
def synthetic(t=100):
    base=t+6
    return {"freeze":{"response":"The game is frozen","stable_game_time":t},
            "initial":obs(t,True,True,"MCHEADLESS_LAMP_INITIAL"),
            "removal_command":command(t,False),
            "removal_samples":[obs(t+i,False,i<4,f"MCHEADLESS_LAMP_REMOVE_{i}",i,i>0) for i in range(7)],
            "first_unlit_offset":4,"restore_command":command(base,True),
            "restoration_samples":[obs(base,True,True,"MCHEADLESS_LAMP_RESTORE_0",0)],"first_restored_lit_offset":0,
            "repower_before_due_trial":{"removal_command":command(base,False),"restoration_command":command(base+1,True),
            "repower_offset_ticks":1,"observed_lit_after_repower":True,
            "samples":[obs(base,False,True,"MCHEADLESS_LAMP_CANCEL_REMOVE_0",0),
                       obs(base+1,False,True,"MCHEADLESS_LAMP_CANCEL_REMOVE_1",1,True),
                       obs(base+1,True,True,"MCHEADLESS_LAMP_CANCEL_RESTORE_1",1)]+
                      [obs(base+i,True,True,f"MCHEADLESS_LAMP_CANCEL_POWERED_{i}",i,True) for i in range(2,7)]},
            "unfreeze_response":"The game is running normally","setup":{},"post_unfreeze_settle":{}}
def fixture(d):
    palette=[{"id":"minecraft:air","properties":{}},{"id":"minecraft:redstone_block","properties":{}},
             {"id":"minecraft:redstone_lamp","properties":{"lit":"true"}}]
    ids=[0]*4096;ids[(8*16+8)*16+8]=1;ids[(8*16+8)*16+9]=2
    s={"schema_version":1,"origin":[0,192,0],"dimensions":[16,16,16],"order":"x-fastest,z-next,y-last",
       "palette":palette,"states":ids,"properties_preserved":True}
    runs=[]
    for phase in ("temporal","restart"):
        name=f"lamp-timing-private-{phase}-x0-y192-z0.json";p=d/name;p.write_text(json.dumps(s))
        saved={"phase":phase,"sha256":hashlib.sha256(p.read_bytes()).hexdigest(),"snapshot_file":name,
               "target_cells_verified":4096,"margin_block_cells_verified":110592,"non_air":2,"source_on":True,"lamp_lit":True}
        runs.append({"phase":phase,"reported_server_version":"1.21.8","ready":True,"save_flush":True,"exit_code":0,
                    "saved_state":saved})
    runs[0]["timeline"]=synthetic();runs[1]["restart_predicate_verified"]=True
    report={"schema_version":1,"fixture":"direct-lamp-temporal","scope":"dedicated_server_no_players_no_rendering","status":"pass",
        "jar":{"version":"1.21.8","sha1":"6bce4ef400e4efaa63a13d5e6f6b500be969ef81","size_bytes":57555044},
        "geometry":{"source":[8,200,8],"lamp":[9,200,8],"origin":[0,192,0],"margin_origin":[-16,176,-16],"margin_dimensions":[48,48,48],
                    "scope":"direct adjacent power, single isolated lamp"},"runs":runs}
    return report
class Tests(unittest.TestCase):
    def test_strict_frozen_bracket_steps_and_predicates(self):
        for k,v in [("game_time_before",100),("game_time_after",102),("predicate_count",True),("source_predicate_verified",False),
                    ("token","fake"),("offset_ticks",2)]:
            t=synthetic();t["removal_samples"][1][k]=v
            with self.assertRaises(Invalid):trace(t)
        for k,v in [("response","Stepping 2 tick(s)"),("stable_game_time",102),("before_game_time",99),("request","tick sprint 1t")]:
            t=synthetic();t["removal_samples"][1]["step"][k]=v
            with self.assertRaises(Invalid):trace(t)
        t=synthetic();t["repower_before_due_trial"]["restoration_command"]["game_time"]=108
        with self.assertRaises(Invalid):trace(t)
        t=synthetic();t["repower_before_due_trial"]["samples"].pop()
        with self.assertRaises(Invalid):trace(t)
    @unittest.skipUnless(BINARY,"compiled Rust lamp model")
    def test_independent_synthetic_model(self):
        start,actions,expected=trace(synthetic());actual=model(BINARY,start,actions)
        self.assertEqual(actual,expected);self.assertEqual(len(actual),17)
    @unittest.skipUnless(BINARY,"compiled Rust lamp model")
    def test_strict_full_aggregate_and_due_mismatch(self):
        with tempfile.TemporaryDirectory() as t:
            d=Path(t);r=fixture(d);p=d/"synthetic_report.json";p.write_text(json.dumps(r))
            out=execute(BINARY,p,d);self.assertEqual(out["status"],"pass");self.assertEqual(out["observations_compared"],17)
            # False light at the original off-due tick of repower trial,
            # then relit later: structural bracket valid, model must reject.
            changed=copy.deepcopy(r);changed["runs"][0]["timeline"]["repower_before_due_trial"]["samples"][5]["lamp_lit"]=False
            p.write_text(json.dumps(changed));out=execute(BINARY,p,d)
            self.assertEqual(out["status"],"rejected");self.assertEqual(out["mismatches"],1)
            for k,v in [("exit_code",1),("reported_server_version","1.21.7"),("save_flush",False)]:
                changed=copy.deepcopy(r);changed["runs"][1][k]=v;p.write_text(json.dumps(changed))
                with self.assertRaises(Invalid):execute(BINARY,p,d)
    @unittest.skipUnless(BINARY,"compiled Rust lamp model")
    def test_saved_hash_and_exact_geometry(self):
        with tempfile.TemporaryDirectory() as t:
            d=Path(t);r=fixture(d);p=d/"synthetic_report.json"
            changed=copy.deepcopy(r);changed["runs"][0]["saved_state"]["sha256"]="0"*64;p.write_text(json.dumps(changed))
            with self.assertRaises(Invalid):execute(BINARY,p,d)
            name=r["runs"][1]["saved_state"]["snapshot_file"];snap=d/name;s=json.loads(snap.read_text());s["states"][0]=1;snap.write_text(json.dumps(s))
            r["runs"][1]["saved_state"]["sha256"]=hashlib.sha256(snap.read_bytes()).hexdigest();p.write_text(json.dumps(r))
            with self.assertRaises(Invalid):execute(BINARY,p,d)
if __name__=="__main__":unittest.main(argv=[sys.argv[0]])
