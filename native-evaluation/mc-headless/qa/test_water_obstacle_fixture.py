#!/usr/bin/env python3
"""Synthetic non-BFS observed grid, strict predicate/phase and state tests."""
import copy,hashlib,json,os,subprocess,sys,tempfile,unittest
from pathlib import Path
HERE=Path(__file__).resolve().parent;sys.path.insert(0,str(HERE.parent))
import water_obstacle_fixture as w
from verify_water_obstacle import validate_observations,verify

class Obstacle(unittest.TestCase):
    def fake(self,mode='ok',consent=True,pin=True):
        with tempfile.TemporaryDirectory(prefix='synthetic-water-obstacle-')as tmp:
            root=Path(tmp);jar=root/'fake.jar';jar.write_bytes(b'FAKE WATER BRANCH QA JAR');digest=hashlib.sha1(jar.read_bytes()).hexdigest();java=root/'fake-java';java.write_text((HERE/'fake_water_obstacle_java.py').read_text().replace("MODE='ok'","MODE="+repr(mode)));java.chmod(0o700);work=root/'private';work.mkdir()
            if pin:
                code='import sys;sys.path.insert(0,sys.argv.pop(1));import water_obstacle_fixture as m;sys.exit(m.main(sys.argv[1:],test_pin={"sha1":'+repr(digest)+',"size_bytes":'+str(jar.stat().st_size)+'}))';argv=[sys.executable,'-B','-c',code,str(HERE.parent)]
            else:argv=[sys.executable,'-B',str(HERE.parent/'water_obstacle_fixture.py')]
            argv+=['--jar',str(jar),'--work-dir',str(work),'--expected-sha1',digest,'--java',str(java),'--ready-timeout','1','--command-timeout','1','--heap-mib','512'];argv+=['--accept-eula']if consent else []
            p=subprocess.run(argv,capture_output=True,text=True,timeout=30,env={**os.environ,'JAVA_TOOL_OPTIONS':'SYNTHETIC'});cmds=[json.loads(s)for s in (work/'fake-water-obstacle-commands.jsonl').read_text().splitlines()]if (work/'fake-water-obstacle-commands.jsonl').exists()else []
            if (work/'fake-pid.txt').exists():self.assertFalse(Path('/proc',(work/'fake-pid.txt').read_text()).exists())
            return p.returncode,json.loads(p.stdout),cmds,{x.name for x in work.iterdir()}
    def test_pin_consent(self):
        for opts in (dict(consent=False),dict(pin=False)):
            rc,r,cmds,files=self.fake(**opts);self.assertNotEqual(rc,0);self.assertEqual(r['status'],'failed');self.assertFalse(cmds);self.assertNotIn('eula.txt',files)
    def test_synthetic_non_bfs_reference_and_mutations(self):
        rc,r,cmds,_=self.fake();self.assertEqual(rc,0,r);self.assertEqual(r['scope'],'synthetic_protocol_fixture');levels=validate_observations(r)
        # Deliberately non-BFS values; reference validation has no level model.
        self.assertEqual(levels[0],[0,1,2,'stone',5,6,7,None,None,3,4,5,3,6,7]);self.assertEqual(levels[1],[0,1,2,3,4,5,6,7,None,2,4,5,3,4,6]);self.assertEqual(levels[2],levels[3]);self.assertEqual(levels[2],[None]*15)
        self.assertFalse(any(x['command'].startswith(('setblock ','fill '))for x in cmds if x['boot']==4));self.assertEqual([x['command']for x in cmds if x['boot']==2 and x['command'].startswith('setblock ')],['setblock 5 201 8 minecraft:air']);self.assertEqual([x['command']for x in cmds if x['boot']==3 and x['command'].startswith('setblock ')],['setblock 2 201 8 minecraft:air'])
        with self.assertRaises(ValueError):verify(r,'/unused/synthetic')
        for fn in (lambda x:x['geometry'].update(permanent_stone_count=94),lambda x:x['runs'][0]['live_levels'].__setitem__(0,False),lambda x:x['runs'][0]['live_levels'].__setitem__(3,None),lambda x:x['runs'][0]['live_levels'].__setitem__(1,0),lambda x:x['runs'][0]['live_levels'].__setitem__(1,8),lambda x:x['runs'][1].update(preceding_state_verified=False),lambda x:x['runs'][2]['live_levels'].__setitem__(1,7),lambda x:x['runs'][1].update(exit_code=1)):
            bad=copy.deepcopy(r);fn(bad)
            with self.assertRaises(ValueError):validate_observations(bad)
    def test_bad_protocol_and_levels_fail_closed(self):
        for mode in ('dual_marker','missing_marker','regenerated','falling','missing_source','blocker_missing','bad_floor_count','preceding_changed','drain_stale','wrong_restart'):
            with self.subTest(mode=mode):rc,r,_,_=self.fake(mode);self.assertNotEqual(rc,0,r);self.assertEqual(r['status'],'failed')
    def test_geometry_and_typed_state_decoder(self):
        self.assertEqual(len(w.CHANNEL),15);self.assertEqual(len(w.FLOOR),55);self.assertEqual(len(w.WALLS),40);self.assertEqual(len(w.PERMANENT),95);self.assertEqual(w.decode({'id':'minecraft:water','properties':{'level':'7'}}),7);self.assertIsNone(w.decode({'id':'minecraft:air','properties':{}}));self.assertEqual(w.decode({'id':'minecraft:stone','properties':{}}),'stone')
        for bad in ({'id':'minecraft:water','properties':{'level':7}},{'id':'minecraft:water','properties':{'level':'08'}},{'id':'minecraft:water','properties':{}},{'id':'minecraft:water','properties':{'level':'1','foo':'bar'}},{'id':'minecraft:lava','properties':{'level':'1'}},{'id':'minecraft:air','properties':{'foo':'bar'}},{'id':'minecraft:stone','properties':{'foo':'bar'}}):
            with self.assertRaises(w.Failure):w.decode(bad)
if __name__=='__main__':unittest.main(verbosity=2)
