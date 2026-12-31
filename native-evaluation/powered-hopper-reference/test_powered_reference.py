"""Synthetic fixture tests only; no official Java or actual world evidence."""
import copy,hashlib,json,os,pathlib,tempfile,unittest
import verify_powered as v
def stack(n):return [{"slot":0,"id":"minecraft:stone","count":n}] if n else []
def sample(t,token,h,c,cd,power,g=None,phase=None):
    s={"token":v.PREFIX+token,"game_time":t,"game_time_before":t,"game_time_after":t,"contents_rechecked":True,
       "controls_verified":True,"source_present":power,"hopper_enabled":not power,"hopper_count":h,"chest_count":c,
       "transfer_cooldown":cd,"hopper_items":stack(h),"chest_items":stack(c)}
    if g is not None:s.update({"offset_ticks":g,"phase_offset_ticks":phase})
    if phase is not None and phase>0:s["step"]={"request":"tick step 1t","response":"Stepping 1 tick(s)","before_game_time":t-1,"after_game_time":t,"stable_game_time":t}
    return s
def freeze(t):return {"response":"The game is frozen","stable_game_time":t}
def settle(n):return {"requested_ticks":n,"reported_tps":100.0,"reported_mspt":10.0,"wall_ms":100.0}
def toggle(t,p):return {"source_present":p,"game_time_before":t,"game_time_after":t,"response":"Changed the block at 7, 201, 8"}
def synth(t=123):
    resume=[]
    for i in range(20):
        n=sum(k<=i for k in v.RESUME);last=max([k for k in v.RESUME if k<=i],default=None)
        cd=max(0,8-(i-last)) if last is not None else 0
        resume.append(sample(t+11+i,f"RESUME_{i}",3-n,1+n,cd,False,11+i,i))
    return {"setup":{"preload":settle(40),"settle":settle(40),"clear_changed_blocks_per_slab":[0]*6},
            "freeze":freeze(t),"initial":sample(t,"INITIAL",0,0,0,False),
            "insertion":{"request":"item replace block 8 201 8 container.0 with minecraft:stone 4","ordered_barrier_verified":True,"game_time_before":t,"game_time_after":t},
            "before_power_samples":[sample(t,"BEFORE_0",4,0,0,False,0,0),sample(t+1,"BEFORE_1",3,1,8,False,1,1)],
            "power_on":toggle(t+1,True),"powered_samples":[sample(t+1+i,f"LOCKED_{i}",3,1,max(0,8-i),True,1+i,i) for i in range(11)],
            "power_off":toggle(t+11,False),"resume_samples":resume,"initial_transfer_offset_ticks":1,
            "first_powered_cooldown_nonpositive_phase_offset_ticks":8,"powered_hold_after_expiry_ticks":2,
            "resume_transfer_phase_offsets_ticks":v.RESUME,"first_resume_transfer_phase_offset_ticks":1,"first_drained_phase_offset_ticks":17,"first_drained_offset_ticks":28,
            "unfreeze_response":"The game is running normally","post_unfreeze_settle":settle(20),"final_freeze":freeze(t+52),"final":sample(t+52,"FINAL",0,4,0,False)}
def fixture(d):
    t=synth();ft=t["final"]["game_time"]
    r={"schema_version":1,"status":"pass","fixture":"powered-hopper-temporal","scope":"dedicated_server_no_players_no_rendering",
       "result_scope":"live_temporal_and_inventories_exact_saved_cooldown_observed_separately","saved_cooldown_persistence_exact":True,"settings":v.SETTINGS,
       "jar":{"version":"1.21.8","sha1":"6bce4ef400e4efaa63a13d5e6f6b500be969ef81","sha256":"2349d9a8f0d4be2c40e7692890ef46a4b07015e7955b075460d02793be7fbbe7","size_bytes":57555044},
       "geometry":{"origin":v.ORIGIN,"margin_origin":[-16,176,-16],"margin_dimensions":[48]*3,"floors":v.FLOORS,"hopper":v.H,"hopper_facing":"east","chest":v.C,
                   "chest_properties":v.CP,"insert_item":"minecraft:stone","insert_count":4,"power_source":v.SOURCE,"source_block":"minecraft:redstone_block"},"runs":[]}
    states=[0]*4096
    for p in v.FLOORS+[v.H,v.C]:states[(p[1]-192)*256+p[2]*16+p[0]]=1 if p in v.FLOORS else 3 if p==v.C else 2
    for phase in ("temporal","restart"):
        name=f"powered-hopper-private-{phase}-x0-y192-z0.json"
        s={"schema_version":1,"origin":v.ORIGIN,"dimensions":[16]*3,"order":"x-fastest,z-next,y-last","properties_preserved":True,"states":states,
           "palette":[{"id":"minecraft:air","properties":{}},{"id":"minecraft:stone","properties":{}},{"id":"minecraft:hopper","properties":v.HP},{"id":"minecraft:chest","properties":v.CP}],
           "block_entities":[{"id":"minecraft:hopper","position":v.H,"items":[],"transfer_cooldown":0},{"id":"minecraft:chest","position":v.C,"items":stack(4),"transfer_cooldown":None}]}
        raw=json.dumps(s).encode();(d/name).write_bytes(raw)
        proof={"phase":phase,"target_cells_verified":4096,"margin_block_cells_verified":110592,"non_air":4,"block_entities_verified":2,
               "hopper_count":0,"chest_count":4,"transfer_cooldown":0,"live_frozen_cooldown":0,"saved_cooldown_equal_live":True,
               "matching_temporal_sample_tokens":[v.PREFIX+"FINAL"],"snapshot_file":name,"sha256":hashlib.sha256(raw).hexdigest()}
        run={"ready":True,"phase":phase,"reported_server_version":"1.21.8","save_flush":True,"exit_code":0,"saved_state":proof}
        if phase=="temporal":run["timeline"]=t
        else:run.update({"settle":settle(20),"freeze":freeze(ft+22),"restart":sample(ft+22,"RESTART",0,4,0,False)})
        r["runs"].append(run)
    return r
