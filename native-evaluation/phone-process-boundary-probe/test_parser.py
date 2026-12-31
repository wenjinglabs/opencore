import copy,json,sys,unittest
from pathlib import Path
from parse_report import parse,MAX_NS,MAX_KIB
FIXTURE=Path(sys.argv[1]) if len(sys.argv)>1 else None
if FIXTURE is not None:sys.argv=sys.argv[:1]
class Report(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if FIXTURE is None:raise RuntimeError("actual synthetic Java fixture path required")
        cls.raw=FIXTURE.read_bytes();cls.report=parse(cls.raw)
    def test_exact_java(self):
        x=self.report
        self.assertEqual((x["elapsed_wall_ns"],x["process_cpu_ms"],x["sample_wall_ns_start"],x["sample_cpu_ms_end"]),(1000000000,400,100000000,3))
        self.assertEqual((x["thermal_status_start"],x["thermal_status_end"]),(0,3))
    def test_unknown(self):
        x=copy.deepcopy(self.report);x["thermal_status_end"]=None;x["memory_end"]["pss_kib"]=None
        self.assertIsNone(parse(json.dumps(x).encode())["memory_end"]["pss_kib"])
    def test_malformed(self):
        for raw in (b"",b"{}",b"[]",b"\xff",b"x"*4097,self.raw.replace(b'"schema_version":1',b'"schema_version":1,"schema_version":1'),self.raw.replace(b'"process_cpu_ms":400',b'"process_cpu_ms":NaN')):
            with self.subTest(raw=raw[:55]),self.assertRaises(ValueError):parse(raw)
    def test_hostile_fields(self):
        for key,value in (("pid",7),("scope","game"),("kind","owned_egl_operation_window"),("schema_version",True),("elapsed_wall_ns",0),("elapsed_wall_ns",MAX_NS+1),("process_cpu_ms",-1),("process_cpu_ms",True),("thermal_status_end",7),("thermal_status_start","0"),("sample_wall_ns_start",-1),("sample_cpu_ms_end",1.0)):
            x=copy.deepcopy(self.report);x[key]=value
            with self.subTest(key=key,value=value),self.assertRaises(ValueError):parse(json.dumps(x).encode())
        for key,value in (("device_model","phone"),("pss_kib",-1),("native_pss_kib",MAX_KIB+1),("private_dirty_kib",False),("native_heap_allocated_bytes",2**60)):
            x=copy.deepcopy(self.report);x["memory_end"][key]=value
            with self.subTest(key=key,value=value),self.assertRaises(ValueError):parse(json.dumps(x).encode())
        x=copy.deepcopy(self.report);del x["memory_start"]["pss_kib"]
        with self.assertRaises(ValueError):parse(json.dumps(x).encode())
if __name__=="__main__":unittest.main()
