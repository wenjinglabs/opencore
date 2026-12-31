#!/usr/bin/env python3
"""Synthetic piston protocol, typed BE parser, partial status and saved proof."""
import copy,hashlib,json,os,subprocess,sys,tempfile,unittest
from pathlib import Path
HERE=Path(__file__).resolve().parent;sys.path.insert(0,str(HERE.parent))
import piston_timing_fixture as p
from anvil_probe import ProbeError
from verify_piston_timeline import validate_timeline
from test_hopper_timing_fixture import be,nbt

class Piston(unittest.TestCase):
    def fake(self,mode='ok',consent=True,pin=True):
        with tempfile.TemporaryDirectory(prefix='synthetic-piston-')as tmp:
            root=Path(tmp);jar=root/'fake.jar';jar.write_bytes(b'FAKE PISTON QA JAR');digest=hashlib.sha1(jar.read_bytes()).hexdigest();java=root/'fake-java';java.write_text((HERE/'fake_piston_java.py').read_text().replace("MODE='ok'","MODE="+repr(mode)));java.chmod(0o700);work=root/'private';work.mkdir()
            if pin:
                code='import sys;sys.path.insert(0,sys.argv.pop(1));import piston_timing_fixture as m;import lamp_timing_fixture as l;l.time.sleep=lambda _:None;sys.exit(m.main(sys.argv[1:],test_pin={"sha1":'+repr(digest)+',"size_bytes":'+str(jar.stat().st_size)+'}))';argv=[sys.executable,'-B','-c',code,str(HERE.parent)]
            else:argv=[sys.executable,'-B',str(HERE.parent/'piston_timing_fixture.py')]
            argv+=['--jar',str(jar),'--work-dir',str(work),'--expected-sha1',digest,'--java',str(java),'--ready-timeout','1','--command-timeout','1','--heap-mib','512'];argv+=['--accept-eula']if consent else []
            r=subprocess.run(argv,capture_output=True,text=True,timeout=30,env={**os.environ,'JAVA_TOOL_OPTIONS':'SYNTHETIC'});cmds=[json.loads(s)for s in (work/'fake-piston-commands.jsonl').read_text().splitlines()]if (work/'fake-piston-commands.jsonl').exists()else []
            if (work/'fake-pid.txt').exists():self.assertFalse(Path('/proc',(work/'fake-pid.txt').read_text()).exists())
            return r.returncode,json.loads(r.stdout),cmds,{x.name for x in work.iterdir()}
    def test_pin_and_consent(self):
        for opts in (dict(consent=False),dict(pin=False)):
            rc,r,cmds,files=self.fake(**opts);self.assertNotEqual(rc,0);self.assertEqual(r['status'],'failed');self.assertFalse(cmds);self.assertNotIn('eula.txt',files)
    def test_synthetic_timeline_and_mutations(self):
        rc,r,cmds,_=self.fake();self.assertEqual(rc,0,r);self.assertEqual(r['scope'],'synthetic_protocol_fixture');t=r['runs'][0]['timeline'];stats=validate_timeline(t);self.assertEqual(stats['extension_moving_phase_offsets_ticks'],[1,2]);self.assertEqual(stats['retraction_moving_phase_offsets_ticks'],[1,2]);self.assertEqual(stats['moving_be_typed_verified_samples'],6);self.assertTrue(stats['moving_be_complete']);self.assertFalse(any(x['command'].startswith(('fill ','setblock '))for x in cmds if x['boot']==2))
        for fn in (lambda x:x['extension_samples'][1]['positions']['front'].update(moving_be=None),lambda x:x['extension_samples'][1]['positions']['front']['moving_be']['data'].update(facing_tag='int'),lambda x:x['extension_samples'][1]['positions']['front']['moving_be']['data'].update(progress_decimal='nan'),lambda x:x['extension_samples'][1]['positions']['front']['moving_be']['data'].update(progress=.25),lambda x:x['extension_samples'][1].update(game_time_after=0),lambda x:x['extension_samples'][1]['step'].update(after_game_time=0),lambda x:x['retraction_samples'][1].update(source_on=True),lambda x:x.update(extension_moving_phase_offsets_ticks=[2]),lambda x:x['power_off'].update(game_time_after=0),lambda x:x['final']['positions']['target'].update(state='air')):
            bad=copy.deepcopy(t);fn(bad)
            with self.assertRaises(ValueError):validate_timeline(bad)
    def test_fail_closed_or_explicit_partial(self):
        for mode in ('dual_state','missing_state','no_moving','wrong_retract','wrong_restart','clock_leak','step_jump','source_clock_jump'):
            with self.subTest(mode=mode):rc,r,_,_=self.fake(mode);self.assertNotEqual(rc,0,r);self.assertEqual(r['status'],'failed')
        for mode in ('bad_be_tag','be_recheck'):
            with self.subTest(mode=mode):
                rc,r,_,_=self.fake(mode);self.assertNotEqual(rc,0,r);self.assertEqual(r['status'],'partial_moving_be');self.assertFalse(r['moving_be_complete']);stats=validate_timeline(r['runs'][0]['timeline']);self.assertFalse(stats['moving_be_complete']);self.assertEqual(stats['moving_be_samples'],6)
    def test_typed_moving_be_parser(self):
        s='{id: "minecraft:piston", x: 10, y: 201, z: 8, components: {}, facing: 5b, extending: 1b, source: 0b, progress: 0.5f, blockState: {Name: "minecraft:stone"}}';v=p.parse_moving_be(s,(10,201,8));self.assertEqual(v['facing_tag'],'byte');self.assertEqual(v['facing'],5);self.assertEqual(v['progress'],.5);self.assertFalse(v['source']);self.assertEqual(v['moved_state'],{'id':'minecraft:stone','properties':{}})
        for bad in (s.replace('5b','5'),s.replace('0.5f','0.5d'),s.replace('0.5f','NaNf'),s.replace('0.5f','1.5f'),s.replace('extending: 1b','extending: 1'),s.replace('stone','dirt'),s.replace('components: {}','components: {other: 1}'),s.replace('x: 10','x: 9'),s.replace('source: 0b','source: 0b, source: 1b')):
            with self.assertRaises(p.Failure):p.parse_moving_be(bad,(10,201,8))
    def test_closed_margin_entity_absence(self):
        p.require_empty_margin_entities(nbt(),0,0);p.require_empty_margin_entities(nbt(be((8,50,8),'minecraft:chest',0)),0,0)
        for bad in (nbt(be((8,201,8),'minecraft:chest',0)),nbt(be((8,201,8),'minecraft:hopper',0)),nbt()[:-1],nbt()+b'\0'):
            with self.assertRaises(ProbeError):p.require_empty_margin_entities(bad,0,0)
if __name__=='__main__':unittest.main(verbosity=2)
