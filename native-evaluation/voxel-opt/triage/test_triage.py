"""Synthetic fixtures and source-contract checks only; no device exports."""
import copy
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest
import triage as t

PRIVATE_TEXT="SECRET raw feedback /data/private/identity_72"
PRIVATE_MODEL="Private Model serial1234"
PRIVATE_MFR="Private Manufacturer"

def q(count=128,v=100):
    return {"count":count,"p50_ns":v if count>=8 else None,
            "p95_ns":v*2 if count>=8 else None,"p99_ns":v*3 if count>=8 else None}
def perf(v=100,count=128,*,version="0.11.0",storage="legacy_vxl1",path="original_baseline",target=60,w=1080,h=1920,thermal=0,window=True,device=True,memory=True,cpu=True):
    timing=None if not window else {"renderer_path":path,"surface_width_px":w,"surface_height_px":h,
       "callback_request_target_hz":target,"callback_pacing_mode":"continuous" if target==0 else "choreographer_when_dirty",
       "callback_work_wall":q(count,v),"gl_thread_cpu":q(count,v//2) if cpu else q(0),"callback_start_interval":q(count,v*10)}
    result={"report_schema_version":2 if version in ("0.15.0","0.16.0","0.17.0","0.18.0","0.19.0","0.20.0","0.21.0","0.22.0","0.23.0","0.24.0") else 1,"kind":t.PERF_KIND,"app_version":version,"sample_stride":4,"window_capacity":128,
        "min_samples_for_quantiles":8,"scope":t.FRAME_SCOPE,
        "device":{"manufacturer":PRIVATE_MFR,"model":PRIVATE_MODEL,"android_api_level":37} if device else None,
        "thermal_status_at_export":thermal if device else None,
        "memory_at_export":{"scope":t.MEMORY_SCOPE,"process_pss_kib":10000+v,"estimated_java_heap_used_bytes":100000+v,
                            "native_allocator_allocated_bytes":200000+v} if memory else None,
        "timing_window":timing,"feedback":{"message":PRIVATE_TEXT}}
    if version!="0.11.0":result["world_storage"]=storage
    return result
def exit_report(code="java_crash",api=37):
    return {"schema_version":1,"kind":t.EXIT_KIND,"classification":code,"android_api_level":api,
            "evidence":"android_exit_info_pid_name_time_token" if code in t.MATCHED else "marker_only"}
def files(d,records):
    out=[]
    for i,r in enumerate(records):
        p=d/f"private-path-{i}.json";p.write_text(json.dumps(r,ensure_ascii=False),encoding="utf-8");out.append(p)
    return out

class Contract(unittest.TestCase):
    def test_current_source_constants_and_fields(self):
        src=Path(__file__).resolve().parents[1]/"android"/"src"/"io"/"opencore"/"voxelpreview"
        m=(src/"MainActivity.java").read_text();scope=re.search(r'private static final String FRAME_SCOPE="([^"]+)";',m).group(1)
        self.assertEqual(scope,t.FRAME_SCOPE)
        body=m.split("private static JSONObject performanceJson(",1)[1].split("private void showWorldBackup",1)[0]
        self.assertEqual(set(re.findall(r'\.put\("([a-z0-9_]+)"',body)),{
            "report_schema_version","kind","app_version","sample_stride","window_capacity","min_samples_for_quantiles","scope","world_storage",
            "manufacturer","model","android_api_level","device","thermal_status_at_export","process_pss_kib","estimated_java_heap_used_bytes",
            "native_allocator_allocated_bytes","memory_at_export","timing_window","renderer_path","surface_width_px","surface_height_px",
            "callback_request_target_hz","callback_pacing_mode","callback_work_wall","gl_thread_cpu","callback_start_interval","feedback","message"})
        self.assertIn(t.MEMORY_SCOPE,body)
        timing=(src/"FrameTiming.java").read_text()
        self.assertIn("CAPACITY=128, STRIDE=4, MIN_SAMPLES=8",timing)
        self.assertIn("raw==30||raw==60?raw:0",(src/"CallbackPacer.java").read_text())
        exits=(src/"ExitPolicy.java").read_text()
        pairs=re.findall(r'\b[A-Z_]+\("([a-z_]+)", (true|false),',exits)
        self.assertEqual({k for k,v in pairs if v=="true"},t.MATCHED)
        self.assertEqual({k for k,v in pairs if v=="false"},t.MARKER_ONLY)
        manifest=(src.parents[3]/"AndroidManifest.xml").read_text()
        version=re.search(r'android:versionName="([^"]+)"',manifest).group(1)
        self.assertIn(version,t.VERSIONS)

class Validation(unittest.TestCase):
    def assert_bad(self,r,kind="perf"):
        with self.assertRaises((t.Invalid,UnicodeError)):
            (t.parse_perf if kind=="perf" else t.parse_exit)(r)
    def test_reject_malformed_schema_values(self):
        changes=[
            lambda r:r.update(report_schema_version=True),lambda r:r.update(report_schema_version=1.0),
            lambda r:r.update(app_version="0.12.0-private-account"),
            lambda r:r.update(scope="changed"),lambda r:r.update(sample_stride=8),lambda r:r.update(extra="rogue"),
            lambda r:r.update(world_storage="legacy_vxl1"), # authentic 0.11 has no such field
            lambda r:r.update(app_version="0.12.0"), # 0.12 requires world_storage
            lambda r:r.update(app_version="0.13.0"), # same explicit storage
            lambda r:r.update(app_version="0.14.0"), # requires explicit storage
            lambda r:r.update(app_version="0.15.0"), # requires schema2 with explicit storage
            lambda r:r.update(app_version="0.16.0"), # future unsupported
            lambda r:r["timing_window"].update(renderer_path="typed_baseline"),
            lambda r:r["timing_window"].update(surface_width_px=0),
            lambda r:r["timing_window"].update(surface_height_px=t.MAX_DIMENSION+1),
            lambda r:r["timing_window"].update(callback_request_target_hz=90),
            lambda r:r["timing_window"].update(callback_request_target_hz=True),
            lambda r:r["timing_window"].update(callback_pacing_mode="continuous"),
            lambda r:r["timing_window"]["callback_work_wall"].update(count=129),
            lambda r:r["timing_window"]["callback_work_wall"].update(p50_ns=0),
            lambda r:r["timing_window"]["callback_work_wall"].update(p95_ns=t.MAX_NS+1),
            lambda r:r["timing_window"]["callback_work_wall"].update(p99_ns=1),
            lambda r:r["timing_window"]["callback_work_wall"].update(p50_ns=True),
            lambda r:r["timing_window"]["callback_work_wall"].update(p95_ns=2.5),
            lambda r:r["timing_window"]["callback_work_wall"].update(count=7), # stale quantiles
            lambda r:r["timing_window"]["callback_start_interval"].update(count=127),
            lambda r:r["timing_window"]["gl_thread_cpu"].update(count=129),
            lambda r:r.update(device=None), # thermal without device
            lambda r:r.update(thermal_status_at_export=7),
            lambda r:r["device"].update(android_api_level=28),
            lambda r:r["device"].update(serial="private"),
            lambda r:r["feedback"].update(message="a"*1001),
            lambda r:r["feedback"].update(message="😀"*501),
            lambda r:r["device"].update(model="\ud800"),
            lambda r:r["feedback"].update(extra="private"),
            lambda r:r["memory_at_export"].update(process_pss_kib=0),
            lambda r:r["memory_at_export"].update(process_pss_kib=1<<31),
            lambda r:r["memory_at_export"].update(estimated_java_heap_used_bytes=-1),
            lambda r:r["memory_at_export"].update(scope="peak"),
        ]
        for mutate in changes:
            r=perf();mutate(r)
            with self.subTest(mutation=mutate):self.assert_bad(r)
    def test_compatible_optional_fields(self):
        self.assertIsNone(t.parse_perf(perf(device=False,memory=False,window=False)).timing)
        p=t.parse_perf(perf(count=7,cpu=False,version="0.12.0",storage="typed_vxs2",path="typed_baseline",target=0))
        self.assertEqual(p.timing,((7,None),(0,None),(7,None)))
        r=perf();r["memory_at_export"].update(process_pss_kib=None,estimated_java_heap_used_bytes=0,native_allocator_allocated_bytes=None)
        self.assertEqual(t.parse_perf(r).memory,(None,0,None))
        r=perf();r["feedback"]=None;r["device"]=None;r["thermal_status_at_export"]=None
        self.assertNotIn(PRIVATE_TEXT,repr(t.parse_perf(r)))
    def test_release_specific_shapes(self):
        older=perf();newer=perf(version="0.12.0")
        self.assertNotIn("world_storage",older);self.assertIn("world_storage",newer)
        self.assertEqual(t.parse_perf(older).key[:3],("0.11.0","legacy_vxl1","original_baseline"))
        self.assertEqual(t.parse_perf(newer).key[:3],("0.12.0","legacy_vxl1","original_baseline"))
        current=perf(version="0.13.0",storage="typed_vxs2",path="typed_baseline")
        self.assertEqual(t.parse_perf(current).key[:3],("0.13.0","typed_vxs2","typed_baseline"))
        current14=perf(version="0.14.0",storage="typed_vxs2",path="typed_baseline")
        self.assertEqual(t.parse_perf(current14).key[:3],("0.14.0","typed_vxs2","typed_baseline"))
        finite15=perf(version="0.15.0",storage="finite_nwp1",path="finite_baseline")
        self.assertEqual(t.parse_perf(finite15).key[:3],("0.15.0","finite_nwp1","finite_baseline"))
        finite16=perf(version="0.16.0",storage="finite_nwp1",path="finite_baseline")
        self.assertEqual(t.parse_perf(finite16).key[:3],("0.16.0","finite_nwp1","finite_baseline"))
        with self.assertRaises(t.Invalid): t.parse_perf(dict(finite16,report_schema_version=1))
        finite17=perf(version="0.17.0",storage="finite_nwp1",path="finite_baseline")
        self.assertEqual(t.parse_perf(finite17).key[:3],("0.17.0","finite_nwp1","finite_baseline"))
        with self.assertRaises(t.Invalid): t.parse_perf(dict(finite17,report_schema_version=1))
        finite18=perf(version="0.18.0",storage="finite_nwp1",path="finite_baseline")
        self.assertEqual(t.parse_perf(finite18).key[:3],("0.18.0","finite_nwp1","finite_baseline"))
        finite19=perf(version="0.19.0",storage="finite_nwp1",path="finite_baseline")
        self.assertEqual(t.parse_perf(finite19).key[:3],("0.19.0","finite_nwp1","finite_baseline"))
        finite20=perf(version="0.20.0",storage="finite_nwp1",path="finite_baseline")
        self.assertEqual(t.parse_perf(finite20).key[:3],("0.20.0","finite_nwp1","finite_baseline"))
        # Verify released 0.21 and candidate-local 0.22 exact old schema2/storage/path, not new owned EGL report.
        finite21=perf(version="0.21.0",storage="finite_nwp1",path="finite_baseline")
        self.assertEqual(t.parse_perf(finite21).key[:3],("0.21.0","finite_nwp1","finite_baseline"))
        finite22=perf(version="0.22.0",storage="finite_nwp1",path="finite_baseline")
        self.assertEqual(t.parse_perf(finite22).key[:3],("0.22.0","finite_nwp1","finite_baseline"))
        finite23=perf(version="0.23.0",storage="finite_nwp1",path="finite_baseline")
        self.assertEqual(t.parse_perf(finite23).key[:3],("0.23.0","finite_nwp1","finite_baseline"))
        finite24=perf(version="0.24.0",storage="finite_nwp1",path="finite_baseline")
        self.assertEqual(t.parse_perf(finite24).key[:3],("0.24.0","finite_nwp1","finite_baseline"))
        self.assert_bad(dict(finite24,app_version="0.25.0"))
        self.assert_bad(dict(finite22,report_schema_version=1))
        self.assert_bad(dict(finite22,kind="owned_egl_operation_window"))
        self.assert_bad(dict(finite21,report_schema_version=1))
        self.assert_bad(dict(finite21,world_storage="owned_egl_3d"))
        self.assert_bad(dict(finite21,kind="owned_egl_operation_window"))
        with self.assertRaises(t.Invalid): t.parse_perf(dict(finite18,report_schema_version=1))
        self.assertEqual(t.parse_perf(perf(version="0.15.0",storage="finite_nwp1",window=False)).key[:3],("0.15.0","finite_nwp1","not_sampled"))
        bad=dict(finite15,report_schema_version=1);self.assert_bad(bad)
        bad=dict(finite15,world_storage="typed_vxs2");self.assert_bad(bad)
        old_unknown=dict(older,app_version="unknown")
        self.assertEqual(t.parse_perf(old_unknown).key[:3],("unknown","legacy_schema_unversioned","original_baseline"))
        new_unknown=dict(newer,app_version="unknown")
        self.assertEqual(t.parse_perf(new_unknown).key[:3],("unknown","legacy_vxl1","original_baseline"))
        old_unknown["timing_window"]["renderer_path"]="typed_baseline";self.assert_bad(old_unknown)
    def test_exit_enum_and_evidence(self):
        for code in t.MATCHED|t.MARKER_ONLY:
            api=29 if code=="unknown_platform" else 37
            self.assertEqual(t.parse_exit(exit_report(code,api)),code)
        self.assertEqual(t.parse_exit(exit_report("unknown_clock",29)),"unknown_clock")
        for r in [exit_report("java_crash",29),exit_report("unknown_platform",30),exit_report("unknown_token",29),
                  dict(exit_report(),evidence="marker_only"),dict(exit_report("unknown_query"),evidence="android_exit_info_pid_name_time_token"),
                  dict(exit_report(),classification="private"),dict(exit_report(),app_version="0.11.0"),dict(exit_report(),android_api_level=True)]:
            self.assert_bad(r,"exit")
    def test_file_bounds_and_json(self):
        with tempfile.TemporaryDirectory() as tmp:
            d=Path(tmp);p=d/"report.json"
            for raw in [b'{"x":1,"x":2}',b'{"x":{"z":1,"z":2}}',b'{"x":NaN}',b'{"x":1.0}',b'\xff',b'['*5000,b' '*(t.MAX_FILE_BYTES+1)]:
                p.write_bytes(raw)
                with self.assertRaises((t.Invalid,ValueError,UnicodeError,RecursionError)):t.read_report(p)
            with self.assertRaises(t.Invalid):t.aggregate([p]*(t.MAX_FILES+1))
            if hasattr(os,"mkfifo"):
                fifo=d/"fifo";os.mkfifo(fifo)
                with self.assertRaises(t.Invalid):t.read_report(fifo)
            if hasattr(os,"O_NOFOLLOW"):
                p.write_text("{}");link=d/"symlink";link.symlink_to(p)
                with self.assertRaises(OSError):t.read_report(link)

class Aggregation(unittest.TestCase):
    def test_equal_report_weight_and_metric_readiness(self):
        rs=[perf(100,count=8),perf(900,count=128),perf(200,count=64,cpu=False)]
        with tempfile.TemporaryDirectory() as tmp:
            out=t.aggregate(files(Path(tmp),rs))
        g=out["performance"]["groups"][0]
        self.assertEqual(g["submitted_report_count"],3)
        wall=g["timing"]["callback_work_wall"]
        self.assertEqual(wall["quantile_of_report_values_ns"]["p50_ns"],{"p50":200,"p95":900})
        self.assertEqual(wall["quantile_of_report_values_ns"]["p95_ns"],{"p50":400,"p95":1800})
        cpu=g["timing"]["gl_thread_cpu"]; self.assertEqual(cpu["ready_report_count"],2)
        self.assertTrue(all(v is None for v in cpu["quantile_of_report_values_ns"].values()))
        self.assertEqual(g["memory_at_export"]["process_pss_kib"]["quantile_of_single_export_reads"],{"p50":10200,"p95":10900})
    def test_group_suppression_thermal_unscoped_and_exit_separate(self):
        rs=[perf(100,thermal=0)]*3+[perf(100,thermal=1)]*3+[perf(100,device=False)]*3+[perf(100,window=False,device=False)]*3
        rs+= [perf(100,w=1111),perf(200,w=2222),exit_report("java_crash"),exit_report("native_crash"),exit_report("anr"),exit_report("unknown_no_match")]
        with tempfile.TemporaryDirectory() as tmp:
            p=files(Path(tmp),rs);out=t.aggregate(p);s=json.dumps(out)
        a=out["performance"];self.assertEqual(a["submitted_report_count"],14);self.assertEqual(a["groups_suppressed_for_small_count"],2);self.assertEqual(len(a["groups"]),4)
        self.assertNotIn("1111",s);self.assertNotIn("2222",s)
        self.assertEqual({g["thermal_status_group"] for g in a["groups"]},{"none_at_export","nonzero_at_export","unknown_at_export"})
        unscoped=[g for g in a["groups"] if g["renderer_path"] is None][0]
        self.assertIsNone(unscoped["surface_width_px"]);self.assertIsNone(unscoped["callback_request_target_hz"])
        e=out["previous_exit"];self.assertEqual(e["submitted_report_count"],4);self.assertEqual(e["matched_android_exit_info_report_count"],3);self.assertEqual(e["marker_only_report_count"],1)
        self.assertEqual(e["classification_counts"]["java_crash"],1);self.assertEqual(e["classification_counts"]["anr"],1)
        self.assertNotIn("app_version",e);self.assertNotIn("rate",e)
        for raw in (PRIVATE_TEXT,PRIVATE_MODEL,PRIVATE_MFR,"private-path-","serial1234","/data/private/identity_72"):
            self.assertNotIn(raw,s)
    def test_group_distinctions(self):
        rs=[perf(100)]*3+[perf(100,path="packed_experimental")]*3+[perf(100,target=30)]*3+[
            perf(100,version="0.12.0",storage="typed_vxs2",path="typed_baseline",target=0)]*3
        with tempfile.TemporaryDirectory() as tmp:out=t.aggregate(files(Path(tmp),rs))
        self.assertEqual(len(out["performance"]["groups"]),4)
        for g in out["performance"]["groups"]:self.assertEqual(g["submitted_report_count"],3)
    def test_generic_all_or_nothing_reject(self):
        with tempfile.TemporaryDirectory() as tmp:
            d=Path(tmp);p=files(d,[perf(),perf(),perf()]);bad=d/"SENSITIVE-invalid-secret-path.json";bad.write_text('{"feedback":"secret","kind":"invalid"}')
            run=subprocess.run([sys.executable,str(Path(t.__file__)),*(str(x) for x in p),str(bad)],capture_output=True,text=True)
            self.assertNotEqual(run.returncode,0);self.assertEqual(run.stderr,"")
            out=json.loads(run.stdout);self.assertEqual(set(out),{"schema_version","status","reason"});self.assertEqual(out["status"],"rejected")
            self.assertNotIn("secret",run.stdout);self.assertNotIn("path",run.stdout)

if __name__=="__main__":unittest.main()
