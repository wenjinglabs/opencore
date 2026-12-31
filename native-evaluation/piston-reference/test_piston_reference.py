"""Synthetic typed fixture tests (not actual Java/world evidence)."""
import copy,hashlib,json,os,pathlib,tempfile,unittest
import verify_piston as v
def be(role,moved,extending,source,p):
    return {"status":"typed_verified","contents_rechecked":True,"data":{"id":"minecraft:piston","position":v.ROLES[role],
        "facing":5,"facing_tag":"byte","extending":extending,"source":source,"boolean_tag":"byte",
        "progress":p,"progress_decimal":str(p),"progress_tag":"float","moved_state":v.STATES[moved]}}
def pos(phase,i):
    blocks=("piston_retracted","stone","air");b={}
    if phase=="extend":
        if 1<=i<=2:
            blocks=("piston_extended","moving","moving");p=float(i-1)/2
            b={"front":be("front","head_full",True,True,p),"target":be("target","stone",True,False,p)}
        elif i>=3:blocks=("piston_extended","head_full","stone")
    elif phase=="retract":
        if i==0:blocks=("piston_extended","head_full","stone")
        elif i<=2:
            blocks=("moving","air","stone");b={"base":be("base","piston_retracted",False,True,float(i-1)/2)}
        else:blocks=("piston_retracted","air","stone")
    return {role:{"position":v.ROLES[role],"state":s,"moving_be":b.get(role)} for role,s in zip(v.ROLES,blocks)}
def sample(t,token,phase,i,on,off=None):
    s={"token":v.PREFIX+token,"game_time":t,"game_time_before":t,"game_time_after":t,"source_on":on,"source_predicate_verified":True,"positions":pos(phase,i)}
    if off is not None:
        s.update({"offset_ticks":off,"phase_offset_ticks":i})
        if i>0:s["step"]={"request":"tick step 1t","response":"Stepping 1 tick(s)","before_game_time":t-1,"after_game_time":t,"stable_game_time":t}
    return s
def freeze(t):return {"response":"The game is frozen","stable_game_time":t}
def settle(n):return {"requested_ticks":n,"reported_tps":100.0,"reported_mspt":10.0,"wall_ms":100.0}
def toggle(t,on):return {"source_on":on,"game_time_before":t,"game_time_after":t,"response":"Changed the block at 7, 201, 8"}
def synth(t=123):
    return {"setup":{"preload":settle(40),"settle":settle(40),"clear_changed_blocks_per_slab":[0]*6},
        "freeze":freeze(t),"initial":sample(t,"INITIAL","initial",0,False),"power_on":toggle(t,True),
        "extension_samples":[sample(t+i,f"EXTEND_{i}","extend",i,True,i) for i in range(6)],
        "first_extended_settled_phase_offset_ticks":3,"extension_moving_phase_offsets_ticks":[1,2],"power_off":toggle(t+5,False),
        "retraction_samples":[sample(t+5+i,f"RETRACT_{i}","retract",i,False,5+i) for i in range(6)],
        "first_retracted_settled_phase_offset_ticks":3,"retraction_moving_phase_offsets_ticks":[1,2],
        "moving_be_samples":6,"moving_be_typed_verified_samples":6,"moving_be_complete":True,
        "unfreeze_response":"The game is running normally","post_unfreeze_settle":settle(20),"final_freeze":freeze(t+33),"final":sample(t+33,"FINAL","retract",5,False)}
