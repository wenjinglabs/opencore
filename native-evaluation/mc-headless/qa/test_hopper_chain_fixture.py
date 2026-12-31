#!/usr/bin/env python3
"""Synthetic chain protocol, edge balance and strict saved container tests."""
import copy,hashlib,json,os,struct,subprocess,sys,tempfile,unittest
from pathlib import Path
HERE=Path(__file__).resolve().parent;sys.path.insert(0,str(HERE.parent))
import hopper_chain_fixture as h
from anvil_probe import ProbeError
from verify_hopper_chain import validate_timeline,validate_saved_cooldowns
from test_hopper_timing_fixture import be,nbt

class Chain(unittest.TestCase):
    def fake(self,mode='ok',consent=True,pin=True):
        with tempfile.TemporaryDirectory(prefix='synthetic-hopper-chain-')as tmp:
            root=Path(tmp);jar=root/'fake.jar';jar.write_bytes(b'FAKE CHAIN QA JAR');digest=hashlib.sha1(jar.read_bytes()).hexdigest();java=root/'fake-java';java.write_text((HERE/'fake_hopper_chain_java.py').read_text().replace("MODE='ok'","MODE="+repr(mode)));java.chmod(0o700);work=root/'private';work.mkdir()
            if pin:
                code='import sys;sys.path.insert(0,sys.argv.pop(1));import hopper_chain_fixture as m;import lamp_timing_fixture as l;l.time.sleep=lambda _:None;sys.exit(m.main(sys.argv[1:],test_pin={"sha1":'+repr(digest)+',"size_bytes":'+str(jar.stat().st_size)+'}))';argv=[sys.executable,'-B','-c',code,str(HERE.parent)]
            else:argv=[sys.executable,'-B',str(HERE.parent/'hopper_chain_fixture.py')]
            argv+=['--jar',str(jar),'--work-dir',str(work),'--expected-sha1',digest,'--java',str(java),'--ready-timeout','1','--command-timeout','1','--heap-mib','512'];argv+=['--accept-eula']if consent else []
            p=subprocess.run(argv,capture_output=True,text=True,timeout=20,env={**os.environ,'JAVA_TOOL_OPTIONS':'SYNTHETIC'});cmds=[json.loads(s)for s in (work/'fake-chain-commands.jsonl').read_text().splitlines()]if (work/'fake-chain-commands.jsonl').exists()else []
            if (work/'fake-pid.txt').exists():self.assertFalse(Path('/proc',(work/'fake-pid.txt').read_text()).exists())
            return p.returncode,json.loads(p.stdout),cmds,{x.name for x in work.iterdir()}
    def test_consent_and_pin(self):
        for opts in (dict(consent=False),dict(pin=False)):
            rc,r,cmds,files=self.fake(**opts);self.assertNotEqual(rc,0);self.assertEqual(r['status'],'failed');self.assertFalse(cmds);self.assertNotIn('eula.txt',files)
    def test_synthetic_coincident_edges_and_mutations(self):
        rc,r,cmds,_=self.fake();self.assertEqual(rc,0,r);self.assertEqual(r['scope'],'synthetic_protocol_fixture');t=r['runs'][0]['timeline'];a=validate_timeline(t)
        self.assertEqual(a['observed_a_out_offsets_ticks'],[1,5,9,13]);self.assertEqual(a['observed_chest_in_offsets_ticks'],[1,5,9,13]);self.assertEqual(a['coincident_edge_offsets_ticks'],[1,5,9,13]);self.assertTrue(all(s['b_count']==0 for s in t['samples']));self.assertFalse(any(x['command'].startswith(('fill ','setblock ','item replace '))for x in cmds if x['boot']==2))
        for fn in (lambda x:x['samples'][0]['a_items'][0].update(count=True),lambda x:x['samples'][1].update(b_cooldown=True),lambda x:x['samples'][1].update(observed_chest_in=0),lambda x:x['samples'][2].update(contents_rechecked=False),lambda x:x['samples'][1]['step'].update(after_game_time=0),lambda x:x.update(coincident_edge_offsets_ticks=[]),lambda x:x['samples'][1].update(game_time_after=0),lambda x:x['final'].update(a_cooldown=1)):
            bad=copy.deepcopy(t);fn(bad)
            with self.assertRaises(ValueError):validate_timeline(bad)
    def test_fail_closed(self):
        for mode in ('no_insert','insert_clock_jump','bad_snbt','changed_recheck','bad_cooldown','multi_edge','loss','step_jump','clock_leak','wrong_controls','wrong_restart'):
            with self.subTest(mode=mode):rc,r,_,_=self.fake(mode);self.assertNotEqual(rc,0,r);self.assertEqual(r['status'],'failed')
    def test_saved_cooldown_discrepancy_not_normalized(self):
        # Authored synthetic values exercise the comparison logic only,
        # not a forged actual-source report. The mismatch must survive.
        be=[{'items':[],'transfer_cooldown':2},{'items':[],'transfer_cooldown':6},{'items':[{'slot':0,'id':'minecraft:stone','count':4}],'transfer_cooldown':None}]
        samples=[{'a_items':[],'b_items':[],'chest_items':be[2]['items'],'a_cooldown':2,'b_cooldown':6,'offset_ticks':19}]
        proof={'a_cooldown':2,'b_cooldown':6,'live_frozen_cooldowns':[0,0],'saved_cooldowns_equal_live':False,'matching_temporal_sample_offsets_ticks':[19]}
        self.assertEqual(validate_saved_cooldowns(proof,be,samples),([2,6],[19]))
        for change in (dict(saved_cooldowns_equal_live=True),dict(a_cooldown=0),dict(matching_temporal_sample_offsets_ticks=[]),dict(live_frozen_cooldowns=[False,False])):
            bad={**proof,**change}
            with self.assertRaises(ValueError):validate_saved_cooldowns(bad,be,samples)
    def test_closed_three_container_nbt(self):
        a=be(h.A,'minecraft:hopper',0);b=be(h.B,'minecraft:hopper',0);c=be(h.C,'minecraft:chest',4);got=h.read_entities(nbt(a,b,c),0,0);self.assertEqual(len(got),3);self.assertEqual(got[h.A]['items'],[]);self.assertEqual(got[h.B]['items'],[]);self.assertEqual(got[h.C]['items'],[{'slot':0,'id':'minecraft:stone','count':4}])
        for bad in (nbt(a,be(h.B,'minecraft:hopper',None),c),nbt(a,b,be(h.C,'minecraft:chest',4,slot=1)),nbt(a,b,be(h.C,'minecraft:chest',4,count_tag=1)),nbt(a,b,be(h.C,'minecraft:chest',4,extra=True)),nbt(a,b,c,b),nbt(a,b,c,be((11,201,8),'minecraft:chest',0)),nbt(a,b,c)[:-1],nbt(a,b,c)+b'\0'):
            with self.assertRaises(ProbeError):h.read_entities(bad,0,0)
if __name__=='__main__':unittest.main(verbosity=2)
