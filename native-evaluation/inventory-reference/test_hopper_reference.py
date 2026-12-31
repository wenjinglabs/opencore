#!/usr/bin/env python3
"""Independent synthetic exact hopper trace, malformed contents and proof."""
import copy, hashlib, json
from pathlib import Path
import sys,tempfile,unittest
from verify_hopper import trace,model,execute,items,Invalid
BINARY=Path(sys.argv[1]) if __name__=="__main__" and len(sys.argv)>1 else None
def stack(n):return [] if n==0 else [{"id":"minecraft:stone","slot":0,"count":n}]
def payload(h,c,cd):
    return {"hopper_count":h,"chest_count":c,"hopper_items":stack(h),"chest_items":stack(c),"transfer_cooldown":cd}
def sample(t,h,c,cd,offset=None):
    s={"token":"MCHEADLESS_HOPPER_INITIAL" if offset is None else f"MCHEADLESS_HOPPER_STEP_{offset}",
       "game_time":t,"game_time_before":t,"game_time_after":t,"contents_rechecked":True,"controls_verified":True,**payload(h,c,cd)}
    if offset is not None:
        s["offset_ticks"]=offset
        if offset>0:s["step"]={"request":"tick step 1t","response":"Stepping 1 tick(s)","before_game_time":t-1,"after_game_time":t,"stable_game_time":t}
    return s
def synthetic(t=100):
    offsets=[1,9,17,25];ss=[]
    for i in range(28):
        before=[x for x in offsets if x<=i];n=len(before);cd=max(0,8-(i-before[-1])) if before else 0
        ss.append(sample(t+i,4-n,n,cd,i))
    return {"setup":{},"freeze":{"response":"The game is frozen","stable_game_time":t},
            "initial":sample(t,0,0,0),"insertion":{"request":"item replace block 8 201 8 container.0 with minecraft:stone 4",
            "ordered_barrier_verified":True,"game_time_before":t,"game_time_after":t},"samples":ss,
            "observed_transfer_offsets_ticks":offsets,"first_drained_offset_ticks":25,"unfreeze_response":"The game is running normally",
            "post_unfreeze_settle":{"requested_ticks":20,"reported_tps":100.0,"reported_mspt":10.0,"wall_ms":201.0},
            "final_predicate":{"controls_verified":True,**payload(0,4,0)}}
def fixture(d):
    hp={"enabled":"true","facing":"east"};cp={"facing":"north","type":"single","waterlogged":"false"}
    p=[{"id":"minecraft:air","properties":{}},{"id":"minecraft:stone","properties":{}},
       {"id":"minecraft:hopper","properties":hp},{"id":"minecraft:chest","properties":cp}]
    states=[0]*4096
    for x,y,z,k in [(8,200,8,1),(9,200,8,1),(8,201,8,2),(9,201,8,3)]:states[((y-192)*16+z)*16+x]=k
    s={"schema_version":1,"origin":[0,192,0],"dimensions":[16,16,16],"order":"x-fastest,z-next,y-last","palette":p,"states":states,"properties_preserved":True,
       "block_entities":[{"id":"minecraft:hopper","position":[8,201,8],"items":[],"transfer_cooldown":0},
                         {"id":"minecraft:chest","position":[9,201,8],"items":stack(4),"transfer_cooldown":None}]}
    runs=[]
    for phase in ("temporal","restart"):
        name=f"hopper-private-{phase}-x0-y192-z0.json";f=d/name;f.write_text(json.dumps(s))
        runs.append({"phase":phase,"ready":True,"reported_server_version":"1.21.8","save_flush":True,"exit_code":0,
             "saved_state":{"phase":phase,"target_cells_verified":4096,"margin_block_cells_verified":110592,"non_air":4,
             "block_entities_verified":2,"hopper_count":0,"chest_count":4,"transfer_cooldown":0,
             "snapshot_file":name,"sha256":hashlib.sha256(f.read_bytes()).hexdigest()}})
    runs[0]["timeline"]=synthetic();runs[1]["restart_predicate"]={"controls_verified":True,**payload(0,4,0)}
    runs[1]["settle"]={"requested_ticks":20,"reported_tps":100.0,"reported_mspt":10.0,"wall_ms":201.0}
    return {"schema_version":1,"fixture":"hopper-chest-temporal","scope":"dedicated_server_no_players_no_rendering","status":"pass",
            "jar":{"version":"1.21.8","sha1":"6bce4ef400e4efaa63a13d5e6f6b500be969ef81","size_bytes":57555044},
            "geometry":{"origin":[0,192,0],"margin_origin":[-16,176,-16],"margin_dimensions":[48]*3,
                        "floors":[[8,200,8],[9,200,8]],"hopper":[8,201,8],"chest":[9,201,8],"hopper_properties":hp,"chest_properties":cp,
                        "insert_count":4,"insert_item":"minecraft:stone"},"runs":runs}
