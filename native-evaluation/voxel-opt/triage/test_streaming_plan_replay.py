"""Local-only synthetic Java encoder fixtures and privacy/aggregation gates."""
import copy,json,os,shutil,subprocess,tempfile,unittest
from pathlib import Path
from streaming_plan_replay import *

FIXTURE_DIR=None
MODES=("valid","max","partial","prescope-start_proof","prescope-clock","prescope-interrupted","prescope-deadline","prescope-native_status")
def source(mode):
    p=FIXTURE_DIR/f"replay018-{mode}.json"
    return json.loads(p.read_text())
def write(p,r):
    p.write_text(json.dumps(r,separators=(",",":")))
def scale(r,m):
    r=copy.deepcopy(r)
    r["elapsed_wall_ns"]*=m
    for step in r["steps"]:
        for k in WALL:step[k]*=m
    return r
class ReplayTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        global FIXTURE_DIR
        external=os.environ.get("NATIVE_PREVIEW_SYNTHETIC_FIXTURES")
        if external and (Path(external)/"replay019-valid.json").is_file() and (Path(external)/"replay020-valid.json").is_file() and (Path(external)/"replay021-local-valid.json").is_file() and (Path(external)/"replay022-local-valid.json").is_file() and (Path(external)/"replay023-local-valid.json").is_file() and (Path(external)/"replay024-local-valid.json").is_file():
            FIXTURE_DIR=Path(external)
            return
        # Self-contained trusted repository source compilation. No staged
        # /tmp checkout, device, credentials, network or retained raw output.
        temp=tempfile.TemporaryDirectory(prefix="replay018-local-tests-")
        cls.addClassCleanup(temp.cleanup);FIXTURE_DIR=Path(temp.name)
        classes=FIXTURE_DIR/"classes";classes.mkdir()
        voxel=Path(__file__).resolve().parent.parent
        stage=voxel/"streaming-benchmark-android"
        prod=voxel/"android"/"src"/"io"/"opencore"/"voxelpreview"
        staged=stage/"src"/"io"/"opencore"/"voxelpreview"
        files=["BenchmarkPlan.java","BenchmarkRunner.java","BenchmarkReport.java","BenchmarkSession.java",
               "BenchmarkImportGate.java","BenchmarkPlanBytes.java","StreamingEntryGate.java"]
        # Prefer committed reviewed source recipe; if it is not retained,
        # use exact production equivalents only when all are present.
        src=staged if all((staged/f).is_file() for f in files) else prod
        assert all((src/f).is_file() for f in files)
        tests=stage/"tests"/"BenchmarkAndroidContractTest.java"
        fixture=voxel.parent/"native-preview-telemetry"/"test"/"Replay018Fixtures.java"
        javac=shutil.which("javac")
        compiler=[javac] if javac else ["java","-m","jdk.compiler/com.sun.tools.javac.Main"]
        subprocess.run([*compiler,"-encoding","UTF-8","-d",str(classes),
                        *(str(src/f) for f in files),str(prod/"StreamingNativeContract.java"),
                        str(tests),str(fixture),str(fixture.with_name("Replay019Fixtures.java")),str(fixture.with_name("Replay020Fixtures.java")),str(Path(__file__).with_name("Replay021LocalFixtures.java")),str(Path(__file__).with_name("Replay022LocalFixtures.java")),str(Path(__file__).with_name("Replay023LocalFixtures.java")),str(Path(__file__).with_name("Replay024LocalFixtures.java"))],check=True,timeout=90)
        for mode in MODES:
            run=subprocess.run(["java","-cp",str(classes),"io.opencore.voxelpreview.Replay018Fixtures",mode],
                               check=True,timeout=30,stdout=subprocess.PIPE)
            assert 0<len(run.stdout)<=MAX_FILE_BYTES
            (FIXTURE_DIR/f"replay018-{mode}.json").write_bytes(run.stdout)
            run19=subprocess.run(["java","-cp",str(classes),"io.opencore.voxelpreview.Replay019Fixtures",mode],
                               check=True,timeout=30,stdout=subprocess.PIPE)
            assert 0<len(run19.stdout)<=MAX_FILE_BYTES
            (FIXTURE_DIR/f"replay019-{mode}.json").write_bytes(run19.stdout)
            run20=subprocess.run(["java","-cp",str(classes),"io.opencore.voxelpreview.Replay020Fixtures",mode],
                               check=True,timeout=30,stdout=subprocess.PIPE)
            assert 0<len(run20.stdout)<=MAX_FILE_BYTES
            (FIXTURE_DIR/f"replay020-{mode}.json").write_bytes(run20.stdout)
            run21=subprocess.run(["java","-cp",str(classes),"io.opencore.voxelpreview.Replay021LocalFixtures",mode],
                               check=True,timeout=30,stdout=subprocess.PIPE)
            assert 0<len(run21.stdout)<=MAX_FILE_BYTES
            (FIXTURE_DIR/f"replay021-local-{mode}.json").write_bytes(run21.stdout)
            run22=subprocess.run(["java","-cp",str(classes),"io.opencore.voxelpreview.Replay022LocalFixtures",mode],
                               check=True,timeout=30,stdout=subprocess.PIPE)
            assert 0<len(run22.stdout)<=MAX_FILE_BYTES
            (FIXTURE_DIR/f"replay022-local-{mode}.json").write_bytes(run22.stdout)
            run23=subprocess.run(["java","-cp",str(classes),"io.opencore.voxelpreview.Replay023LocalFixtures",mode],
                               check=True,timeout=30,stdout=subprocess.PIPE)
            assert 0<len(run23.stdout)<=MAX_FILE_BYTES
            (FIXTURE_DIR/f"replay023-local-{mode}.json").write_bytes(run23.stdout)
            run24=subprocess.run(["java","-cp",str(classes),"io.opencore.voxelpreview.Replay024LocalFixtures",mode],
                               check=True,timeout=30,stdout=subprocess.PIPE)
            assert 0<len(run24.stdout)<=MAX_FILE_BYTES
            (FIXTURE_DIR/f"replay024-local-{mode}.json").write_bytes(run24.stdout)
    def test_exact_018_java_encoder_and_prescope(self):
        for mode in MODES:
            r=source(mode);x=parse(strict_json(json.dumps(r).encode()))
            self.assertEqual(x.key[0],VERSION)
            if mode=="max":self.assertEqual((len(x.steps),x.frames,sum(s.signature[1] for s in x.steps)),(128,6000,6000))
            if mode.startswith("prescope"):
                self.assertEqual((x.reason,x.frames,x.verified,x.key[4],x.elapsed,x.steps),(mode[9:],0,0,-1,None,()))
    def test_exact_019_java_encoder_separate_version_scope(self):
        for mode in MODES:
            r19=json.loads((FIXTURE_DIR/f"replay019-{mode}.json").read_text())
            x19=parse(strict_json(json.dumps(r19).encode()))
            self.assertEqual(x19.key[0],"0.19.0")
            self.assertEqual((x19.valid,x19.reason,x19.frames,x19.verified),(parse(source(mode)).valid,parse(source(mode)).reason,parse(source(mode)).frames,parse(source(mode)).verified))
            self.assertNotEqual(x19.key,parse(source(mode)).key)
    def test_exact_020_java_encoder_separate_prospective_version_scope(self):
        for mode in MODES:
            r20=json.loads((FIXTURE_DIR/f"replay020-{mode}.json").read_text())
            x20=parse(strict_json(json.dumps(r20).encode()))
            self.assertEqual(x20.key[0],"0.20.0")
            self.assertEqual((x20.valid,x20.reason,x20.frames,x20.verified),(parse(source(mode)).valid,parse(source(mode)).reason,parse(source(mode)).frames,parse(source(mode)).verified))
            self.assertNotEqual(x20.key,parse(source(mode)).key)
    def test_exact_021_candidate_local_java_encoder_scope(self):
        for mode in MODES:
            r21=json.loads((FIXTURE_DIR/f"replay021-local-{mode}.json").read_text())
            x21=parse(strict_json(json.dumps(r21).encode()))
            x20=parse(json.loads((FIXTURE_DIR/f"replay020-{mode}.json").read_text()))
            self.assertEqual(x21.key[0],"0.21.0")
            self.assertEqual((x21.valid,x21.reason,x21.frames,x21.verified),(x20.valid,x20.reason,x20.frames,x20.verified))
            self.assertNotEqual(x21.key,x20.key)
            with self.assertRaises(Invalid):parse(dict(r21,app_version="0.25.0"))
            with self.assertRaises(Invalid):parse(dict(r21,scope="owned_egl_3d"))
            with self.assertRaises(Invalid):parse(dict(r21,kind="owned_egl_operation_window"))
    def test_exact_022_candidate_local_java_encoder_scope(self):
        for mode in MODES:
            r22=json.loads((FIXTURE_DIR/f"replay022-local-{mode}.json").read_text())
            x22=parse(strict_json(json.dumps(r22).encode()))
            x21=parse(json.loads((FIXTURE_DIR/f"replay021-local-{mode}.json").read_text()))
            self.assertEqual(x22.key[0],"0.22.0")
            self.assertEqual((x22.valid,x22.reason,x22.frames,x22.verified),(x21.valid,x21.reason,x21.frames,x21.verified))
            self.assertNotEqual(x22.key,x21.key)
            with self.assertRaises(Invalid):parse(dict(r22,app_version="0.25.0"))
            with self.assertRaises(Invalid):parse(dict(r22,scope="owned_egl_3d"))
            with self.assertRaises(Invalid):parse(dict(r22,kind="owned_egl_operation_window"))
    def test_exact_023_candidate_local_java_encoder_scope(self):
        for mode in MODES:
            r23=json.loads((FIXTURE_DIR/f"replay023-local-{mode}.json").read_text())
            x23=parse(strict_json(json.dumps(r23).encode()))
            x22=parse(json.loads((FIXTURE_DIR/f"replay022-local-{mode}.json").read_text()))
            self.assertEqual(x23.key[0],"0.23.0")
            self.assertEqual((x23.valid,x23.reason,x23.frames,x23.verified),(x22.valid,x22.reason,x22.frames,x22.verified))
            self.assertNotEqual(x23.key,x22.key)
            with self.assertRaises(Invalid):parse(dict(r23,app_version="0.25.0"))
            with self.assertRaises(Invalid):parse(dict(r23,scope="owned_egl_3d"))
            with self.assertRaises(Invalid):parse(dict(r23,kind="owned_egl_operation_window"))
    def test_exact_024_candidate_local_java_encoder_scope(self):
        for mode in MODES:
            r24=json.loads((FIXTURE_DIR/f"replay024-local-{mode}.json").read_text())
            x24=parse(strict_json(json.dumps(r24).encode()))
            x23=parse(json.loads((FIXTURE_DIR/f"replay023-local-{mode}.json").read_text()))
            self.assertEqual(x24.key[0],"0.24.0")
            self.assertEqual((x24.valid,x24.reason,x24.frames,x24.verified),(x23.valid,x23.reason,x23.frames,x23.verified))
            self.assertNotEqual(x24.key,x23.key)
            with self.assertRaises(Invalid):parse(dict(r24,app_version="0.25.0"))
            with self.assertRaises(Invalid):parse(dict(r24,scope="owned_egl_3d"))
            with self.assertRaises(Invalid):parse(dict(r24,kind="owned_egl_operation_window"))
    def test_exact_shape_group_and_invalid_never_timing(self):
        r=source("valid")
        with tempfile.TemporaryDirectory() as d:
            p=Path(d);paths=[]
            for m in (1,2,4):
                f=p/f"valid-{m}.json";write(f,scale(r,m));paths.append(f)
            intr=[source("prescope-"+mode) for mode in PRE_SCOPE]
            for k,x in enumerate(intr):
                f=p/f"invalid-{k}.json";write(f,x);paths.append(f)
            # A different step shape with same claimed plan hash cannot pool.
            y=scale(r,3);y["steps"][0]["action"]="look";f=p/"different.json";write(f,y);paths.append(f)
            # Whitespace/key-order changes cannot inflate exact-content counts.
            f=p/"copy.json";f.write_text(json.dumps(r,indent=4,sort_keys=True));paths.append(f)
            paths.append(paths[0])
            # Static symbolic/hard links: symlink refused, hardlink exact fd duplicate.
            alias=p/"hard.json";os.link(paths[0],alias);paths.append(alias)
            link=p/"fake-private-user.json";link.symlink_to(paths[0]);paths.append(link)
            fifo=p/"fifo-private";os.mkfifo(fifo);paths.append(fifo)
            bad=p/"broken";bad.write_text('{"path":"/synthetic/private/name"}');paths.append(bad)
            out=aggregate(paths)
            self.assertEqual(out["files_rejected"],3);self.assertEqual(out["duplicate_files_or_exact_contents"],3)
            self.assertEqual(out["distinct_valid_report_contents"],4);self.assertEqual(out["distinct_invalid_report_contents"],5)
            self.assertEqual(out["valid_contents_suppressed_small_groups"],1)
            self.assertEqual(len(out["valid_groups"]),1);self.assertEqual(len(out["invalid_groups"]),1)
            g=out["valid_groups"][0]
            self.assertEqual(g["elapsed_wall_ns"],{"min":r["elapsed_wall_ns"],"p50":2*r["elapsed_wall_ns"],"p95":4*r["elapsed_wall_ns"],"max":4*r["elapsed_wall_ns"]})
            for j,s in enumerate(r["steps"]):
                self.assertEqual(g["steps"][j]["wall_ns"]["step_wall_ns"]["p50"],2*s["step_wall_ns"])
            ig=out["invalid_groups"][0]
            self.assertEqual(ig["distinct_report_contents"],5)
            self.assertEqual(sum(ig["reason_counts"].values()),5)
            self.assertEqual(ig["observed_ok_frame_calls"],{"min":0,"max":0})
            self.assertFalse(any(k in ig for k in ("elapsed_wall_ns","steps","clock","wall_ns","dispatch_wall_sum_ns")))
            serial=json.dumps(out)
            self.assertNotIn("private/name",serial);self.assertNotIn("fake-private-user",serial);self.assertNotIn(str(p),serial)
            self.assertEqual(out["files_submitted"],out["distinct_valid_report_contents"]+out["distinct_invalid_report_contents"]+out["duplicate_files_or_exact_contents"]+out["files_rejected"])
    def test_bad_reports_and_small_suppression(self):
        r=source("prescope-native_status")
        with tempfile.TemporaryDirectory() as d:
            p=Path(d);f=p/"source";write(f,r)
            too_big=p/"big";too_big.write_bytes(b' '* (MAX_FILE_BYTES+1))
            leak=copy.deepcopy(r);leak["elapsed_wall_ns"]=1
            z=p/"wrong";write(z,leak)
            wrong=copy.deepcopy(r);wrong["app_version"]="0.17.0"
            w=p/"wrong_version";write(w,wrong)
            out=aggregate([f,z,w,too_big])
            self.assertEqual(out["files_rejected"],3)
            self.assertEqual(out["invalid_contents_suppressed_small_groups"],1)
            self.assertEqual(out["invalid_groups"],[])
            self.assertNotIn(r["plan_sha256"],json.dumps(out))
            with self.assertRaises(Invalid):aggregate([f]*(MAX_FILES+1))
if __name__=="__main__":unittest.main()
