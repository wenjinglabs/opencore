#!/usr/bin/env python3
"""Synthetic protocol and report rejection tests; no official JAR or game physics."""
import copy,hashlib,json,os,subprocess,sys,tempfile,unittest
from pathlib import Path
HERE=Path(__file__).resolve().parent;sys.path.insert(0,str(HERE.parent))
import falling_sand_fixture as f
class FallingSand(unittest.TestCase):
    def run_fake(self,mode='ok',consent=True,pin=True):
        with tempfile.TemporaryDirectory(prefix='synthetic-falling-sand-')as tmp:
            root=Path(tmp);jar=root/'fake.jar';jar.write_bytes(b'FAKE FALL QA JAR');digest=hashlib.sha1(jar.read_bytes()).hexdigest()
            java=root/'fake-java';java.write_text((HERE/'fake_falling_sand_java.py').read_text().replace("MODE='ok'","MODE="+repr(mode)));java.chmod(0o700)
            work=root/'private';work.mkdir()
            if pin:
                code='import sys;sys.path.insert(0,sys.argv.pop(1));import falling_sand_fixture as m;import lamp_timing_fixture as l;l.time.sleep=lambda _:None;sys.exit(m.main(sys.argv[1:],test_pin={"sha1":'+repr(digest)+',"size_bytes":'+str(jar.stat().st_size)+'}))'
                argv=[sys.executable,'-B','-c',code,str(HERE.parent)]
            else:argv=[sys.executable,'-B',str(HERE.parent/'falling_sand_fixture.py')]
            argv+=['--jar',str(jar),'--work-dir',str(work),'--expected-sha1',digest,'--java',str(java),'--ready-timeout','1','--command-timeout','1','--heap-mib','512']
            if consent:argv.append('--accept-eula')
            r=subprocess.run(argv,capture_output=True,text=True,timeout=20,env={**os.environ,'JAVA_TOOL_OPTIONS':'SYNTHETIC'})
            cmds=[json.loads(l)for l in (work/'fake-fall-commands.jsonl').read_text().splitlines()] if (work/'fake-fall-commands.jsonl').exists() else []
            if (work/'fake-pid.txt').exists():self.assertFalse(Path('/proc',(work/'fake-pid.txt').read_text()).exists())
            return r.returncode,json.loads(r.stdout),cmds,{p.name for p in work.iterdir()}
    def test_explicit_consent_and_pin(self):
        for a in (dict(consent=False),dict(pin=False)):
            rc,r,cmds,files=self.run_fake(**a);self.assertNotEqual(rc,0);self.assertEqual(r['status'],'failed');self.assertNotIn('eula.txt',files);self.assertFalse(cmds)
    def test_synthetic_protocol_roundtrip(self):
        rc,r,cmds,_=self.run_fake();self.assertEqual(rc,0,r);self.assertEqual(r['scope'],'synthetic_protocol_fixture')
        t=r['runs'][0]['timeline'];s=t['samples'];self.assertEqual(t['first_entity_offset_ticks'],2);self.assertEqual(t['first_landing_offset_ticks'],8)
        self.assertEqual([x['entity_count']for x in s],[0,0]+[1]*6+[0]*3)
        for i,x in enumerate(s):
            self.assertEqual(x['game_time'],s[0]['game_time']+i);self.assertEqual(x['game_time'],x['game_time_before']);self.assertEqual(x['game_time'],x['game_time_after'])
            self.assertEqual(x['entity_count'],x['entity_count_rechecked']);self.assertEqual(int(x['original_sand'])+int(x['landing_sand'])+x['entity_count'],1)
        self.assertFalse(any(x['command'].startswith(('fill ','setblock ','tick freeze')) for x in cmds if x['boot']==2))
        from verify_falling_sand import validate_timeline
        self.assertEqual(validate_timeline(t)['first_landing_offset_ticks'],8)
        for fn in (lambda v:v['samples'][2]['entity'].update(position_decimal=['8.5','nan','8.5']),lambda v:v['samples'][2].update(entity_count=2),lambda v:v['samples'][1]['step'].update(after_game_time=999),lambda v:v['samples'][3].update(game_time_after=999),lambda v:v['samples'][3].update(entity_count_rechecked=0),lambda v:v['samples'][4].update(original_sand=True),lambda v:v.update(first_landing_offset_ticks=3)):
            bad=copy.deepcopy(t);fn(bad)
            with self.assertRaises(ValueError):validate_timeline(bad)
    def test_ambiguity_and_wrong_state_fail_closed(self):
        for mode in ('missing_store','multiple_entities','dual_count','wrong_nbt','bad_pos','conservation','clock_leak','step_jump','support_clock_jump','wrong_restart'):
            with self.subTest(mode=mode):
                rc,r,_,_=self.run_fake(mode);self.assertNotEqual(rc,0,r);self.assertEqual(r['status'],'failed')
    def test_vector_parser(self):
        pre='[Server thread/INFO]: Falling Block has the following entity data: '
        self.assertEqual(f.VEC_LINE.fullmatch(pre+'[8.5d, 204.96d, 8.5d]').groups(),('8.5','204.96','8.5'))
        self.assertEqual(f.VEC_LINE.fullmatch(pre+'[0.0d, -4.99E-2d, -0.0d]').groups(),('0.0','-4.99E-2','-0.0'))
        for bad in ('[8.5d, NaNd, 8.5d]','[1d,2d,3d,4d]','[1f,2f,3f]','[1d,2d,3d] echo'):
            self.assertIsNone(f.VEC_LINE.fullmatch(pre+bad))
if __name__=='__main__':unittest.main(verbosity=2)
