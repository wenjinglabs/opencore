"""Actual isolated encoder + hostile synthetic report parser tests, not devices."""
import copy,json,shutil,subprocess,tempfile,unittest,sys
from pathlib import Path
import sustained_triage as s
from triage import Invalid

ROOT=Path(__file__).resolve().parent.parent
P=ROOT/"sustained-feedback-prototype"
PROD=ROOT/"android/src/io/opencore/voxelpreview"
JAVA=r'''
package io.opencore.voxelpreview;
import io.opencore.voxelpreview.SustainedTiming.*;
final class TriageFixture {
 public static void main(String[] args){
    long second=SustainedTiming.SECOND,start=second;
    Scope scope=new Scope(Storage.TYPED_VXS2,Renderer.TYPED_BASELINE,1080,720,30);
    SustainedTiming s=new SustainedTiming();s.start(start,1,scope,30);Object run=s.runIdentity();
    for(int i=0;i<900;i++)s.successfulCallback(start+i*(second/30),1,i%4==3,1_000_000,-1);
    s.stop(start+30*second,1);
    ResourceWindow w=new ResourceWindow();w.begin(run,start,start+30*second,true);
    w.complete(w.request(run,start),start+1,0,512);w.complete(w.request(run,start+10*second),start+10*second+1,2,-1);
    ResourceWindow.Summary r=w.close(run,true,s.result().endNs);
    System.out.println(SustainedReport.encode("0.14.0",s.result(),r));
    s.start(start,1,scope,120);s.interrupt(start+1,Reason.FOCUS_LOST);
    System.out.println(SustainedReport.encode("0.14.0",s.result(),r));
    s.start(start,1,scope,30);s.successfulCallback(start-1,1,false,0,0);
    System.out.println(SustainedReport.encode(null,s.result(),null));
    s.start(start,1,scope,120);
    for(int i=0;i<930;i++)s.successfulCallback(start+i*(second/30),1,i%4==3,1_000_000,500000);
    s.stop(start+31*second,1);
    System.out.println(SustainedReport.encode("0.14.0",s.result(),null));
 }
}
'''
class Sustained(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        def encode(source,java):
            with tempfile.TemporaryDirectory()as td:
                p=Path(td);f=p/"TriageFixture.java";f.write_text(java)
                compiler=[shutil.which("javac")]if shutil.which("javac")else["java","-m","jdk.compiler/com.sun.tools.javac.Main"]
                subprocess.run(compiler+["-d",str(p),str(f)]+[str(source/n)for n in("SustainedTiming.java","ResourceWindow.java","SustainedReport.java")],check=True,capture_output=True)
                return list(map(json.loads,subprocess.check_output(["java","-cp",str(p),"io.opencore.voxelpreview.TriageFixture"],text=True).splitlines()))
        cls.rows=encode(P,JAVA)
        cls.finite_rows=None;cls.candidate21_rows=None;cls.candidate22_rows=None;cls.candidate23_rows=None;cls.candidate24_rows=None
        if (PROD/"SustainedTiming.java").is_file() and "FINITE_NWP1" in (PROD/"SustainedTiming.java").read_text():
            cls.finite_rows=encode(PROD,JAVA.replace("0.14.0","0.15.0").replace(
                "Storage.TYPED_VXS2,Renderer.TYPED_BASELINE","Storage.FINITE_NWP1,Renderer.FINITE_BASELINE"))
            cls.candidate21_rows=encode(PROD,JAVA.replace("0.14.0","0.21.0").replace(
                "Storage.TYPED_VXS2,Renderer.TYPED_BASELINE","Storage.FINITE_NWP1,Renderer.FINITE_BASELINE"))
            cls.candidate22_rows=encode(PROD,JAVA.replace("0.14.0","0.22.0").replace(
                "Storage.TYPED_VXS2,Renderer.TYPED_BASELINE","Storage.FINITE_NWP1,Renderer.FINITE_BASELINE"))
            cls.candidate23_rows=encode(PROD,JAVA.replace("0.14.0","0.23.0").replace(
                "Storage.TYPED_VXS2,Renderer.TYPED_BASELINE","Storage.FINITE_NWP1,Renderer.FINITE_BASELINE"))
            cls.candidate24_rows=encode(PROD,JAVA.replace("0.14.0","0.24.0").replace(
                "Storage.TYPED_VXS2,Renderer.TYPED_BASELINE","Storage.FINITE_NWP1,Renderer.FINITE_BASELINE"))
    def test_candidate_local_021_actual_encoder(self):
        self.assertIsNotNone(self.candidate21_rows)
        a,b,c,d=self.candidate21_rows
        self.assertEqual(a["app_version"],"0.21.0")
        self.assertEqual(s.parse(a).key[:3],("0.21.0","finite_nwp1","finite_baseline"))
        self.assertFalse(s.parse(b).valid);self.assertEqual(s.parse(d).reason,"user_stopped")
        for bad in [dict(a,app_version="0.25.0"),dict(a,report_schema_version=1),dict(a,kind="owned_egl_operation_window")]:
            with self.assertRaises(Invalid):s.parse(bad)
    def test_candidate_local_022_actual_encoder(self):
        self.assertIsNotNone(self.candidate22_rows)
        a,b,c,d=self.candidate22_rows
        self.assertEqual(a["app_version"],"0.22.0")
        self.assertEqual(s.parse(a).key[:3],("0.22.0","finite_nwp1","finite_baseline"))
        self.assertFalse(s.parse(b).valid);self.assertEqual(s.parse(d).reason,"user_stopped")
        self.assertNotEqual(s.parse(a).key,s.parse(self.candidate21_rows[0]).key)
        for bad in [dict(a,app_version="0.25.0"),dict(a,report_schema_version=1),dict(a,kind="owned_egl_operation_window")]:
            with self.assertRaises(Invalid):s.parse(bad)
    def test_candidate_local_023_actual_encoder(self):
        self.assertIsNotNone(self.candidate23_rows)
        a,b,c,d=self.candidate23_rows
        self.assertEqual(a["app_version"],"0.23.0")
        self.assertEqual(s.parse(a).key[:3],("0.23.0","finite_nwp1","finite_baseline"))
        self.assertFalse(s.parse(b).valid);self.assertEqual(s.parse(d).reason,"user_stopped")
        self.assertNotEqual(s.parse(a).key,s.parse(self.candidate22_rows[0]).key)
        for bad in [dict(a,app_version="0.25.0"),dict(a,report_schema_version=1),dict(a,kind="owned_egl_operation_window")]:
            with self.assertRaises(Invalid):s.parse(bad)
    def test_candidate_local_024_actual_encoder(self):
        self.assertIsNotNone(self.candidate24_rows)
        a,b,c,d=self.candidate24_rows
        self.assertEqual(a["app_version"],"0.24.0")
        self.assertEqual(s.parse(a).key[:3],("0.24.0","finite_nwp1","finite_baseline"))
        self.assertFalse(s.parse(b).valid);self.assertEqual(s.parse(d).reason,"user_stopped")
        self.assertNotEqual(s.parse(a).key,s.parse(self.candidate23_rows[0]).key)
        for bad in [dict(a,app_version="0.25.0"),dict(a,report_schema_version=1),dict(a,kind="owned_egl_operation_window")]:
            with self.assertRaises(Invalid):s.parse(bad)
    def test_actual_encoder(self):
        a,b,c,d=map(s.parse,self.rows)
        self.assertTrue(a.valid);self.assertEqual(a.callback_count,900);self.assertEqual(a.metrics[0][0],225)
        self.assertEqual(a.metrics[0][3],((1000000,1000000),)*3)
        self.assertIsNone(a.metrics[1][3]);self.assertEqual(a.resource,(2,2,1,2,512))
        self.assertFalse(b.valid);self.assertIsNone(b.metrics);self.assertEqual(c.reason,"invalid_clock");self.assertIsNone(c.elapsed)
        self.assertTrue(d.valid);self.assertEqual(d.reason,"user_stopped");self.assertEqual(d.elapsed,31*s.SECOND)
    def test_finite_schema2(self):
        if self.finite_rows is not None:
            a=self.finite_rows[0];self.assertEqual(a["report_schema_version"],2)
            self.assertEqual(a["app_version"],"0.15.0")
            self.assertFalse(s.parse(self.finite_rows[1]).valid)
            self.assertEqual(s.parse(self.finite_rows[3]).reason,"user_stopped")
        else:
            a=copy.deepcopy(self.rows[0]);a.update(app_version="0.15.0",report_schema_version=2)
            a["scope"].update(world_storage="finite_nwp1",renderer_path="finite_baseline")
        self.assertEqual(s.parse(a).key[:3],("0.15.0","finite_nwp1","finite_baseline"))
        a16=dict(a,app_version="0.16.0");self.assertEqual(s.parse(a16).key[:3],("0.16.0","finite_nwp1","finite_baseline"))
        with self.assertRaises(Invalid): s.parse(dict(a16,report_schema_version=1))
        a17=dict(a,app_version="0.17.0");self.assertEqual(s.parse(a17).key[:3],("0.17.0","finite_nwp1","finite_baseline"))
        with self.assertRaises(Invalid): s.parse(dict(a17,report_schema_version=1))
        a18=dict(a,app_version="0.18.0");self.assertEqual(s.parse(a18).key[:3],("0.18.0","finite_nwp1","finite_baseline"))
        a19=dict(a,app_version="0.19.0");self.assertEqual(s.parse(a19).key[:3],("0.19.0","finite_nwp1","finite_baseline"))
        a20=dict(a,app_version="0.20.0");self.assertEqual(s.parse(a20).key[:3],("0.20.0","finite_nwp1","finite_baseline"))
        with self.assertRaises(Invalid): s.parse(dict(a18,report_schema_version=1))
        for b in [dict(a,report_schema_version=1),dict(a,app_version="0.14.0")]:
            with self.assertRaises(Invalid):s.parse(b)
        b=copy.deepcopy(a);b["scope"]["renderer_path"]="typed_baseline"
        with self.assertRaises(Invalid):s.parse(b)
    def test_invalid_mutations(self):
        changes=[
            lambda r:r.update(app_version="PRIVATE_USER"),
            lambda r:r.update(app_version="0.13.0"),
            lambda r:r.update(extra="private raw"),
            lambda r:r.update(sample_stride=True),
            lambda r:r.update(report_valid=1),
            lambda r:r.update(reason="focus_lost"),
            lambda r:r.update(elapsed_ns=1),
            lambda r:r["scope"].update(renderer_path="original_baseline"),
            lambda r:r["scope"].update(surface_width_px=0),
            lambda r:r["scope"].update(callback_request_target_hz=120),
            lambda r:r["histogram"].update(logical_counter_bytes=7105),
            lambda r:r["timing"].update(end_from_last_callback_start_ns=12),
            lambda r:r["timing"].update(first_callback_start_offset_ns=r["elapsed_ns"]),
            lambda r:r["timing"].update(successful_callbacks=1),
            lambda r:r["timing"].update(successful_callbacks=4_000_000),
            lambda r:r["timing"].update(boundary_samples_omitted=1),
            lambda r:r["timing"]["gl_thread_cpu"].update(count=2),
            lambda r:r["timing"]["callback_start_interval"].update(count=4),
            lambda r:r["timing"]["callback_work_wall"].update(p50_low_ns=999999),
            lambda r:r["timing"]["callback_work_wall"].update(p99_high_ns=None),
            lambda r:r["resource_observations"].update(requested_count=4),
            lambda r:r["resource_observations"].update(max_observed_thermal_status=7),
            lambda r:r["resource_observations"].update(pss_count=0),
        ]
        for edit in changes:
            r=copy.deepcopy(self.rows[0]);edit(r)
            with self.subTest(edit=edit),self.assertRaises((Invalid,TypeError)):s.parse(r)
        for edit in [lambda r:r.update(timing=self.rows[0]["timing"]),lambda r:r.update(resource_observations=self.rows[0]["resource_observations"]),lambda r:r.update(reason="target_reached")]:
            r=copy.deepcopy(self.rows[1]);edit(r)
            with self.assertRaises(Invalid):s.parse(r)
    def test_group_privacy_and_brackets(self):
        with tempfile.TemporaryDirectory()as td:
            p=Path(td);files=[]
            for i,r in enumerate([self.rows[0]]*3+[self.rows[1]]*3+[self.rows[2]]+[self.rows[3]]*2):
                f=p/f"Private_{i}.json";f.write_text(json.dumps(r));files.append(f)
            result=s.aggregate(files)
            self.assertEqual(result["submitted_report_count"],9)
            self.assertEqual(result["groups_suppressed_for_small_count"],2)
            self.assertEqual(result["reports_in_suppressed_groups"],3)
            self.assertEqual(len(result["groups"]),2)
            valid=next(x for x in result["groups"]if x["report_valid"])
            timing=valid["timing"]["callback_work_wall"]
            self.assertEqual(timing["report_percentile_brackets"]["p50"]["report_rank_50_bracket_ns"],[1000000,1000000])
            self.assertIsNone(valid["timing"]["gl_thread_cpu"]["report_percentile_brackets"]["p99"]["report_rank_95_bracket_ns"])
            self.assertEqual(valid["resource_observations"]["max_observed_pss_kib"]["p50"],512)
            self.assertNotIn("Private_",json.dumps(result))
            f=p/"failure";f.write_text('{"kind":"SECRET","kind":"other"}')
            r=subprocess.run([sys.executable,str(Path(s.__file__)),str(files[0]),str(f)],capture_output=True,text=True)
            self.assertEqual(r.returncode,1);self.assertNotIn("SECRET",r.stdout+r.stderr);self.assertNotIn(str(p),r.stdout+r.stderr)
if __name__=="__main__":unittest.main()
