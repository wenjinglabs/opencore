"""Synthetic protocol fixtures only; no Java/server/world data or actual claim."""
import copy,json,pathlib,tempfile,unittest,os,hashlib
import verify_furnace as v
def content(off):
    inserted=off is not None
    counts=[int(inserted and off<200),int(off==0),int(inserted and off>=200)]
    return {"items":[v.typed_item(i) for i,n in enumerate(counts) if n],
            **dict(zip(v.COUNTS,counts)),"lit":inserted and 1<=off<=1600,
            "counters":{"cook_spent":off if inserted and 1<=off<200 else 0,
                        "cook_total":200 if inserted else 0,"fuel_remaining":max(0,1601-off) if inserted and off>0 else 0,
                        "fuel_total":1600 if inserted and off>0 else 0}}
def sample(t,token,off,offset=None,prev=None):
    r={**content(off),"token":token,"game_time":t,"game_time_before":t,"game_time_after":t,
       "controls_verified":True,"contents_rechecked":True}
    if offset is not None:r["offset_ticks"]=offset
    if prev is not None:
        n=t-prev;r["step"]={"requested_ticks":n,"request":f"tick step {n}t","response":f"Stepping {n} tick(s)","before_game_time":prev,"after_game_time":t,"stable_game_time":t}
    return r
def freeze(t):return {"response":"The game is frozen","stable_game_time":t}
def settle(n):return {"reported_tps":100.0,"reported_mspt":10.0,"wall_ms":100.0,"requested_ticks":n}
def synth(start=1234):
    last=0;samples=[]
    for i,off in enumerate(v.OFFSETS):
        samples.append(sample(start+off,f"MCHEADLESS_FURNACE_STEP_{off}",off,off,start+last if i else None));last=off
    final=start+last+1421
    t={"counter_schema":{k:{"name":name,"initial":0,"tag":"short"} for k,name in v.FIELDS.items()},
       "setup":{"clear_changed_blocks_per_slab":[0]*6,"preload":settle(40),"settle":settle(40)},
       "freeze":freeze(start),"initial":sample(start,"MCHEADLESS_FURNACE_INITIAL",None),
       "insertion":{"commands":v.COMMANDS,"ordered_barrier_verified":True,"game_time_before":start,"game_time_after":start},
       "samples":samples,"first_ignition_offset_ticks":1,"first_output_offset_ticks":200,
       "unfreeze_response":"The game is running normally","settle_remaining_fuel":settle(1419),
       "final_freeze":freeze(final),"final":sample(final,"MCHEADLESS_FURNACE_FINAL",1623)}
    return t,final
def fixture(dir):
    t,final=synth()
    r={"schema_version":1,"status":"pass","scope":"dedicated_server_no_players_no_rendering","fixture":"furnace-temporal",
       "jar":{"version":"1.21.8","sha1":"6bce4ef400e4efaa63a13d5e6f6b500be969ef81","size_bytes":57555044,"sha256":v.JAR_SHA256},"settings":v.SETTINGS,
       "geometry":{"floor":v.FLOOR,"furnace":v.FURNACE,"furnace_facing":"north","input":v.typed_item(0),"fuel":v.typed_item(1),
                   "output":v.typed_item(2),"margin_dimensions":[48]*3,"margin_origin":[-16,176,-16],"origin":v.ORIGIN},
       "runs":[]}
    states=[0]*4096;states[(200-192)*256+8*16+8]=1;states[(201-192)*256+8*16+8]=2
    cs=content(1623);s={"schema_version":1,"origin":v.ORIGIN,"dimensions":[16]*3,"order":"x-fastest,z-next,y-last",
        "palette":[{"id":"minecraft:air","properties":{}},{"id":"minecraft:stone","properties":{}},{"id":"minecraft:furnace","properties":{"facing":"north","lit":"false"}}],
        "states":states,"properties_preserved":True,"block_entities":[{"id":"minecraft:furnace","position":v.FURNACE,"items":cs["items"],"counters":cs["counters"]}]}
    for p in ["temporal","restart"]:
        name=f"furnace-private-{p}-x0-y192-z0.json";raw=json.dumps(s).encode();(dir/name).write_bytes(raw)
        proof={"block_entities_verified":1,"counters":cs["counters"],"items":cs["items"],"margin_block_cells_verified":110592,
               "non_air":2,"phase":p,"sha256":hashlib.sha256(raw).hexdigest(),"snapshot_file":name,"target_cells_verified":4096}
        run={"phase":p,"ready":True,"save_flush":True,"exit_code":0,"reported_server_version":"1.21.8","saved_state":proof}
        if p=="temporal":run["timeline"]=t
        else:run.update({"settle":settle(20),"freeze":freeze(final+22),"restart":sample(final+22,"MCHEADLESS_FURNACE_RESTART",1645)})
        r["runs"].append(run)
    return r