class Tests(unittest.TestCase):
    def test_invalid_stacks_and_totals(self):
        for v,n in [([{"slot":1,"id":"minecraft:stone","count":1}],1),([{"slot":0,"id":"minecraft:dirt","count":1}],1),
                    ([{"slot":0,"id":"minecraft:stone","count":True}],1),([{"slot":0,"id":"minecraft:stone","count":1,"components":{}}],1),
                    ([{"slot":0,"id":"minecraft:stone","count":1}]*2,1),([],1),(stack(4),3)]:
            with self.assertRaises(Invalid):items(v,n)
    def test_bad_clock_transfer_and_barrier(self):
        for k,v in [("game_time_before",100),("game_time_after",102),("controls_verified",False),("contents_rechecked",False),("offset_ticks",2),
                    ("transfer_cooldown",False),("chest_count",2)]:
            s=synthetic();s["samples"][1][k]=v
            with self.assertRaises(Invalid):trace(s)
        s=synthetic();s["samples"][1]["step"]["response"]="Stepping 2 tick(s)"
        with self.assertRaises(Invalid):trace(s)
        s=synthetic();s["insertion"]["ordered_barrier_verified"]=False
        with self.assertRaises(Invalid):trace(s)
    @unittest.skipUnless(BINARY,"compiled Rust model")
    def test_actual_protocol_synthetic_and_cooldown_mismatch(self):
        start,actions,obs,final=trace(synthetic());rows=model(BINARY,start,actions+["step"]*20)
        self.assertEqual(rows[:29],obs);self.assertEqual(rows[-1]["transfer_cooldown"],0)
        with tempfile.TemporaryDirectory() as t:
            d=Path(t);r=fixture(d);f=d/"synthetic_report.json";f.write_text(json.dumps(r))
            out=execute(BINARY,f,d);self.assertEqual(out["status"],"pass");self.assertEqual(out["observations_compared"],29)
            r["runs"][0]["timeline"]["samples"][2]["transfer_cooldown"]=6 # same contents, wrong CD
            f.write_text(json.dumps(r));out=execute(BINARY,f,d);self.assertEqual(out["status"],"rejected");self.assertEqual(out["state_mismatches"],1)
    @unittest.skipUnless(BINARY,"compiled Rust model")
    def test_saved_typed_entity_hash_and_contents(self):
        with tempfile.TemporaryDirectory() as t:
            d=Path(t);r=fixture(d);f=d/"synthetic_report.json"
            bad=copy.deepcopy(r);bad["runs"][1]["saved_state"]["sha256"]="0"*64;f.write_text(json.dumps(bad))
            with self.assertRaises(Invalid):execute(BINARY,f,d)
            name=r["runs"][1]["saved_state"]["snapshot_file"];snap=d/name;s=json.loads(snap.read_text())
            s["block_entities"][1]["items"][0]["slot"]=1;snap.write_text(json.dumps(s))
            r["runs"][1]["saved_state"]["sha256"]=hashlib.sha256(snap.read_bytes()).hexdigest();f.write_text(json.dumps(r))
            with self.assertRaises(Invalid):execute(BINARY,f,d)
if __name__=="__main__":unittest.main(argv=[sys.argv[0]])
