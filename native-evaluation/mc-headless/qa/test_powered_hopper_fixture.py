#!/usr/bin/env python3
"""Synthetic lock/resume protocol, strict report and saved CD discrepancy tests."""
import copy,hashlib,json,os,subprocess,sys,tempfile,unittest
from pathlib import Path
HERE=Path(__file__).resolve().parent;sys.path.insert(0,str(HERE.parent))
from verify_powered_hopper import validate_timeline,saved_cooldown

class PoweredHopper(unittest.TestCase):
    def fake(self,mode='ok',consent=True,pin=True):
        with tempfile.TemporaryDirectory(prefix='synthetic-powered-hopper-')as tmp:
            root=Path(tmp);jar=root/'fake.jar';jar.write_bytes(b'FAKE POWERED HOPPER QA JAR');digest=hashlib.sha1(jar.read_bytes()).hexdigest();java=root/'fake-java';java.write_text((HERE/'fake_powered_hopper_java.py').read_text().replace("MODE='ok'","MODE="+repr(mode)));java.chmod(0o700);work=root/'private';work.mkdir()
            if pin:
                code='import sys;sys.path.insert(0,sys.argv.pop(1));import powered_hopper_fixture as m;import lamp_timing_fixture as l;l.time.sleep=lambda _:None;sys.exit(m.main(sys.argv[1:],test_pin={"sha1":'+repr(digest)+',"size_bytes":'+str(jar.stat().st_size)+'}))';argv=[sys.executable,'-B','-c',code,str(HERE.parent)]
            else:argv=[sys.executable,'-B',str(HERE.parent/'powered_hopper_fixture.py')]
            argv+=['--jar',str(jar),'--work-dir',str(work),'--expected-sha1',digest,'--java',str(java),'--ready-timeout','1','--command-timeout','1','--heap-mib','512'];argv+=['--accept-eula']if consent else []
            p=subprocess.run(argv,capture_output=True,text=True,timeout=30,env={**os.environ,'JAVA_TOOL_OPTIONS':'SYNTHETIC'});cmds=[json.loads(s)for s in (work/'fake-powered-commands.jsonl').read_text().splitlines()]if (work/'fake-powered-commands.jsonl').exists()else []
            if (work/'fake-pid.txt').exists():self.assertFalse(Path('/proc',(work/'fake-pid.txt').read_text()).exists())
            return p.returncode,json.loads(p.stdout),cmds,{x.name for x in work.iterdir()}
    def test_consent_and_pin(self):
        for opts in (dict(consent=False),dict(pin=False)):
            rc,r,cmds,files=self.fake(**opts);self.assertNotEqual(rc,0);self.assertEqual(r['status'],'failed');self.assertFalse(cmds);self.assertNotIn('eula.txt',files)
    def test_synthetic_lock_resume_and_mutations(self):
        rc,r,cmds,_=self.fake();self.assertEqual(rc,0,r);self.assertEqual(r['scope'],'synthetic_protocol_fixture');t=r['runs'][0]['timeline'];summary=validate_timeline(t)
        self.assertEqual(summary['initial_transfer_offset_ticks'],1);self.assertEqual(summary['powered_cooldown_nonpositive_phase_offset_ticks'],4);self.assertEqual(summary['powered_elapsed_ticks'],6);self.assertEqual(summary['resume_transfer_phase_offsets_ticks'],[1,5,9]);self.assertEqual(summary['first_drained_offset_ticks'],16)
        self.assertFalse(any(x['command'].startswith(('fill ','setblock ','item replace '))for x in cmds if x['boot']==2))
        for fn in (lambda x:x['powered_samples'][2].update(hopper_enabled=True),lambda x:x['powered_samples'][2].update(source_present=False),lambda x:x['powered_samples'][2].update(chest_count=2),lambda x:x['powered_samples'][2].update(transfer_cooldown=False),lambda x:x['power_on'].update(game_time_after=0),lambda x:x['power_off'].update(game_time_after=0),lambda x:x['resume_samples'][1]['step'].update(stable_game_time=0),lambda x:x.update(resume_transfer_phase_offsets_ticks=[1,6,9]),lambda x:x.update(first_powered_cooldown_nonpositive_phase_offset_ticks=3),lambda x:x['final'].update(hopper_enabled=False)):
            bad=copy.deepcopy(t);fn(bad)
            with self.assertRaises(ValueError):validate_timeline(bad)
    def test_fail_closed(self):
        for mode in ('no_insert','toggle_clock_jump','power_no_disable','locked_move','cooldown_not_expire','no_resume','bad_snbt','bad_cooldown','changed_recheck','loss','step_jump','clock_leak','wrong_restart'):
            with self.subTest(mode=mode):rc,r,_,_=self.fake(mode);self.assertNotEqual(rc,0,r);self.assertEqual(r['status'],'failed')
    def test_saved_cooldown_discrepancy(self):
        # Authored synthetic values exercise discrepancy classification only.
        be=[{'items':[],'transfer_cooldown':3},{'items':[{'slot':0,'id':'minecraft:stone','count':4}],'transfer_cooldown':None}];live={'transfer_cooldown':0};samples=[{'token':'synthetic_sample','hopper_items':[],'chest_items':be[1]['items'],'transfer_cooldown':3}];proof={'transfer_cooldown':3,'live_frozen_cooldown':0,'saved_cooldown_equal_live':False,'matching_temporal_sample_tokens':['synthetic_sample']}
        self.assertEqual(saved_cooldown(proof,be,live,samples),(3,['synthetic_sample']))
        for change in (dict(saved_cooldown_equal_live=True),dict(transfer_cooldown=0),dict(live_frozen_cooldown=False),dict(matching_temporal_sample_tokens=[])):
            with self.assertRaises(ValueError):saved_cooldown({**proof,**change},be,live,samples)
if __name__=='__main__':unittest.main(verbosity=2)
