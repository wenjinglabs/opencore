"""Synthetic protocol fixtures only; not actual Java/world evidence."""
import copy,hashlib,json,os,pathlib,tempfile,unittest
import verify_comparator as v
SIGNALS=[0,1,1,1,2,8,14,15,0,2]
def sample(t,token,n,sig,index=None):
    s={"token":v.PREFIX+token,"game_time":t,"game_time_before":t,"game_time_after":t,"controls_verified":True,"contents_rechecked":True,
       "target_stone_count":n,"stone_count":n,"items":v.expected_items(n),"comparator_output":sig,"dust_power":sig,"comparator_powered":sig>0,"lamp_lit":sig>0}
    if index is not None:s["stage_index"]=index
    return s
def freeze(t):return {"response":"The game is frozen","stable_game_time":t}
def settle(n):return {"requested_ticks":n,"reported_tps":100.0,"reported_mspt":10.0,"wall_ms":100.0}
def synth(start=123):
    ss=[];edits=[]
    for i,(n,sig) in enumerate(zip(v.TOTALS,SIGNALS)):
        t=start+42*i
        if i:
            old=v.TOTALS[i-1];edits.append({"previous_total":old,"target_total":n,"commands":v.commands(old,n),"ordered_barrier_verified":True,
              "frozen_inventory_verified":True,"game_time_before":t-42,"game_time_after":t-42,"unfreeze_response":"The game is running normally","settle":settle(40),"freeze":freeze(t)})
        ss.append(sample(t,f"STAGE_{i}",n,sig,i))
    return {"setup":{"preload":settle(40),"settle":settle(40),"clear_changed_blocks_per_slab":[0]*6},
            "initial_freeze":freeze(start),"counter_schema":{"name":"OutputSignal","tag":"int","initial":0},"samples":ss,"edits":edits}
def fixture(d):
    t=synth();ft=t["samples"][-1]["game_time"];n=v.TOTALS[-1];sig=SIGNALS[-1]
    r={"schema_version":1,"status":"pass","fixture":"chest-inventory-comparator","scope":"dedicated_server_no_players_no_rendering",
       "result_scope":"observed_fullness_signal_no_formula_or_tick_assumption","settings":v.SETTINGS,
       "jar":{"version":"1.21.8","sha1":"6bce4ef400e4efaa63a13d5e6f6b500be969ef81","sha256":"2349d9a8f0d4be2c40e7692890ef46a4b07015e7955b075460d02793be7fbbe7","size_bytes":57555044},
       "geometry":{"origin":v.ORIGIN,"margin_origin":[-16,176,-16],"margin_dimensions":[48]*3,"floors":v.FLOORS,"chest":v.CHEST,
                   "comparator":v.COMP,"dust":v.DUST,"lamp":v.LAMP,"comparator_facing":"west","comparator_mode":"compare","item":"minecraft:stone",
                   "slot_count":27,"stack_limit":64,"target_totals":v.TOTALS,"settle_ticks":40},"runs":[]}
    pal=[];states=[]
    for i in range(4096):
        p=[i%16,192+i//256,(i//16)%16];e=v.desired(p,sig)
        if e not in pal:pal.append(e)
        states.append(pal.index(e))
    for phase in ("temporal","restart"):
        name=f"comparator-private-{phase}-x0-y192-z0.json"
        s={"schema_version":1,"origin":v.ORIGIN,"dimensions":[16]*3,"order":"x-fastest,z-next,y-last","properties_preserved":True,
           "states":states,"palette":pal,"block_entities":[{"id":"minecraft:chest","position":v.CHEST,"items":v.expected_items(n)},
                {"id":"minecraft:comparator","position":v.COMP,"signal":sig,"signal_field":"OutputSignal","signal_tag":"int"}]}
        raw=json.dumps(s).encode();(d/name).write_bytes(raw)
        proof={"phase":phase,"target_cells_verified":4096,"margin_block_cells_verified":110592,"non_air":8,"block_entities_verified":2,
               "stone_count":n,"output_signal":sig,"output_tag":"int","live_saved_exact":True,"snapshot_file":name,"sha256":hashlib.sha256(raw).hexdigest()}
        run={"ready":True,"phase":phase,"reported_server_version":"1.21.8","save_flush":True,"exit_code":0,"saved_state":proof}
        if phase=="temporal":run["timeline"]=t
        else:run.update({"settle":settle(40),"freeze":freeze(ft+42),"restart":sample(ft+42,"RESTART",n,sig)})
        r["runs"].append(run)
    return r
class Tests(unittest.TestCase):
    def test_trace(self):
        o,t=v.trace(synth());self.assertEqual(len(o),10);self.assertEqual(t,123+42*9)
    def test_malformed_typed_slot_clock_and_commands(self):
        for mutate in [
            lambda t:t["samples"][1]["items"][0].update(count=True),
            lambda t:t["samples"][1].update(comparator_powered=1),
            lambda t:t["samples"][1].update(dust_power=2),
            lambda t:t["edits"][2]["commands"].append("unsupported"),
            lambda t:t["edits"][2].update(game_time_after=999),
            lambda t:t["edits"][1].update(frozen_inventory_verified=1),
            lambda t:t["counter_schema"].update(tag="byte"),
            lambda t:t["samples"].pop(),
        ]:
            t=synth();mutate(t)
            with self.assertRaises(v.Invalid):v.trace(t)
    def test_native_model_and_storage(self):
        binary=os.environ.get("CMP_MODEL_BIN");self.assertTrue(binary,"set CMP_MODEL_BIN")
        with tempfile.TemporaryDirectory() as tmp:
            d=pathlib.Path(tmp);r=fixture(d);p=d/"synthetic.json";p.write_text(json.dumps(r))
            out=v.execute(pathlib.Path(binary),p,d);self.assertEqual(out["status"],"pass");self.assertEqual(out["state_mismatches"],0)
            bad=copy.deepcopy(r);bad["runs"][0]["timeline"]["samples"][5].update(comparator_output=9,dust_power=9)
            p.write_text(json.dumps(bad));self.assertEqual(v.execute(pathlib.Path(binary),p,d)["status"],"rejected")
            p.write_text(json.dumps(r));snap=d/"comparator-private-restart-x0-y192-z0.json";s=json.loads(snap.read_text());s["block_entities"][1]["signal_tag"]="byte"
            raw=json.dumps(s).encode();snap.write_bytes(raw)
            with self.assertRaises(v.Invalid):v.execute(pathlib.Path(binary),p,d)
            r["runs"][1]["saved_state"]["sha256"]=hashlib.sha256(raw).hexdigest();p.write_text(json.dumps(r))
            with self.assertRaises(v.Invalid):v.execute(pathlib.Path(binary),p,d)
    def test_dup(self):
        with tempfile.TemporaryDirectory() as tmp:
            p=pathlib.Path(tmp)/"dup";p.write_text('{"x":1,"x":2}')
            with self.assertRaises(v.Invalid):v.load(p)
if __name__=="__main__":unittest.main()
