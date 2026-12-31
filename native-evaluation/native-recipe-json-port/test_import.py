import copy,json,os,pathlib,subprocess,tempfile,unittest
from import_recipe import convert,read_json,Refused
HERE=pathlib.Path(__file__).resolve().parent
def fixture(name):return json.loads((HERE/"fixtures"/name).read_text())
MAP=fixture("map.json");S=fixture("bridge_shaped.json");B=fixture("bridge_shapeless.json")
ROWS=[("bridge_demo:shaped",S),("bridge_demo:shapeless",B)]
class Pure(unittest.TestCase):
    def test_exact_determinism(self):
        canonical=convert(MAP,ROWS)
        self.assertEqual(canonical,(HERE/"results/candidate.nrecipe").read_text())
        self.assertEqual(canonical,convert(dict(reversed(list(MAP.items()))),list(reversed(ROWS))))
        self.assertEqual(len(canonical.splitlines()),12)
        self.assertIn("bridge_demo:string=2",canonical)
        self.assertEqual(len(convert(dict(MAP,reflect_horizontal=False),ROWS).splitlines()),7)
        self.assertEqual(len(convert(dict(MAP,grids=[3]),ROWS).splitlines()),10)
    def test_hostile_recipe(self):
        changes=[
          ("type","minecraft:smelting"),("type","minecraft:crafting_transmute"),
          ("category","unknown"),("group","bad\n"),("show_notification",1),
          ("result",{"id":"minecraft:flint","components":{}}),
          ("result",{"id":"minecraft:flint","count":True}),("result",{"id":"minecraft:flint","count":65}),
          ("result",{"id":"minecraft:flint","count":0}),("result",{"id":"minecraft:unknown"}),
          ("pattern",["PS","P"]),("pattern",[" PS","  P"]),("pattern",["   "]),("pattern",["PSPF"]),
          ("pattern",["P雪"]),("key",{"P":"minecraft:paper","S":"#minecraft:sticks"}),
          ("key",{"P":"minecraft:paper","S":["minecraft:stick"]}),
          ("key",{"P":"minecraft:paper","S":{"item":"minecraft:stick"}}),
          ("key",{"P":"minecraft:paper"}),("key",{"P":"minecraft:paper","S":"minecraft:stick","X":"minecraft:paper"}),
          ("key",{"P":"minecraft:paper","S":"minecraft:air"}),("unknown",True)]
        for key,value in changes:
            bad=copy.deepcopy(S);bad[key]=value
            with self.subTest(key=key,value=value),self.assertRaises(Refused):
                convert(MAP,[("bridge_demo:shaped",bad)])
        for v in ([],["minecraft:paper"]*10,["minecraft:unknown"],["#minecraft:item"],[["minecraft:paper"]]):
            with self.assertRaises(Refused):convert(MAP,[("bridge_demo:shapeless",dict(B,ingredients=v))])
        with self.assertRaises(Refused):convert(MAP,[("bridge_demo:shaped",S),("bridge_demo:shaped",S)])
        with self.assertRaises(Refused):convert(MAP,[("wrong:shaped",S)])
        with self.assertRaises(Refused):convert(MAP,[("bridge_demo:shaped",S),("bridge_demo:shaped/__port_v1_00",B)])
    def test_hostile_map_and_file(self):
        hostile=[dict(MAP,schema_version=True),dict(MAP,owner="minecraft"),dict(MAP,pack_fingerprint="bad"),
            dict(MAP,grids=[2,2]),dict(MAP,grids=[4]),dict(MAP,reflect_horizontal=1),
            dict(MAP,semantic_scope="anything"),dict(MAP,metadata_policy="preserve"),
            dict(MAP,item_map=dict(MAP["item_map"],**{"minecraft:stick":"bridge_demo:paper"})),
            dict(MAP,item_map=dict(MAP["item_map"],**{"minecraft:flint":"foreign:flint"}))]
        for m in hostile:
            with self.assertRaises(Refused):convert(m,ROWS)
        with tempfile.TemporaryDirectory() as tmp:
            p=pathlib.Path(tmp)/"input"
            for data in (b'{"x":1,"x":2}',b'{"a":{"x":1,"x":2}}',b'{"x":1.0}',b'{"x":NaN}',b'\xff',b'{'*17000):
                p.write_bytes(data)
                with self.assertRaises(Refused):read_json(p,16384)
            p.unlink();os.mkfifo(p)
            with self.assertRaises(Refused):read_json(p,16384)
            p.unlink();p.symlink_to(HERE/"fixtures/map.json")
            with self.assertRaises(OSError):read_json(p,16384)
@unittest.skipUnless(os.environ.get("NATIVE_RECIPE_VALIDATOR"),"exact local Rust validator")
class NativeAuthority(unittest.TestCase):
    def test_native_authority(self):
        exe=os.environ["NATIVE_RECIPE_VALIDATOR"];doc=convert(MAP,ROWS)
        pack=HERE/"fixtures/pack.nmod"
        def run(mode,data,success):
            with tempfile.TemporaryDirectory() as tmp:
                f=pathlib.Path(tmp)/"candidate";f.write_text(data)
                r=subprocess.run([exe,mode,str(pack),str(f)],capture_output=True,text=True,timeout=30)
                self.assertEqual(r.returncode==0,success,r.stdout+r.stderr)
                return r.stdout
        self.assertIn("19764 independent grid queries",run("fixture",doc,True))
        first=doc.splitlines()[1]
        variants=[doc.replace(MAP["pack_fingerprint"],"0"*64,1),
            doc.replace("bridge_demo:paper","bridge_demo:unknown",1),
            doc+first+"\n",
            doc+first.replace("bridge_demo:shaped/__port_v1_00","bridge_demo:other",1)+"\n",
            doc+"recipe\tbridge_demo:bag_conflict\tshapeless\tbridge_demo:redstone\t1\tbridge_demo:paper=2\tbridge_demo:stick=1\n",
            doc+"recipe\tbridge_demo:self_cycle\tshapeless\tbridge_demo:flint\t1\tbridge_demo:flint=1\n"]
        for bad in variants:run("verify",bad,False)
        with tempfile.TemporaryDirectory() as tmp:
            root=pathlib.Path(tmp);link=root/"link";link.symlink_to(pack);fifo=root/"fifo";os.mkfifo(fifo)
            huge=root/"huge";huge.write_bytes(b"x"*65537)
            for bad in (link,fifo,huge,root):
                r=subprocess.run([exe,"fingerprint",str(bad)],capture_output=True,timeout=5)
                self.assertNotEqual(r.returncode,0)
if __name__=="__main__":unittest.main()
