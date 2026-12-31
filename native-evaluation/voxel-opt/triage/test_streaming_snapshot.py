import copy,json,os,subprocess,tempfile,unittest,shutil
from pathlib import Path
import streaming_snapshot as s
from triage import Invalid
BASE=Path(__file__).resolve().parent.parent
class StreamingSnapshot(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        # Actual production-shaped Java encoder and its checked contract;
        # synthetic test fixture, not phone observation.
        with tempfile.TemporaryDirectory()as d:
            p=BASE/"streaming-preview-android";src=p/"src/io/opencore/voxelpreview"
            compiler=[shutil.which("javac")] if shutil.which("javac") else ["java","-m","jdk.compiler/com.sun.tools.javac.Main"]
            subprocess.run([*compiler,"-encoding","UTF-8","-d",d,*[str(src/x)for x in ("StreamingNativeContract.java","StreamingRoute.java","StreamingSnapshot.java","StreamingInput.java","StreamingEntryGate.java")],str(p/"tests/StreamingRouteContractTest.java"),str(Path(__file__).with_name("Snapshot021LocalFixtures.java")),str(Path(__file__).with_name("Snapshot022LocalFixtures.java")),str(Path(__file__).with_name("Snapshot023LocalFixtures.java")),str(Path(__file__).with_name("Snapshot024LocalFixtures.java"))],check=True,capture_output=True)
            cls.fixture=json.loads(subprocess.check_output(["java","-cp",d,"io.opencore.voxelpreview.StreamingRouteContractTest","snapshot"]))
            cls.candidate21=json.loads(subprocess.check_output(["java","-cp",d,"io.opencore.voxelpreview.Snapshot021LocalFixtures"]))
            cls.candidate22=json.loads(subprocess.check_output(["java","-cp",d,"io.opencore.voxelpreview.Snapshot022LocalFixtures"]))
            cls.candidate23=json.loads(subprocess.check_output(["java","-cp",d,"io.opencore.voxelpreview.Snapshot023LocalFixtures"]))
            cls.candidate24=json.loads(subprocess.check_output(["java","-cp",d,"io.opencore.voxelpreview.Snapshot024LocalFixtures"]))
    def test_exact_actual_java(self):
        key,d,m=s.parse(self.fixture);self.assertEqual(key,("0.17.0",30,"all_rebuilt"))
        self.assertEqual(d[:4],(200,80,0,9));self.assertEqual(m[0],73728)
        key18,_,_=s.parse(dict(self.fixture,app_version="0.18.0"));self.assertEqual(key18,("0.18.0",30,"all_rebuilt"))
        key19,_,_=s.parse(dict(self.fixture,app_version="0.19.0"));self.assertEqual(key19,("0.19.0",30,"all_rebuilt"))
        key20,_,_=s.parse(dict(self.fixture,app_version="0.20.0"));self.assertEqual(key20,("0.20.0",30,"all_rebuilt"))
        key21,_,_=s.parse(self.candidate21);self.assertEqual(key21,("0.21.0",30,"all_rebuilt"))
        key22,_,_=s.parse(self.candidate22);self.assertEqual(key22,("0.22.0",30,"all_rebuilt"))
        self.assertNotEqual(key21,key22)
        key23,_,_=s.parse(self.candidate23);self.assertEqual(key23,("0.23.0",30,"all_rebuilt"))
        self.assertNotEqual(key22,key23)
        key24,_,_=s.parse(self.candidate24);self.assertEqual(key24,("0.24.0",30,"all_rebuilt"))
        self.assertNotEqual(key23,key24)
        with self.assertRaises(Invalid):s.parse(dict(self.candidate24,app_version="0.25.0"))
        with self.assertRaises(Invalid):s.parse(dict(self.candidate24,kind="owned_egl_operation_window"))
        with self.assertRaises(Invalid):s.parse(dict(self.candidate23,app_version="0.25.0"))
        with self.assertRaises(Invalid):s.parse(dict(self.candidate23,kind="owned_egl_operation_window"))
        with self.assertRaises(Invalid):s.parse(dict(self.candidate22,app_version="0.25.0"))
        with self.assertRaises(Invalid):s.parse(dict(self.candidate22,kind="owned_egl_operation_window"))
        with self.assertRaises(Invalid):s.parse(dict(self.candidate21,scope="owned_egl_3d"))
        with self.assertRaises(Invalid):s.parse(dict(self.candidate21,kind="owned_egl_operation_window"))
    def test_bad_scope_privacy_and_bounds(self):
        for k,v in [("device",{}),("window_revision",-1),("frame_valid",False),("app_version","0.16.0"),("callback_target_hz",90),("scope","finite_nwp1"),("resident_sections",8),("radius",True),("session_completed_native_draws",0)]:
            a=copy.deepcopy(self.fixture);a[k]=v
            with self.assertRaises(Invalid):s.parse(a)
        for section,k,v in [("last_draw","known_faces",0),("last_draw","deferred_faces",221184),("last_draw","upload_bytes",28799),("last_draw","cache_hits",1),("last_draw","cache_entries",10),("logical_bytes","resident_section_payload",0),("logical_bytes","cached_gpu_payload",144*201),("logical_bytes","scratch_vertex_backing",2),("logical_bytes","transient_gpu_payload",1),("logical_bytes","peak_reserved_owner_payload",155709),("logical_bytes","owner_metadata_backing",1048577)]:
            a=copy.deepcopy(self.fixture);a[section][k]=v
            with self.assertRaises(Invalid):s.parse(a)
    def test_ranges_and_duplicate_inode(self):
        with tempfile.TemporaryDirectory()as d:
            p=Path(d);a=p/"one";b=p/"two";c=p/"three";alias=p/"alias"
            for path in (a,b,c):path.write_text(json.dumps(self.fixture))
            os.link(a,alias)
            self.assertEqual(s.aggregate([a])["reports_suppressed_small_groups"],1)
            r=s.aggregate([a,b,c,alias])
            self.assertEqual(r["reports_rejected"],1);self.assertEqual(r["groups"][0]["reports"],3)
            self.assertNotIn("window_revision",str(r));self.assertNotIn("session_completed_native_draws",str(r));self.assertNotIn(str(p),str(r))
if __name__=="__main__":unittest.main()