def fixture(d):
    t=synth();ft=t["final"]["game_time"]
    r={"schema_version":1,"status":"pass","fixture":"ordinary-piston-temporal","scope":"dedicated_server_no_players_no_rendering",
       "moving_be_complete":True,"settings":v.SETTINGS,
       "jar":{"version":"1.21.8","sha1":"6bce4ef400e4efaa63a13d5e6f6b500be969ef81","sha256":"2349d9a8f0d4be2c40e7692890ef46a4b07015e7955b075460d02793be7fbbe7","size_bytes":57555044},
       "geometry":{"origin":v.ORIGIN,"margin_origin":[-16,176,-16],"margin_dimensions":[48]*3,**v.ROLES,"power_source":v.SOURCE,
                   "piston_facing":"east","piston_type":"ordinary","pushed_block":"minecraft:stone","power_block":"minecraft:redstone_block"},"runs":[]}
    states=[0]*4096
    for k,n in [("base",1),("target",2)]:
        x,y,z=v.ROLES[k];states[(y-192)*256+z*16+x]=n
    for phase in ("temporal","restart"):
        name=f"piston-private-{phase}-x0-y192-z0.json"
        s={"schema_version":1,"origin":v.ORIGIN,"dimensions":[16]*3,"order":"x-fastest,z-next,y-last","properties_preserved":True,
           "states":states,"palette":[v.STATES[k] for k in ("air","piston_retracted","stone")],"block_entities":[]}
        raw=json.dumps(s).encode();(d/name).write_bytes(raw)
        proof={"phase":phase,"target_cells_verified":4096,"margin_block_cells_verified":110592,"non_air":2,
               "margin_block_entities_verified_empty":True,"snapshot_file":name,"sha256":hashlib.sha256(raw).hexdigest()}
        run={"ready":True,"phase":phase,"reported_server_version":"1.21.8","save_flush":True,"exit_code":0,"saved_state":proof}
        if phase=="temporal":run["timeline"]=t
        else:run.update({"settle":settle(20),"freeze":freeze(ft+22),"restart":sample(ft+22,"RESTART","retract",5,False)})
        r["runs"].append(run)
    return r
class Tests(unittest.TestCase):
    def test_trace(self):
        st,act,obs=v.trace(synth());self.assertEqual((st,len(act),len(obs)),(123,14,14))
    def test_type_clock_and_block_rejects(self):
        def data(t):return t["extension_samples"][1]["positions"]["front"]["moving_be"]["data"]
        for mutate in [
            lambda t:t["power_on"].update(game_time_after=t["power_on"]["game_time_after"]+1),
            lambda t:t["extension_samples"][1]["step"].update(stable_game_time=0),
            lambda t:data(t).update(facing_tag="int"),
            lambda t:data(t).update(facing=True),
            lambda t:data(t).update(extending=1),
            lambda t:data(t).update(progress=0),
            lambda t:data(t).update(progress=-0.0,progress_decimal="-0.0"),
            lambda t:data(t).update(progress=0.25,progress_decimal="0.25"),
            lambda t:data(t).update(moved_state={"id":"minecraft:piston_head","properties":{"facing":"east","short":"true","type":"normal"}}),
            lambda t:t["extension_samples"][1]["positions"]["front"]["moving_be"].update(contents_rechecked=False),
            lambda t:t["retraction_samples"].pop(3),lambda t:t.update(moving_be_complete=False),
        ]:
            t=synth();mutate(t)
            with self.assertRaises(v.Invalid):v.trace(t)
    def test_native_model_and_storage(self):
        binary=os.environ.get("PISTON_MODEL_BIN");self.assertTrue(binary,"set PISTON_MODEL_BIN")
        with tempfile.TemporaryDirectory() as tmp:
            d=pathlib.Path(tmp);r=fixture(d);p=d/"synthetic.json";p.write_text(json.dumps(r))
            out=v.execute(pathlib.Path(binary),p,d);self.assertEqual(out["status"],"pass");self.assertEqual(out["state_mismatches"],0)
            bad=copy.deepcopy(r);data=bad["runs"][0]["timeline"]["extension_samples"][1]["positions"]["front"]["moving_be"]["data"];data["source"]=False
            p.write_text(json.dumps(bad));self.assertEqual(v.execute(pathlib.Path(binary),p,d)["status"],"rejected")
            p.write_text(json.dumps(r));snap=d/"piston-private-restart-x0-y192-z0.json";s=json.loads(snap.read_text())
            s["block_entities"]=[{"id":"minecraft:piston","position":v.ROLES["base"]}]
            raw=json.dumps(s).encode();snap.write_bytes(raw)
            with self.assertRaises(v.Invalid):v.execute(pathlib.Path(binary),p,d)
            r["runs"][1]["saved_state"]["sha256"]=hashlib.sha256(raw).hexdigest();p.write_text(json.dumps(r))
            with self.assertRaises(v.Invalid):v.execute(pathlib.Path(binary),p,d)
    def test_dup(self):
        with tempfile.TemporaryDirectory() as tmp:
            p=pathlib.Path(tmp)/"dup";p.write_text('{"x":1,"x":2}')
            with self.assertRaises(v.Invalid):v.load(p)
if __name__=="__main__":unittest.main()
