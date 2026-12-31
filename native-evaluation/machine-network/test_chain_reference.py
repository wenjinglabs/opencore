"""Synthetic fixture protocol/claim checks; not actual Minecraft evidence."""
import copy,hashlib,json,os,pathlib,tempfile,unittest
import verify_chain as v
def stack(n):return [{"slot":0,"id":"minecraft:stone","count":n}] if n else []
def content(off):
    a=0 if off is None else 4-sum(k<=off for k in v.A_OUT)
    b=0 if off is None else sum(k<=off for k in v.A_OUT)-sum(k<=off for k in v.C_IN)
    c=0 if off is None else sum(k<=off for k in v.C_IN)
    ac=max([max(0,8-(off-k)) for k in v.A_OUT if off is not None and k<=off],default=0)
    bc=max([max(0,7-(off-k)) for k in v.A_OUT if off is not None and k<=off]+[max(0,8-(off-k)) for k in v.C_IN if off is not None and k<=off],default=0)
    return {"a_count":a,"b_count":b,"chest_count":c,"a_items":stack(a),"b_items":stack(b),"chest_items":stack(c),"a_cooldown":ac,"b_cooldown":bc}
def sample(t,token,off,step=False):
    row={"token":token,"game_time":t,"game_time_before":t,"game_time_after":t,"contents_rechecked":True,"controls_verified":True,**content(off)}
    if step:
        row.update({"offset_ticks":off,"observed_a_out":int(off in v.A_OUT),"observed_chest_in":int(off in v.C_IN)})
        if off:row["step"]={"request":"tick step 1t","response":"Stepping 1 tick(s)","before_game_time":t-1,"after_game_time":t,"stable_game_time":t}
    return row
def freeze(t):return {"response":"The game is frozen","stable_game_time":t}
def settle(n):return {"requested_ticks":n,"reported_tps":100.0,"reported_mspt":10.0,"wall_ms":100.0}
def synth(t=123):
    ft=t+57
    return {"setup":{"preload":settle(40),"settle":settle(40),"clear_changed_blocks_per_slab":[0]*6,"container_placement_order":["chest","a","b"]},
            "freeze":freeze(t),"initial":sample(t,"MCHEADLESS_CHAIN_INITIAL",None),
            "insertion":{"request":"item replace block 8 201 8 container.0 with minecraft:stone 4","ordered_barrier_verified":True,"game_time_before":t,"game_time_after":t},
            "samples":[sample(t+i,f"MCHEADLESS_CHAIN_STEP_{i}",i,True) for i in range(35)],
            "observed_a_out_offsets_ticks":v.A_OUT,"observed_chest_in_offsets_ticks":v.C_IN,"coincident_edge_offsets_ticks":[],
            "first_a_empty_offset_ticks":25,"first_drained_offset_ticks":32,"unfreeze_response":"The game is running normally",
            "post_unfreeze_settle":settle(20),"final_freeze":freeze(ft),"final":sample(ft,"MCHEADLESS_CHAIN_FINAL",57)}
def fixture(d):
    t=synth();ft=t["final_freeze"]["stable_game_time"]
    r={"schema_version":1,"status":"pass","fixture":"hopper-chain-temporal","scope":"dedicated_server_no_players_no_rendering",
       "result_scope":"temporal_and_inventories_exact_saved_cooldowns_observed_separately","saved_cooldown_persistence_exact":False,"settings":v.SETTINGS,
       "jar":{"version":"1.21.8","sha1":"6bce4ef400e4efaa63a13d5e6f6b500be969ef81","sha256":"2349d9a8f0d4be2c40e7692890ef46a4b07015e7955b075460d02793be7fbbe7","size_bytes":57555044},
       "geometry":{"origin":v.ORIGIN,"margin_origin":[-16,176,-16],"margin_dimensions":[48]*3,"floors":v.FLOORS,
                   "hopper_a":v.A,"hopper_b":v.B,"hopper_properties":v.HP,"chest":v.C,"chest_properties":v.CP,
                   "insert_item":"minecraft:stone","insert_count":4},"runs":[]}
    states=[0]*4096
    for p in v.FLOORS+[v.A,v.B,v.C]:states[(p[1]-192)*256+p[2]*16+p[0]]=1 if p in v.FLOORS else 3 if p==v.C else 2
    for phase,pair,matches in [("temporal",[0,6],[34]),("restart",[0,0],[])]:
        name=f"hopper-chain-private-{phase}-x0-y192-z0.json"
        s={"schema_version":1,"origin":v.ORIGIN,"dimensions":[16]*3,"order":"x-fastest,z-next,y-last","properties_preserved":True,"states":states,
           "palette":[{"id":"minecraft:air","properties":{}},{"id":"minecraft:stone","properties":{}},{"id":"minecraft:hopper","properties":v.HP},{"id":"minecraft:chest","properties":v.CP}],
           "block_entities":[{"id":"minecraft:hopper","position":v.A,"items":[],"transfer_cooldown":pair[0]},
                             {"id":"minecraft:hopper","position":v.B,"items":[],"transfer_cooldown":pair[1]},
                             {"id":"minecraft:chest","position":v.C,"items":stack(4),"transfer_cooldown":None}]}
        raw=json.dumps(s).encode();(d/name).write_bytes(raw)
        proof={"phase":phase,"target_cells_verified":4096,"margin_block_cells_verified":110592,"non_air":6,"block_entities_verified":3,
               "a_count":0,"b_count":0,"chest_count":4,"a_cooldown":pair[0],"b_cooldown":pair[1],"live_frozen_cooldowns":[0,0],
               "saved_cooldowns_equal_live":pair==[0,0],"matching_temporal_sample_offsets_ticks":matches,"snapshot_file":name,"sha256":hashlib.sha256(raw).hexdigest()}
        run={"ready":True,"phase":phase,"reported_server_version":"1.21.8","save_flush":True,"exit_code":0,"saved_state":proof}
        if phase=="temporal":run["timeline"]=t
        else:run.update({"settle":settle(20),"freeze":freeze(ft+22),"restart":sample(ft+22,"MCHEADLESS_CHAIN_RESTART",79)})
        r["runs"].append(run)
    return r
