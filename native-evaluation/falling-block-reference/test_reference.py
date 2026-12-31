#!/usr/bin/env python3
"""Independent synthetic trajectory, bitwise and hostile protocol tests."""
import copy
import hashlib
import json
import math
from pathlib import Path
import sys
import tempfile
import unittest
from verify_reference import trace,model,compare,execute,Invalid
BINARY=Path(sys.argv[1]) if __name__=="__main__" and len(sys.argv)>1 else None
def entity(y,v):
    p=[8.5,y,8.5];m=[0.0,v,0.0]
    return {"block_state":"minecraft:sand","position":p,"motion":m,"position_decimal":[repr(x) for x in p],"motion_decimal":[repr(x) for x in m]}
def obs(t,token,original,landed,e,initial=False,offset=None):
    count=0 if e is None else 1
    s={"token":token,"game_time":t,"game_time_before":t,"game_time_after":t,"floor_verified":True,
       "support_present":initial,"intermediate_air_verified":True,"original_sand":original,"landing_sand":landed,
       "entity_count":count,"entity_count_rechecked":count,"entity":e}
    if offset is not None:
        s["offset_ticks"]=offset
        if offset:s["step"]={"request":"tick step 1t","response":"Stepping 1 tick(s)","before_game_time":t-1,
                             "after_game_time":t,"stable_game_time":t}
    return s
def synthetic(start=100):
    # Independent Python binary64 recurrence fitted from the declared fixture.
    # This synthetic trace is never labeled actual Minecraft evidence.
    y=205.0;v=0.0;ss=[]
    for i in range(19):
        e=None
        if 2<=i<16:v-=0.04;y+=v;v*=0.98;e=entity(y,v)
        ss.append(obs(start+i,f"MCHEADLESS_FALL_STEP_{i}",i<2,i>=16,e,offset=i))
    return {"setup":{},"freeze":{"response":"The game is frozen","stable_game_time":start},
            "initial":obs(start,"MCHEADLESS_FALL_INITIAL",True,False,None,initial=True),
            "support_removal":{"game_time_before":start,"game_time_after":start,"response":"Changed the block at 8, 204, 8"},
            "samples":ss,"first_entity_offset_ticks":2,"first_landing_offset_ticks":16,"unfreeze_response":"The game is running normally",
            "post_unfreeze_settle":{},"final_predicate":{"blocks_verified":True,"entity_count":0}}
def fixture(d):
    p=[{"id":"minecraft:"+n,"properties":{}} for n in ("air","stone","sand")]
    states=[0]*4096;states[(8*16+8)*16+8]=1;states[(9*16+8)*16+8]=2
    s={"schema_version":1,"origin":[0,192,0],"dimensions":[16,16,16],"order":"x-fastest,z-next,y-last","palette":p,"states":states,"properties_preserved":True}
    runs=[]
    for phase in ("temporal","restart"):
        name=f"falling-sand-private-{phase}-x0-y192-z0.json";f=d/name;f.write_text(json.dumps(s))
        runs.append({"phase":phase,"ready":True,"reported_server_version":"1.21.8","save_flush":True,"exit_code":0,
            "saved_state":{"phase":phase,"target_cells_verified":4096,"margin_block_cells_verified":110592,"non_air":2,
            "landed_sand":True,"snapshot_file":name,"sha256":hashlib.sha256(f.read_bytes()).hexdigest()}})
    runs[0]["timeline"]=synthetic();runs[1]["restart_predicate"]={"blocks_verified":True,"entity_count":0}
    return {"schema_version":1,"fixture":"falling-sand-temporal","scope":"dedicated_server_no_players_no_rendering","status":"pass",
            "jar":{"version":"1.21.8","sha1":"6bce4ef400e4efaa63a13d5e6f6b500be969ef81","size_bytes":57555044},
            "geometry":{"origin":[0,192,0],"margin_origin":[-16,176,-16],"margin_dimensions":[48,48,48],
                        "floor":[8,200,8],"landing":[8,201,8],"temporary_support":[8,204,8],"original":[8,205,8],
                        "entity_scope":"falling_block entities in controlled overworld 48^3 volume"},"runs":runs}
class Tests(unittest.TestCase):
    def test_reject_wrong_controls_clock_or_entity_count(self):
        for k,v in [("game_time_before",101),("game_time_after",103),("entity_count_rechecked",0),("entity_count",2),
                     ("floor_verified",False),("support_present",True),("intermediate_air_verified",False),("original_sand",True)]:
            t=synthetic();t["samples"][2][k]=v
            with self.assertRaises(Invalid):trace(t)
        t=synthetic();t["samples"][2]["step"]["response"]="Stepping 2 tick(s)"
        with self.assertRaises(Invalid):trace(t)
    def test_reject_bad_numeric_decimals(self):
        for k,v in [("position_decimal",["8.5","204.95","8.5"]),("motion_decimal",["0.0","NaN","0.0"]),
                    ("position",[True,204.96,8.5]),("motion",[0.0,0.0,0.0]),("block_state","minecraft:gravel")]:
            t=synthetic();t["samples"][2]["entity"][k]=v
            with self.assertRaises(Invalid):trace(t)
        t=synthetic();e=t["samples"][2]["entity"];e["position"][0]=8.6;e["position_decimal"][0]="8.6"
        with self.assertRaises(Invalid):trace(t)
    @unittest.skipUnless(BINARY,"compiled Rust falling model")
    def test_exact_binary64_and_one_ulp_mismatch(self):
        t=synthetic();start,actions,expected=trace(t);pred=model(BINARY,start,actions)
        self.assertEqual(compare(expected,pred),(0,84,0,0.0))
        e=t["samples"][5]["entity"];y=math.nextafter(e["position"][1],math.inf);e["position"][1]=y;e["position_decimal"][1]=repr(y)
        _,_,modified=trace(t);sm,n,bm,error=compare(modified,pred)
        self.assertEqual((sm,n,bm),(0,84,1));self.assertGreater(error,0.0)
    @unittest.skipUnless(BINARY,"compiled Rust falling model")
    def test_full_synthetic_provenance_and_saved_state(self):
        with tempfile.TemporaryDirectory() as t:
            d=Path(t);r=fixture(d);f=d/"synthetic_report.json";f.write_text(json.dumps(r))
            a=execute(BINARY,f,d);self.assertEqual(a["status"],"pass");self.assertEqual(a["saved_final_block_cells_compared"],8192)
            bad=copy.deepcopy(r);bad["runs"][1]["restart_predicate"]["entity_count"]=1;f.write_text(json.dumps(bad))
            with self.assertRaises(Invalid):execute(BINARY,f,d)
            bad=copy.deepcopy(r);bad["runs"][0]["saved_state"]["sha256"]="0"*64;f.write_text(json.dumps(bad))
            with self.assertRaises(Invalid):execute(BINARY,f,d)
if __name__=="__main__":unittest.main(argv=[sys.argv[0]])
