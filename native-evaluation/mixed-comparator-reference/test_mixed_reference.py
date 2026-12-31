"""Synthetic exact mixed comparator fixtures, not actual server evidence."""
import copy,hashlib,json,os,pathlib,tempfile,unittest
import verify_mixed as v
SIGNALS=[0,1,1,2,1,2,2,14,15,0,2]
def sample(t,token,label,e,sig,index=None):
    s={"token":v.PREFIX+token,"game_time":t,"game_time_before":t,"game_time_after":t,"controls_verified":True,"contents_rechecked":True,
       "label":label,"item_count":sum(x["count"] for x in e),"stack_count":len(e),"items":copy.deepcopy(e),
       "comparator_output":sig,"dust_power":sig,"comparator_powered":sig>0,"lamp_lit":sig>0}
    if index is not None:s["stage_index"]=index
    return s
def freeze(t):return {"response":"The game is frozen","stable_game_time":t}
def settle(n):return {"requested_ticks":n,"reported_tps":100.0,"reported_mspt":10.0,"wall_ms":100.0}
def synth(start=123):
    ss=[];edits=[];st=v.stages()
    for i,((label,e),sig) in enumerate(zip(st,SIGNALS)):
        t=start+42*i
        if i:
            edits.append({"stage_index":i,"commands":v.commands(st[i-1][1],e),"ordered_barrier_verified":True,"frozen_inventory_verified":True,
                          "game_time_before":t-42,"game_time_after":t-42,"unfreeze_response":"The game is running normally","settle":settle(40),"freeze":freeze(t)})
        ss.append(sample(t,f"STAGE_{i}",label,e,sig,i))
    return {"setup":{"preload":settle(40),"settle":settle(40),"clear_changed_blocks_per_slab":[0]*6},
            "initial_freeze":freeze(start),"counter_schema":{"name":"OutputSignal","tag":"int","initial":0},"samples":ss,"edits":edits}
