#!/usr/bin/env python3
"""Integration tests using an isolated synthetic executable/JAR. No genuine EULA, Java runtime or network."""
import hashlib,json,os,pathlib,subprocess,sys,tempfile,time,unittest
HERE=pathlib.Path(__file__).resolve().parent
RUN=HERE.parent/'mc_server.py';JAVA=HERE/'fake_java.py'
def report(stdout):
    try:return json.loads(stdout)
    except ValueError:return None
class FakeRunner(unittest.TestCase):
    def run_fake(self,mode='ok',consent=True,wrong_hash=False,use_nonempty=False,extra=(),ready='1',command='1'):
        with tempfile.TemporaryDirectory(prefix='mc-headless-fake-only-') as tmp:
            root=pathlib.Path(tmp);jar=root/'not-a-real-game.jar';jar.write_bytes(b'FAKE QA JAR - NO MINECRAFT')
            digest=hashlib.sha1(jar.read_bytes()).hexdigest();cwd=root/'isolated';cwd.mkdir()
            # Bake synthetic behavior into this temp fake executable; production allowlist intentionally drops arbitrary env.
            fake=root/'fake-java'
            source=JAVA.read_text().replace("mode=os.environ.get('MC_HEADLESS_QA_MODE','ok')","mode="+repr(mode))
            fake.write_text(source);fake.chmod(0o700)
            if use_nonempty:(cwd/'sentinel').write_text('unchanged')
            launcher='import sys;sys.path.insert(0,sys.argv.pop(1));import mc_server;sys.exit(mc_server.main(sys.argv[1:],test_pin={"sha1":'+repr(digest)+',"size_bytes":'+str(jar.stat().st_size)+'}))'
            args=[sys.executable,'-c',launcher,str(HERE.parent),'--jar',str(jar),'--expected-sha1',('0'*40 if wrong_hash else digest),'--java',str(fake),'--work-dir',str(cwd),'--ready-timeout',ready,'--command-timeout',command,'--sprint-ticks','20','--heap-mib','512']
            if consent:args+=['--accept-eula'] # fixture-only test of required CLI acknowledgement; no real license accepted.
            args+=list(extra)
            r=subprocess.run(args,env={**os.environ,'MC_HEADLESS_QA_MODE':mode,'JAVA_TOOL_OPTIONS':'FAKE_QA_REJECT_AMBIENT'},capture_output=True,text=True,timeout=16)
            files={p.name for p in cwd.iterdir()}
            data=report(r.stdout)
            if mode in ['startup_timeout','startup_nonzero','missing_edit','echo_edit','bad_tick','bad_tick_negative','zero_tick','missing_tick','persistence_fail','missing_saved','shutdown_nonzero','stop_timeout','missing_stopping','false_ready','echo_ready','echo_say','echo_tick','echo_saved','echo_stop','wrong_log_version','typed_missing_property','typed_restart_corrupt','redstone_off_bad_lamp','redstone_restart_bad_power','light_missing_source','light_restart_corrupt']:
                if (cwd/'fake-pid.txt').is_file():
                    pid=int((cwd/'fake-pid.txt').read_text());deadline=time.monotonic()+1
                    while pathlib.Path('/proc',str(pid)).exists() and time.monotonic()<deadline:time.sleep(0.01)
                    self.assertFalse(pathlib.Path('/proc',str(pid)).exists(),'Fake child leaked after runner exited')
            commands=[json.loads(s) for s in (cwd/'fake-commands.jsonl').read_text().splitlines()] if (cwd/'fake-commands.jsonl').exists() else []
            status={'code':r.returncode,'stdout':r.stdout,'stderr':r.stderr,'report':data,'files':files,'commands':commands}
            if (cwd/'fake-boot.txt').exists():status['boots']=int((cwd/'fake-boot.txt').read_text())
            else:status['boots']=0
            if use_nonempty:self.assertEqual((cwd/'sentinel').read_text(),'unchanged')
            return status
    def failed(self,r):
        self.assertNotEqual(r['code'],0,r)
        if isinstance(r['report'],dict):
            self.assertNotIn(r['report'].get('status'),('ok','success','pass','passed'),r)
    def test_no_real_consent_no_launch(self):
        r=self.run_fake(consent=False);self.failed(r);self.assertEqual(r['boots'],0);self.assertNotIn('eula.txt',r['files'])
    def test_wrong_hash_and_nonempty_refuse(self):
        for options in [{'wrong_hash':True},{'use_nonempty':True},{'mode':'bad_version'}]:
            with self.subTest(opts=options):
                r=self.run_fake(**options);self.failed(r);self.assertEqual(r['boots'],0)
    def test_cli_cannot_accept_fake_pin(self):
        with tempfile.TemporaryDirectory(prefix='mc-headless-fake-pin-') as tmp:
            root=pathlib.Path(tmp);jar=root/'synthetic.jar';jar.write_bytes(b'FAKE QA JAR - NO MINECRAFT');work=root/'work';work.mkdir()
            digest=hashlib.sha1(jar.read_bytes()).hexdigest()
            r=subprocess.run([sys.executable,str(RUN),'--jar',str(jar),'--expected-sha1',digest,'--java',str(JAVA),
                '--work-dir',str(work),'--accept-eula','--ready-timeout','1','--command-timeout','1'],capture_output=True,text=True,timeout=5)
            self.assertNotEqual(r.returncode,0);self.assertFalse(list(work.iterdir()),'production pin must reject before writing EULA or starting fixture')
    def test_positive_fake_2boot_flow(self):
        r=self.run_fake();self.assertEqual(r['code'],0,r);self.assertEqual(r['boots'],2,r)
        self.assertIsInstance(r['report'],dict,r)
        self.assertEqual(r['report']['scope'],'synthetic_protocol_fixture')
        self.assertEqual(r['report']['status'],'pass')
        tick=r['report']['runs'][0]['tick_sprint'];self.assertEqual(tick['requested_ticks'],20)
        self.assertEqual((tick['reported_tps'],tick['reported_mspt']),(500.0,2.0))
        expected=[(1,'forceload add'),(1,'fill '),(1,'setblock '),(1,'execute if block '),(1,'tick sprint '),(1,'save-all flush'),(1,'stop'),(2,'forceload add'),(2,'execute if block '),(2,'stop')]
        actual=r['commands']
        self.assertEqual(len(actual),len(expected),actual)
        for row,(boot,prefix) in zip(actual,expected):
            self.assertEqual(row['boot'],boot);self.assertTrue(row['command'].startswith(prefix),row)
    def test_typed_fixture_exact_predicates_and_restart(self):
        sys.path.insert(0,str(HERE.parent))
        import mc_server as spec
        self.assertEqual(len(spec.TYPED_STATES),21)
        self.assertEqual(len({p for p,_ in spec.TYPED_STATES}),21)
        r=self.run_fake(extra=('--fixture','typed-states'))
        self.assertEqual(r['code'],0,r)
        stages=r['report']['runs'];self.assertEqual([s['expected_state_positions_verified'] for s in stages],[21,21])
        self.assertEqual(r['report']['fixture_expected_section_origin'],[0,96,0])
        self.assertEqual(r['report']['fixture_expected_states'],[{"position":list(p),"state":b} for p,b in spec.TYPED_STATES])
        first=[x['command'] for x in r['commands'] if x['boot']==1]
        second=[x['command'] for x in r['commands'] if x['boot']==2]
        self.assertEqual(first,['forceload add 0 0 15 15',*spec.edit_commands(typed=True),
            spec.state_predicate(spec.TYPED_STATES,'MCHEADLESS_EDIT_OK'),'tick sprint 20','save-all flush','stop'])
        self.assertEqual(second,['forceload add 0 0 15 15',spec.state_predicate(spec.TYPED_STATES,'MCHEADLESS_RESTART_OK'),'stop'])
        for mode in ('typed_missing_property','typed_restart_corrupt'):
            with self.subTest(mode=mode):
                x=self.run_fake(mode,extra=('--fixture','typed-states'));self.failed(x)
                self.assertEqual(x['boots'],1 if mode=='typed_missing_property' else 2)
                if mode=='typed_restart_corrupt':
                    self.assertFalse(any(c['boot']==2 and (c['command'].startswith('setblock') or c['command'].startswith('fill')) for c in x['commands']))
    def test_failure_no_false_success(self):
        for mode in ['startup_timeout','startup_nonzero','missing_edit','echo_edit','bad_tick','zero_tick','bad_tick_negative','missing_tick','persistence_fail','missing_saved','shutdown_nonzero','stop_timeout','missing_stopping','false_ready','echo_ready','echo_say','echo_tick','echo_saved','echo_stop','wrong_log_version']:
            with self.subTest(mode=mode):
                self.failed(self.run_fake(mode))
if __name__=='__main__':unittest.main(verbosity=2)
