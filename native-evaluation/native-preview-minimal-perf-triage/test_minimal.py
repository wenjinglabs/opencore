#!/usr/bin/env python3
"""Host-only actual Java encoder fixture inputs + authored synthetic mutants.
No report files or private values retained after tests; optional private
parity cases compare released Python projection acceptance to strict Worker
validator without invoking Worker/network.
"""
import base64,copy,json,os,re,tempfile,unittest
from pathlib import Path
import triage_minimal as m

def raw(r):return json.dumps(r,ensure_ascii=True,separators=(",",":")).encode("utf-8")
def get(r,n):return r[n]
class Tests(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory(prefix="minimal-perf-test-")
        self.root=Path(self.tmp.name);self.count=0
    def tearDown(self):self.tmp.cleanup()
    def put(self,r,name=None):
        self.count+=1;p=self.root/(name or f"fixture-{self.count}.json")
        p.write_bytes(r if type(r)is bytes else raw(r));return p
    def template(self,name):return copy.deepcopy(self.templates[name])
    def accepted(self,x,local=False):
        snap,replay=self.validator_local if local else self.validator_release
        try:
            data=x if type(x)is bytes else raw(x)
            m.project(replay.strict_json(data),snap,replay,local,b"test-only-fixed-ephemeral-key")
            return True
        except (m.Rejected,snap.Invalid,replay.Invalid,ValueError,TypeError,OverflowError,UnicodeError,OSError,RecursionError,KeyError):return False
    def replay_variant(self,j,internal_hash=None,shape=False):
        r=self.template("replay024-valid")
        # Authored synthetic timings, not measured performance. Both
        # named legal components and total remain exact within schema.
        r["steps"][0]["step_wall_ns"]+=4*j
        r["steps"][0]["frame_dispatch_wall_ns"]+=4*j
        r["elapsed_wall_ns"]+=4*j
        if internal_hash is not None:r["plan_sha256"]=internal_hash
        if shape:r["steps"][0]["action"]="look"
        return r
    def snap_variant(self,i):
        r=self.template("snapshot024")
        r["logical_bytes"]["peak_reserved_owner_payload"]+=i*100
        return r
    def test_actual_version_policy(self):
        for v in (24,25):
            for name in (f"snapshot0{v}",f"replay0{v}-valid",f"replay0{v}-max",f"replay0{v}-partial",f"replay0{v}-prescope-native_status"):
                r=self.template(name)
                self.assertEqual(self.accepted(r,False),v==24,name)
                self.assertTrue(self.accepted(r,True),name)
                for bad in ("unknown","0.26.0","0.25","0.25.0-beta","0.24.0\n",True):
                    x=copy.deepcopy(r);x["app_version"]=bad
                    self.assertFalse(self.accepted(x,True),(name,bad))
        out=m.aggregate([self.put(self.template("snapshot025")),self.put(self.template("replay025-valid"))])
        self.assertEqual(out["files_rejected"],2)
        out=m.aggregate([self.put(self.template("snapshot025")),self.put(self.template("replay025-valid"))],True)
        self.assertEqual(out["files_rejected"],0);self.assertEqual(out["version_policy"],"released_024_plus_reviewed_local_025")
        self.assertEqual(out["suppressed_distinct_snapshot_projections"],1);self.assertEqual(out["suppressed_distinct_valid_replay_projections"],1)
    def test_snapshot_minimum_and_privacy_dedupe(self):
        values=[self.snap_variant(i)for i in range(3)]
        paths=[self.put(r, "PRIVATE_filename_"+str(i)+".json")for i,r in enumerate(values)]
        dup=self.template("snapshot024");dup["window_revision"]=(1<<63)-1;dup["session_completed_native_draws"]=(1<<63)-2
        # Different exact raw counters cannot fabricate independent projections.
        paths.append(self.put(dup))
        paths.append(self.put(values[0])) # distinct inode, copy
        paths.append(paths[0]) # identical path
        hard=self.root/"hardlink-copy.json";os.link(paths[0],hard);paths.append(hard)
        # Snapshot with a different cache work group and only 1 projection.
        x=self.template("snapshot024");d=x["last_draw"];d["rebuilt_sections"]=0;d["cache_hits"]=9;d["upload_bytes"]=0
        paths.append(self.put(x))
        out=m.aggregate(paths)
        self.assertEqual(out["duplicate_files"],2);self.assertEqual(out["duplicate_projected_contents"],2)
        self.assertEqual(out["suppressed_distinct_snapshot_projections"],1)
        self.assertEqual(len(out["snapshot_groups"]),1);g=out["snapshot_groups"][0]
        self.assertEqual(g["distinct_projected_reports"],3);self.assertEqual(g["last_draw_cache_work"],"all_rebuilt")
        self.assertEqual(g["group_median"]["peak_reserved_owner_payload_bytes"],values[1]["logical_bytes"]["peak_reserved_owner_payload"])
        s=json.dumps(out);self.assertNotIn("PRIVATE_filename",s);self.assertNotIn("window_revision",s);self.assertNotIn(str((1<<63)-1),s)
        self.assertEqual(out,m.aggregate(list(reversed(paths))))
    def test_valid_replay_group_bounds_and_p95(self):
        a=[self.replay_variant(j)for j in range(20)];plan=a[0]["plan_sha256"]
        other="a"*64 if plan!="a"*64 else "b"*64
        b=[self.replay_variant(j,other)for j in range(100,103)]
        # Same claimed hash but different visible shape cannot pool.
        c=[self.replay_variant(j,shape=True)for j in range(2)]
        for r in a+b+c:self.assertTrue(self.accepted(r))
        paths=[self.put(x)for x in a+b+c]
        # Same minimal aggregate values, different individual step timings.
        dup=copy.deepcopy(a[5]);dup["steps"][0]["step_wall_ns"]-=1;dup["steps"][1]["step_wall_ns"]+=1
        dup["steps"][0]["frame_dispatch_wall_ns"]-=1;dup["steps"][1]["frame_dispatch_wall_ns"]+=1
        self.assertTrue(self.accepted(dup));paths.append(self.put(dup));paths.append(self.put(a[0]))
        out=m.aggregate(paths);self.assertEqual(out["duplicate_projected_contents"],2)
        self.assertEqual(out["suppressed_distinct_valid_replay_projections"],2)
        g=out["replay_matched_group_bounds"][0];self.assertEqual(g["eligible_exact_claimed_plan_shape_groups"],2)
        self.assertEqual(g["distinct_projected_reports_in_eligible_groups"],23)
        self.assertEqual(g["groups_with_at_least_20_distinct_projected_reports"],1)
        self.assertEqual(g["bounds_of_group_medians"]["elapsed_wall_ns"],{
            "min":a[9]["elapsed_wall_ns"],"max":b[1]["elapsed_wall_ns"]})
        self.assertEqual(g["bounds_of_group_p95"]["elapsed_wall_ns"],{
            "min":a[18]["elapsed_wall_ns"],"max":a[18]["elapsed_wall_ns"]})
        ticks=a[0]["planned_ticks"]
        def avg(x):return sum(s["frame_dispatch_wall_ns"]for s in x["steps"])//ticks
        self.assertEqual(g["bounds_of_group_medians"]["named_frame_dispatch_ns_per_planned_tick_floor"],{"min":avg(a[9]),"max":avg(b[1])})
        data=json.dumps(out)
        self.assertNotIn(plan,data);self.assertNotIn(other,data);self.assertNotIn("plan_sha256",data);self.assertNotIn("expected_move",data);self.assertNotIn("step_wall_ns",data)
        self.assertEqual(out,m.aggregate(list(reversed(paths))))
        # 3–19 distinct projections never emit a p95 summary.
        x=m.aggregate([self.put(self.replay_variant(j,other))for j in range(3)])
        self.assertIsNone(x["replay_matched_group_bounds"][0]["bounds_of_group_p95"])
    def test_invalid_reason_counts_no_progress_or_hash(self):
        r=self.template("replay024-partial");xs=[]
        for frames in (0,1,2):
            x=copy.deepcopy(r);x["observed_ok_frame_calls"]=frames;self.assertTrue(self.accepted(x));xs.append(self.put(x))
        # Different plan hash only: same minimal reason/counts projection.
        x=copy.deepcopy(r);x["plan_sha256"]="c"*64;xs.append(self.put(x))
        # Rare independent prescope reason: one projection suppressed.
        ys=self.template("replay024-prescope-native_status");xs.append(self.put(ys))
        out=m.aggregate(xs);self.assertEqual(out["duplicate_projected_contents"],1)
        self.assertEqual(out["suppressed_distinct_invalid_replay_projections"],1)
        self.assertEqual(len(out["invalid_reason_groups"]),1);g=out["invalid_reason_groups"][0]
        self.assertEqual(g,{"app_version":"0.24.0","callback_target_hz":r["callback_target_hz"],"reason":"interrupted","distinct_projected_invalid_reports":3})
        s=json.dumps(out);self.assertNotIn(r["plan_sha256"],s);self.assertNotIn("c"*64,s)
        self.assertNotIn("observed_ok_frame_calls",s);self.assertNotIn("verified_steps",s)
        self.assertEqual(out["replay_matched_group_bounds"],[])
    def test_hostile_privacy_and_strictness(self):
        a=self.template("snapshot024");b=self.template("replay024-valid");c=self.template("replay024-partial")
        bad=[]
        def mutant(r,fn):
            x=copy.deepcopy(r);fn(x);bad.append(raw(x))
        for extra in ("device_model","session_id","user","path","coordinates","owner","uuid","event_id","free_text","thermal_status"):
            mutant(a,lambda x,k=extra:x.update({k:"PRIVATE_UNSAFE_DATA"}))
            mutant(b,lambda x,k=extra:x.update({k:"PRIVATE_UNSAFE_DATA"}))
        for v in (True,0,-1,1<<63,1.2):
            mutant(a,lambda x,v=v:x.update({"window_revision":v}))
        for key,v in (("elapsed_wall_ns",0),("elapsed_wall_ns",120000000001),("planned_ticks",False),("planned_steps",129),("app_version","0.26.0")):
            mutant(b,lambda x,k=key,v=v:x.update({k:v}))
        mutant(a,lambda x:x["last_draw"].update({"upload_bytes":1}))
        mutant(a,lambda x:x["logical_bytes"].update({"cached_gpu_payload":1}))
        mutant(b,lambda x:x["steps"][0].update({"position":[1,2,3]}))
        mutant(b,lambda x:x["steps"][0].update({"step_wall_ns":1}))
        mutant(b,lambda x:x.update({"plan_sha256":"bad"}))
        mutant(c,lambda x:x.update({"elapsed_wall_ns":1,"clock":"monotonic_wall_ns","steps":[]}))
        for x in (b'\xff',b'\xef\xbb\xbf'+raw(a),raw(a)+b'{}',b'',b'\x00',b'{"kind":NaN}',b'{"kind":Infinity}',b'{"kind":"unknown"}',
                  raw(a).replace(b'"window_revision":1',b'"window_revision":-0'),b'{"kind":"streaming_preview_snapshot",'+raw(a)[1:],
                  raw(a).replace(b'"kind":"streaming_preview_snapshot"',b'"kind":"streaming_preview_snapshot","k\\u0069nd":"streaming_preview_snapshot"')):
            bad.append(x)
        for x in bad:
            self.assertFalse(self.accepted(x,True))
        paths=[self.put(x,"PRIVATE_name_"+str(i))for i,x in enumerate(bad)]
        # Bounded POSIX reader: directory, FIFO, symlink, oversized.
        q=self.root/"directory";q.mkdir();paths.append(q)
        q=self.root/"fifo";os.mkfifo(q);paths.append(q)
        q=self.root/"sym";q.symlink_to(paths[0]);paths.append(q)
        paths.append(self.put(b'x'*(160*1024+1)))
        out=m.aggregate(paths,True)
        self.assertEqual(out["files_rejected"],len(paths));self.assertEqual(out["snapshot_groups"],[])
        s=json.dumps(out);self.assertNotIn("PRIVATE",s);self.assertNotIn(str(self.root),s)
        with self.assertRaises(m.Rejected):m.aggregate([])
        with self.assertRaises(m.Rejected):m.aggregate([paths[0]]*257)
        # Cross-check all structurally valid/invalid released inputs with
        # exact Worker validator in separate offline JS run; no raw output.
        if self.parity:
            cases=[raw(self.template(k))for k in self.templates]+bad
            cases += [raw(self.replay_variant(j))for j in range(20)]
            cases += [raw(self.snap_variant(j))for j in range(10)]
            with self.parity.open("w")as f:
                for data in cases:
                    # oversize or arbitrary binary cases use the explicit
                    # strict UTF-8/size parity path in the JS script.
                    f.write(json.dumps({"input_b64":base64.b64encode(data).decode("ascii"),"accepted":self.accepted(data,False)})+"\n")

def main():
    import argparse
    p=argparse.ArgumentParser();p.add_argument("--fixtures",type=Path,required=True);p.add_argument("--private-parity",type=Path);a=p.parse_args()
    Test_templates={}
    for ver in (24,25):
        for suffix in ("snapshot","replay-valid","replay-max","replay-partial","replay-prescope-native_status"):
            k=f"snapshot0{ver}"if suffix=="snapshot"else f"replay0{ver}-"+suffix[7:]
            Test_templates[k]=json.loads((a.fixtures/(k+".json")).read_text())
    Tests.templates=Test_templates;Tests.parity=a.private_parity;Tests.validator_release=m.validators(False);Tests.validator_local=m.validators(True)
    res=unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Tests))
    print(json.dumps({"scope":"actual_authored_Java_fixtures_and_synthetic_hostile_local_triage_no_queue","tests":res.testsRun,"passed":res.wasSuccessful(),"network":False,"physical_device":False},sort_keys=True))
    return 0 if res.wasSuccessful()else 1
if __name__=="__main__":raise SystemExit(main())