class TraceTests(unittest.TestCase):
    def test_exact_protocol_fixture(self):
        t,_=synth();start,actions,obs=v.trace(t);self.assertEqual((start,len(actions),len(obs)),(1234,12,12))
        self.assertEqual(actions[-1],"step\t1421")
    def test_strict_schema_and_clock(self):
        for mutate in [
            lambda t:t["counter_schema"]["cook_spent"].update(tag="int"),
            lambda t:t["samples"][2]["step"].update(requested_ticks=True),
            lambda t:t["samples"][2].update(game_time_after=t["samples"][2]["game_time"]+1),
            lambda t:t["samples"][1].update(lit=1),
            lambda t:t["samples"][0]["items"][0].update(count=True),
            lambda t:t["samples"][7]["items"][0].update(extra={}),
            lambda t:t["samples"].pop(4),
            lambda t:t["final"]["counters"].update(fuel_total=1600.0),
            lambda t:t["settle_remaining_fuel"].update(requested_ticks=1418),
            lambda t:t["insertion"].update(ordered_barrier_verified=1),
        ]:
            t,_=synth();mutate(t)
            with self.assertRaises(v.Invalid):v.trace(t)
    def test_roundtrip_and_reject_corruption(self):
        binary=os.environ.get("FURNACE_MODEL_BIN");self.assertTrue(binary,"set FURNACE_MODEL_BIN to host model")
        with tempfile.TemporaryDirectory() as tmp:
            d=pathlib.Path(tmp);r=fixture(d);p=d/"synthetic-report.json";p.write_text(json.dumps(r))
            out=v.execute(pathlib.Path(binary),p,d);self.assertEqual(out["status"],"pass");self.assertEqual(out["state_mismatches"],0)
            # Valid shape but changed observed progress: must be a model mismatch,
            # not accepted just because clocks and inventory match.
            bad=copy.deepcopy(r);bad["runs"][0]["timeline"]["samples"][3]["counters"]["cook_spent"]+=1;p.write_text(json.dumps(bad))
            self.assertEqual(v.execute(pathlib.Path(binary),p,d)["status"],"rejected")
            bad=copy.deepcopy(r);bad["settings"]["online-mode"]="false";p.write_text(json.dumps(bad))
            with self.assertRaises(v.Invalid):v.execute(pathlib.Path(binary),p,d)
            p.write_text(json.dumps(r));snap=d/"furnace-private-restart-x0-y192-z0.json";s=json.loads(snap.read_text())
            s["states"][1]=1;raw=json.dumps(s).encode();snap.write_bytes(raw)
            with self.assertRaises(v.Invalid):v.execute(pathlib.Path(binary),p,d)
            # Recomputed digest still cannot make wrong topology pass.
            r["runs"][1]["saved_state"]["sha256"]=hashlib.sha256(raw).hexdigest();p.write_text(json.dumps(r))
            with self.assertRaises(v.Invalid):v.execute(pathlib.Path(binary),p,d)
    def test_duplicate_json(self):
        with tempfile.TemporaryDirectory() as d:
            p=pathlib.Path(d)/"dup.json";p.write_text('{"x":1,"x":2}')
            with self.assertRaises(v.Invalid):v.load(p)
if __name__=="__main__":unittest.main()
