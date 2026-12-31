"""Synthetic protocol/provenance fixtures only, no actual server data."""
import copy,hashlib,json,os,pathlib,tempfile,unittest
import verify_water_grid as v
VALUES=[
    [0,1,2,"stone",6,7,None,None,None,3,4,5,3,4,5],
    [0,1,2,3,4,5,6,7,None,3,4,5,3,4,5],
    [None]*15,[None]*15,
]
def settle(n):return {"requested_ticks":n,"reported_tps":100.0,"reported_mspt":10.0,"wall_ms":100.0}
def fixture(d,vs=VALUES):
    r={"schema_version":1,"status":"pass","fixture":"water-obstacle-branch","scope":"dedicated_server_no_players_no_rendering",
       "result_scope":"observed_water_levels_only_no_shortest_path_assumption","settings":v.SETTINGS,
       "jar":{"version":"1.21.8","sha1":"6bce4ef400e4efaa63a13d5e6f6b500be969ef81","sha256":"2349d9a8f0d4be2c40e7692890ef46a4b07015e7955b075460d02793be7fbbe7","size_bytes":57555044},
       "geometry":{"origin":v.ORIGIN,"margin_origin":[-16,176,-16],"margin_dimensions":[48]*3,"floor_rectangle":[1,200,6,11,200,10],
                   "top_rectangle":[1,201,6,11,201,10],"channel_positions":[list(p) for p in v.CHANNEL],"source":list(v.SOURCE),
                   "blocker":list(v.BLOCKER),"permanent_stone_count":95,"settle_ticks":240},"runs":[]}
    for i,(phase,lv) in enumerate(zip(v.PHASES,vs)):
        name=f"water-obstacle-private-{phase}-x0-y192-z0.json";pal=[];states=[]
        for j in range(4096):
            p=(j%16,192+j//256,(j//16)%16);e=v.desired(p,phase,lv)
            if e not in pal:pal.append(e)
            states.append(pal.index(e))
        s={"schema_version":1,"origin":v.ORIGIN,"dimensions":[16]*3,"order":"x-fastest,z-next,y-last","properties_preserved":True,"states":states,"palette":pal}
        raw=json.dumps(s).encode();(d/name).write_bytes(raw)
        proof={"phase":phase,"observed_levels":lv,"margin_block_cells_verified":110592,"target_cells_verified":4096,
            "stone_count":95+int(phase=="blocked"),"source_cells":sum(type(x) is int and x==0 for x in lv),
            "flowing_cells":sum(type(x) is int and 1<=x<=7 for x in lv),"falling_levels":0,
            "live_saved_exact":True,"snapshot_file":name,"sha256":hashlib.sha256(raw).hexdigest()}
        run={"phase":phase,"ready":True,"save_flush":True,"exit_code":0,"reported_server_version":"1.21.8","preload_settle":settle(40),"settle":settle(240),
             "live_levels":lv,"saved_state":proof}
        if i==0:run["setup"]={"clear_changed_blocks_per_slab":[0]*6,"floor_blocks_placed":55,"top_blocks_placed":55,"channel_open_cells":14}
        else:run.update({"preceding_state_verified":True,"preceding_live_levels":vs[i-1]})
        r["runs"].append(run)
    return r
class Tests(unittest.TestCase):
    def test_topology_and_level_type_validation(self):
        for mutate in [lambda a:a.__setitem__(0,False),lambda a:a.__setitem__(1,0),lambda a:a.__setitem__(1,8),lambda a:a.__setitem__(3,3),
                      lambda a:a.__setitem__(14,"stone"),lambda a:a.__setitem__(4,6.0),lambda a:a.pop()]:
            a=VALUES[0].copy();mutate(a)
            with self.assertRaises(v.Invalid):v.levels(a,"blocked")
    def test_model_and_actual_report_protocol(self):
        binary=os.environ.get("WATER_GRID_MODEL_BIN");self.assertTrue(binary,"set WATER_GRID_MODEL_BIN")
        with tempfile.TemporaryDirectory() as tmp:
            d=pathlib.Path(tmp);r=fixture(d);p=d/"synthetic.json";p.write_text(json.dumps(r));out=v.execute(pathlib.Path(binary),p,d)
            self.assertEqual(out["status"],"pass");self.assertEqual(out["level_mismatches"],0)
            # A coherent actual-like report can contain a different level
            # and consistent cells; must explicitly report model mismatch,
            # not force the fixture to match expected BFS.
            altered=copy.deepcopy(VALUES);altered[0][4]=5
            bad=fixture(d,altered);p.write_text(json.dumps(bad));out=v.execute(pathlib.Path(binary),p,d)
            self.assertEqual(out["status"],"rejected");self.assertEqual(out["level_mismatches"],1)
            r=fixture(d);bad=copy.deepcopy(r);bad["runs"][1]["preceding_state_verified"]=1;p.write_text(json.dumps(bad))
            with self.assertRaises(v.Invalid):v.execute(pathlib.Path(binary),p,d)
            p.write_text(json.dumps(r));snap=d/"water-obstacle-private-restart_removed-x0-y192-z0.json";s=json.loads(snap.read_text())
            j=(200-192)*256+6*16+1;s["states"][j]=s["palette"].index({"id":"minecraft:air","properties":{}})
            raw=json.dumps(s).encode();snap.write_bytes(raw)
            with self.assertRaises(v.Invalid):v.execute(pathlib.Path(binary),p,d)
            r["runs"][3]["saved_state"]["sha256"]=hashlib.sha256(raw).hexdigest();p.write_text(json.dumps(r))
            with self.assertRaises(v.Invalid):v.execute(pathlib.Path(binary),p,d)
    def test_dup(self):
        with tempfile.TemporaryDirectory() as tmp:
            p=pathlib.Path(tmp)/"dup";p.write_text('{"x":1,"x":2}')
            with self.assertRaises(v.Invalid):v.load(p)
if __name__=="__main__":unittest.main()
