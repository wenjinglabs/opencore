#!/usr/bin/env python3
"""Synthetic fixture protocol and game-time failure tests. No game/JAR/real EULA."""
import copy,hashlib,json,os,subprocess,sys,tempfile,unittest
from pathlib import Path
HERE=Path(__file__).resolve().parent;sys.path.insert(0,str(HERE.parent))
import lamp_timing_fixture as l

class LampTiming(unittest.TestCase):
    def run_fake(self,mode="ok",consent=True,pin=True):
        with tempfile.TemporaryDirectory(prefix="synthetic-lamp-timing-") as t:
            root=Path(t);jar=root/"fake.jar";jar.write_bytes(b"FAKE LAMP QA JAR")
            digest=hashlib.sha1(jar.read_bytes()).hexdigest()
            executable=root/"fake-java";executable.write_text((HERE/"fake_lamp_java.py").read_text().replace('MODE="ok"',"MODE="+repr(mode)));executable.chmod(0o700)
            work=root/"private";work.mkdir()
            if pin:
                code='import sys;sys.path.insert(0,sys.argv.pop(1));import lamp_timing_fixture as m;sys.exit(m.main(sys.argv[1:],test_pin={"sha1":'+repr(digest)+',"size_bytes":'+str(jar.stat().st_size)+'}))'
                args=[sys.executable,"-c",code,str(HERE.parent)]
            else:args=[sys.executable,str(HERE.parent/"lamp_timing_fixture.py")]
            args += ["--jar",str(jar),"--work-dir",str(work),"--expected-sha1",digest,"--java",str(executable),"--ready-timeout","1","--command-timeout","1","--heap-mib","512"]
            if consent:args.append("--accept-eula")
            r=subprocess.run(args,capture_output=True,text=True,timeout=40,env={**os.environ,"JAVA_TOOL_OPTIONS":"SYNTHETIC"})
            cmds=[json.loads(x) for x in (work/'fake-lamp-commands.jsonl').read_text().splitlines()] if (work/'fake-lamp-commands.jsonl').is_file() else []
            if (work/'fake-pid.txt').exists():self.assertFalse(Path('/proc',(work/'fake-pid.txt').read_text()).exists(),'fake process leaked')
            return r.returncode,json.loads(r.stdout),cmds,{p.name for p in work.iterdir()}
    def test_preflight_pin_and_explicit_flag(self):
        for options in (dict(consent=False),dict(pin=False)):
            rc,r,cmds,files=self.run_fake(**options)
            self.assertNotEqual(rc,0);self.assertEqual(r["status"],"failed");self.assertNotIn("eula.txt",files);self.assertFalse(cmds)
    def test_unambiguous_fake_timeline(self):
        rc,r,cmds,_=self.run_fake();self.assertEqual(rc,0,r)
        self.assertEqual(r["scope"],"synthetic_protocol_fixture")
        t=r["runs"][0]["timeline"];self.assertEqual(t["first_unlit_offset"],4);self.assertEqual(t["first_restored_lit_offset"],0)
        samples=t["removal_samples"];base=samples[0]["game_time"]
        self.assertEqual([s["offset_ticks"] for s in samples],list(range(7)))
        self.assertEqual([s["lamp_lit"] for s in samples],[True]*4+[False]*3)
        for i,s in enumerate(samples):
            self.assertEqual(s["game_time"],base+i)
            self.assertEqual(s["game_time_before"],s["game_time_after"])
            self.assertEqual(s["predicate_count"],1)
            if i:
                self.assertEqual(s["step"]["before_game_time"],base+i-1)
                self.assertEqual(s["step"]["after_game_time"],base+i)
                self.assertEqual(s["step"]["stable_game_time"],base+i)
        trial=t["repower_before_due_trial"]
        self.assertTrue(trial["observed_lit_after_repower"]);self.assertEqual(trial["repower_offset_ticks"],1)
        self.assertFalse(any(x["command"].startswith(("fill ","setblock ","tick freeze")) for x in cmds if x["boot"]==2))
        from verify_lamp_timeline import validate_temporal
        summary=validate_temporal(t);self.assertEqual(summary["first_unlit_offset_ticks"],4)
        # Synthetic report validator shape tests; not a real-reference claim.
        for fn in (lambda v:v["removal_samples"][1]["step"].update(after_game_time=999),
                   lambda v:v["removal_samples"][2].update(predicate_count=2),
                   lambda v:v["removal_samples"][0].update(token="synthetic_wrong"),
                   lambda v:v["removal_samples"][0].update(game_time_after=999),
                   lambda v:v.update(first_unlit_offset=3),
                   lambda v:v["repower_before_due_trial"]["samples"][-1].update(lamp_lit=False)):
            bad=copy.deepcopy(t);fn(bad)
            with self.assertRaises(ValueError):validate_temporal(bad)
    def test_reject_ambiguous_or_inconsistent_time_and_markers(self):
        for mode in ("freeze_leak","step_jump","source_clock_jump","dual_marker","missing_marker","wrong_cancel","wrong_restart"):
            with self.subTest(mode=mode):
                rc,r,_,_=self.run_fake(mode)
                self.assertNotEqual(rc,0,r);self.assertEqual(r["status"],"failed")
if __name__=="__main__":unittest.main(verbosity=2)