def fixture(d):
    t=synth();ft=t["samples"][-1]["game_time"];label,e=v.stages()[-1];sig=SIGNALS[-1]
    r={"schema_version":1,"status":"pass","fixture":"mixed-chest-inventory-comparator","scope":"dedicated_server_no_players_no_rendering",
       "result_scope":"observed_mixed_fullness_signal_no_formula_or_tick_assumption","settings":v.SETTINGS,
       "jar":{"version":"1.21.8","sha1":"6bce4ef400e4efaa63a13d5e6f6b500be969ef81","sha256":"2349d9a8f0d4be2c40e7692890ef46a4b07015e7955b075460d02793be7fbbe7","size_bytes":57555044},
       "geometry":{"origin":v.ORIGIN,"margin_origin":[-16,176,-16],"margin_dimensions":[48]*3,"floors":v.FLOORS,"chest":v.CHEST,
                   "comparator":v.COMP,"dust":v.DUST,"lamp":v.LAMP,"comparator_facing":"west","comparator_mode":"compare",
                   "authored_item_stack_limits":v.LIMITS,"slot_count":27,"stages":[{"label":x,"items":y} for x,y in v.stages()],"settle_ticks":40},"runs":[]}
    pal=[];states=[]
    for i in range(4096):
        p=[i%16,192+i//256,(i//16)%16];b=v.desired(p,sig)
        if b not in pal:pal.append(b)
        states.append(pal.index(b))
    for phase in ("temporal","restart"):
        name=f"mixed-comparator-private-{phase}-x0-y192-z0.json"
        s={"schema_version":1,"origin":v.ORIGIN,"dimensions":[16]*3,"order":"x-fastest,z-next,y-last","properties_preserved":True,
           "states":states,"palette":pal,"block_entities":[{"id":"minecraft:chest","position":v.CHEST,"items":e},
                {"id":"minecraft:comparator","position":v.COMP,"signal":sig,"signal_field":"OutputSignal","signal_tag":"int"}]}
        raw=json.dumps(s).encode();(d/name).write_bytes(raw)
        proof={"phase":phase,"target_cells_verified":4096,"margin_block_cells_verified":110592,"non_air":8,"block_entities_verified":2,
               "item_count":81,"stack_count":3,"output_signal":sig,"output_tag":"int","live_saved_exact":True,"snapshot_file":name,"sha256":hashlib.sha256(raw).hexdigest()}
        run={"ready":True,"phase":phase,"reported_server_version":"1.21.8","save_flush":True,"exit_code":0,"saved_state":proof}
        if phase=="temporal":run["timeline"]=t
        else:run.update({"settle":settle(40),"freeze":freeze(ft+42),"restart":sample(ft+42,"RESTART",label,e,sig)})
        r["runs"].append(run)
    return r
class Tests(unittest.TestCase):
    def test_trace_and_exact_normalization(self):
        o,t=v.trace(synth());self.assertEqual(len(o),11);self.assertEqual(t,123+42*10)
        self.assertEqual([v.normalized(e) for _,e in v.stages()],[0,2,8,128,120,124,192,1724,1728,0,192])
    def test_invalid_item_identity_count_clock_and_commands(self):
        for mutate in [
            lambda t:t["samples"][2]["items"][0].update(id="minecraft:stone"),
            lambda t:t["samples"][2]["items"][0].update(count=17),
            lambda t:t["samples"][3]["items"][0].update(count=True),
            lambda t:t["samples"][2].update(comparator_powered=1),
            lambda t:t["samples"][2].update(dust_power=2),
            lambda t:t["edits"][2]["commands"].append("unsupported"),
            lambda t:t["edits"][2].update(game_time_after=999),
            lambda t:t["edits"][1].update(frozen_inventory_verified=1),
            lambda t:t["counter_schema"].update(tag="byte"),
        ]:
            t=synth();mutate(t)
            with self.assertRaises(v.Invalid):v.trace(t)
    def test_native_and_storage(self):
        binary=os.environ.get("MIXED_MODEL_BIN");self.assertTrue(binary,"set MIXED_MODEL_BIN")
        with tempfile.TemporaryDirectory() as tmp:
            d=pathlib.Path(tmp);r=fixture(d);p=d/"synthetic.json";p.write_text(json.dumps(r))
            out=v.execute(pathlib.Path(binary),p,d);self.assertEqual(out["status"],"pass");self.assertEqual(out["state_mismatches"],0)
            bad=copy.deepcopy(r);bad["runs"][0]["timeline"]["samples"][5].update(comparator_output=3,dust_power=3)
            p.write_text(json.dumps(bad));self.assertEqual(v.execute(pathlib.Path(binary),p,d)["status"],"rejected")
            bad=copy.deepcopy(r);bad["geometry"]["authored_item_stack_limits"][v.EGG]=64;p.write_text(json.dumps(bad))
            with self.assertRaises(v.Invalid):v.execute(pathlib.Path(binary),p,d)
            p.write_text(json.dumps(r));snap=d/"mixed-comparator-private-restart-x0-y192-z0.json";s=json.loads(snap.read_text())
            s["block_entities"][0]["items"][1]["id"]="minecraft:stone";raw=json.dumps(s).encode();snap.write_bytes(raw)
            with self.assertRaises(v.Invalid):v.execute(pathlib.Path(binary),p,d)
            r["runs"][1]["saved_state"]["sha256"]=hashlib.sha256(raw).hexdigest();p.write_text(json.dumps(r))
            with self.assertRaises(v.Invalid):v.execute(pathlib.Path(binary),p,d)
    def test_dup(self):
        with tempfile.TemporaryDirectory() as tmp:
            p=pathlib.Path(tmp)/"dup";p.write_text('{"x":1,"x":2}')
            with self.assertRaises(v.Invalid):v.load(p)
if __name__=="__main__":unittest.main()