class Tests(unittest.TestCase):
    def test_trace(self):
        st,actions,obs=v.trace(synth());self.assertEqual((st,len(actions),len(obs)),(123,35,35))
    def test_strict_phase_and_clock(self):
        for mutate in [
            lambda t:t["power_on"].update(game_time_after=t["power_on"]["game_time_after"]+1),
            lambda t:t["power_off"].update(source_present=0),
            lambda t:t["powered_samples"][8].update(transfer_cooldown=1),
            lambda t:t["powered_samples"][0].update(hopper_enabled=True),
            lambda t:t["powered_samples"][9].update(phase_offset_ticks=8),
            lambda t:t["resume_samples"][1]["step"].update(stable_game_time=0),
            lambda t:t["resume_samples"][0]["hopper_items"][0].update(count=True),
            lambda t:t["resume_samples"].pop(3),
        ]:
            t=synth();mutate(t)
            with self.assertRaises(v.Invalid):v.trace(t)
    def test_live_and_storage(self):
        binary=os.environ.get("POWER_MODEL_BIN");self.assertTrue(binary,"set POWER_MODEL_BIN")
        with tempfile.TemporaryDirectory() as tmp:
            d=pathlib.Path(tmp);r=fixture(d);p=d/"synthetic.json";p.write_text(json.dumps(r));out=v.execute(pathlib.Path(binary),p,d)
            self.assertEqual(out["status"],"pass");self.assertEqual(out["state_mismatches"],0);self.assertTrue(out["actual_saved_cooldown_persistence_exact"])
            bad=copy.deepcopy(r);bad["runs"][0]["timeline"]["resume_samples"][2]["transfer_cooldown"]=6;p.write_text(json.dumps(bad))
            self.assertEqual(v.execute(pathlib.Path(binary),p,d)["status"],"rejected")
            bad=copy.deepcopy(r);bad["saved_cooldown_persistence_exact"]=False;p.write_text(json.dumps(bad))
            with self.assertRaises(v.Invalid):v.execute(pathlib.Path(binary),p,d)
            p.write_text(json.dumps(r));snap=d/"powered-hopper-private-temporal-x0-y192-z0.json";s=json.loads(snap.read_text());s["block_entities"][0]["transfer_cooldown"]=6
            raw=json.dumps(s).encode();snap.write_bytes(raw)
            with self.assertRaises(v.Invalid):v.execute(pathlib.Path(binary),p,d)
            # Valid separately classified stored discrepancy: not claimed as
            # exact storage, while actual live model trace can still match.
            proof=r["runs"][0]["saved_state"];proof.update({"sha256":hashlib.sha256(raw).hexdigest(),"transfer_cooldown":6,"saved_cooldown_equal_live":False,
                "matching_temporal_sample_tokens":[v.PREFIX+"RESUME_19"]})
            r["saved_cooldown_persistence_exact"]=False;p.write_text(json.dumps(r))
            out=v.execute(pathlib.Path(binary),p,d)
            self.assertEqual(out["status"],"pass");self.assertFalse(out["actual_saved_cooldown_persistence_exact"])
    def test_dup(self):
        with tempfile.TemporaryDirectory() as tmp:
            p=pathlib.Path(tmp)/"dup";p.write_text('{"x":1,"x":2}')
            with self.assertRaises(v.Invalid):v.load(p)
if __name__=="__main__":unittest.main()
