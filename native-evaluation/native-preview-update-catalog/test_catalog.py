import io,json,os,pathlib,stat,tempfile,unittest,warnings,zipfile
from catalog import *
def mutate_zip(data,change=None,extra=None):
    out=io.BytesIO()
    with zipfile.ZipFile(io.BytesIO(data)) as a,zipfile.ZipFile(out,"w") as b:
        for info in a.infolist():
            payload=a.read(info)
            if change and info.filename=="manifest.json": payload=change(payload)
            b.writestr(info,payload)
        if extra:
            with warnings.catch_warnings():
                warnings.simplefilter("ignore",UserWarning);b.writestr(*extra)
    return out.getvalue()
def tiny_zip(name,payload):
    b=io.BytesIO()
    with zipfile.ZipFile(b,"w") as z:z.writestr(name,payload)
    return b.getvalue()
class LocalChecks(unittest.TestCase):
    def test_hostile_archives(self):
        for name in ("../escape","/absolute","source/native-evaluation/../../escape","a\\b","not-allowed"):
            with self.assertRaises(Refused): archive(tiny_zip(name,b"x"),True)
        link=zipfile.ZipInfo("source/native-evaluation/link")
        link.external_attr=(stat.S_IFLNK|0o777)<<16
        with self.assertRaises(Refused):archive(tiny_zip(link,b"/tmp/elsewhere"),True)
        with tempfile.TemporaryDirectory() as tmp:
            root=pathlib.Path(tmp);q=root/"real";q.write_bytes(b"x")
            link=root/"symlink";link.symlink_to(q)
            with self.assertRaises(OSError):read_file(link)
            with self.assertRaises(Refused):read_file(root)
            fifo=root/"fifo";os.mkfifo(fifo)
            with self.assertRaises(Refused):read_file(fifo)
        for raw in (b'{"a":1,"a":2}',b'{"a":NaN}',b'{'*9000,b'\xff'):
            with self.assertRaises(Refused):exact_json(raw)
@unittest.skipUnless(os.environ.get("CORE_CATALOG_FIXTURE_DIR"),"real signed artifacts available only in private fixture")
class ActualRelease(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        root=pathlib.Path(os.environ["CORE_CATALOG_FIXTURE_DIR"])
        cls.tools=root/"voxel-tools/sdk/build-extracted/android-15"
        cls.a=read_file(root/"sprint-apk-019/OpenCoreVoxelPreview-0.19.0-arm64.apk")
        cls.b=read_file(root/"sprint-apk-020/OpenCoreVoxelPreview-0.20.0-arm64.apk")
        cls.ca=read_file(root/"sprint-apk-019/OpenCoreNativeCore-0.19.0-arm64.zip")
        cls.cb=read_file(root/"sprint-apk-020/OpenCoreNativeCore-0.20.0-arm64.zip")
        cls.apk_b=apk_info(cls.b,cls.tools)
        cls.pa=pair(cls.a,cls.ca,cls.tools);cls.pb={**cls.apk_b,**core_info(cls.cb,cls.apk_b)}
        cls.expected={k:cls.pb[k] for k,_ in PIN_FIELDS}
        cls.expected_prev={k:cls.pa[k] for k,_ in PIN_FIELDS}
    def test_exact_actual_pair(self):
        d=catalog(self.pa,self.pb,self.expected_prev,self.expected)
        self.assertEqual(d["previous_version_code"],19);self.assertEqual(d["candidate"]["version_code"],20)
        self.assertFalse(d["preview_native_changed"]);self.assertFalse(d["typed_core_changed"])
        self.assertTrue(d["installation_required_for_binary_update"])
        self.assertFalse(d["physical_install_tested"]);self.assertFalse(d["deployment_performed"])
    def test_rollback_and_unverified(self):
        for p,c,ep,ec in ((self.pa,self.pa,self.expected_prev,self.expected_prev),(self.pb,self.pa,self.expected,self.expected_prev)):
            with self.assertRaises(Refused):catalog(p,c,ep,ec)
        for name in self.expected:
            with self.assertRaises(Refused):catalog(self.pa,self.pb,self.expected_prev,{**self.expected,name:"0"*len(self.expected[name])})
            with self.assertRaises(Refused):catalog(self.pa,self.pb,{**self.expected_prev,name:"0"*len(self.expected_prev[name])},self.expected)
        verify_artifact_pins(self.a,self.ca,self.expected_prev);verify_artifact_pins(self.b,self.cb,self.expected)
        with self.assertRaises(Refused):verify_artifact_pins(self.b,self.ca,self.expected)
        with self.assertRaises(Refused):verify_artifact_pins(self.a,self.ca,self.expected)
    def test_wrong_core_or_signature(self):
        with self.assertRaises(Refused):core_info(self.ca,self.apk_b)
        b=bytearray(self.b);b[len(b)//2]^=1
        with self.assertRaises(Refused):apk_info(bytes(b),self.tools)
    def test_core_mutations(self):
        def changed(key,value):
            def f(raw):
                data=json.loads(raw);data[key]=value
                return json.dumps(data).encode()
            return f
        for f in (changed("physical_install_tested",True),changed("abi","x86_64"),
            changed("apk_sha256","0"*64),changed("preview_lib_sha256","0"*64),
            changed("typed_core_lib_sha256","0"*64),changed("source_tree","bad"),changed("extra",1),
            lambda x:b'{"version":"0.20.0",'+x[1:]):
            with self.assertRaises(Refused):core_info(mutate_zip(self.cb,change=f),self.apk_b)
        for extra in (("manifest.json",b"{}"),("source/native-evaluation/../escape",b"x"),
                      ("unapproved.bin",b"x")):
            with self.assertRaises(Refused):core_info(mutate_zip(self.cb,extra=extra),self.apk_b)
if __name__=="__main__":unittest.main()