class ChainTests(unittest.TestCase):
    def test_trace(self):
        st,actions,obs=v.trace(synth());self.assertEqual((st,len(actions),len(obs)),(123,37,37))
    def test_malformed(self):
        for mutate in [
            lambda t:t["samples"][1]["step"].update(after_game_time=True),
            lambda t:t["samples"][2]["a_items"][0].update(count=True),
            lambda t:t["samples"][1].update(observed_a_out=0),
            lambda t:t["samples"].pop(3),
            lambda t:t["samples"][1].update(a_cooldown=9),
            lambda t:t["setup"].update(container_placement_order=["b","a","chest"]),
            lambda t:t.update(first_drained_offset_ticks=31),
            lambda t:t["final"].update(b_cooldown=6),
        ]:
            t=synth();mutate(t)
            with self.assertRaises(v.Invalid):v.trace(t)
    def test_storage_discrepancy_and_native_trace(self):
        binary=os.environ.get("CHAIN_MODEL_BIN");self.assertTrue(binary,"set CHAIN_MODEL_BIN")
        with tempfile.TemporaryDirectory() as tmp:
            d=pathlib.Path(tmp);r=fixture(d);p=d/"synthetic.json";p.write_text(json.dumps(r))
            out=v.execute(pathlib.Path(binary),p,d);self.assertEqual(out["status"],"pass");self.assertEqual(out["state_mismatches"],0)
            self.assertFalse(out["actual_saved_cooldown_persistence_exact"])
            bad=copy.deepcopy(r);bad["runs"][0]["timeline"]["samples"][2]["a_cooldown"]=6;p.write_text(json.dumps(bad))
            self.assertEqual(v.execute(pathlib.Path(binary),p,d)["status"],"rejected")
            bad=copy.deepcopy(r);bad["saved_cooldown_persistence_exact"]=True;p.write_text(json.dumps(bad))
            with self.assertRaises(v.Invalid):v.execute(pathlib.Path(binary),p,d)
            bad=copy.deepcopy(r);bad["runs"][0]["saved_state"]["matching_temporal_sample_offsets_ticks"]=[];p.write_text(json.dumps(bad))
            with self.assertRaises(v.Invalid):v.execute(pathlib.Path(binary),p,d)
            p.write_text(json.dumps(r));snap=d/"hopper-chain-private-temporal-x0-y192-z0.json";s=json.loads(snap.read_text());s["block_entities"][1]["transfer_cooldown"]=0
            raw=json.dumps(s).encode();snap.write_bytes(raw)
            with self.assertRaises(v.Invalid):v.execute(pathlib.Path(binary),p,d)
            r["runs"][0]["saved_state"]["sha256"]=hashlib.sha256(raw).hexdigest();p.write_text(json.dumps(r))
            with self.assertRaises(v.Invalid):v.execute(pathlib.Path(binary),p,d)
    def test_dup(self):
        with tempfile.TemporaryDirectory() as tmp:
            p=pathlib.Path(tmp)/"dup";p.write_text('{"x":1,"x":2}')
            with self.assertRaises(v.Invalid):v.load(p)
if __name__=="__main__":unittest.main()
