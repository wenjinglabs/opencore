#!/usr/bin/env python3
"""Independent synthetic registry enumeration, actual Rust CLI, hostile reply."""
import copy
from itertools import product
from pathlib import Path
import subprocess
import sys
import unittest
from unittest.mock import patch
from adapter import validate, Invalid
from typed_adapter import execute, canonical
BINARY=Path(sys.argv[1]) if __name__=="__main__" and len(sys.argv)>1 else None
def synthetic():
    def s(name, **props):return {"id":"minecraft:"+name,"properties":props}
    p=[s(n) for n in ["air","cave_air","void_air","stone","dirt","sand","emerald_block"]]
    p.extend(s("grass_block",snowy=v) for v in ["false","true"])
    p.extend(s("oak_log",axis=a) for a in ["x","y","z"])
    p.extend(s("oak_leaves",persistent=v,waterlogged=w,distance=str(d))
             for d,v,w in product(range(1,8),["false","true"],["false","true"]))
    p.extend(s("lever",powered=v,facing=f,face=a)
             for a,f,v in product(["floor","wall","ceiling"],["north","east","south","west"],["false","true"]))
    p.extend(s("snow",layers=str(d)) for d in range(1,9))
    assert len(p)==72 and len({canonical(x) for x in p})==72
    return {"schema_version":1,"origin":[-32,96,16],"dimensions":[16,16,16],
            "order":"x-fastest,z-next,y-last","palette":p,"states":[(i*17+i//72)%72 for i in range(4096)],
            "properties_preserved":True}
class Tests(unittest.TestCase):
    @unittest.skipUnless(BINARY is not None,"compiled Rust binary supplied on CLI")
    def test_exhaustive_full_native(self):
        r=execute(validate(synthetic()),BINARY);self.assertEqual(r["status"],"pass")
        self.assertEqual(r["distinct_states"],72);self.assertEqual(r["section_cells_verified"],4096)
        self.assertEqual(r["save_roundtrip_bytes"],4120);self.assertTrue(r["original_properties_exact"])
    @unittest.skipUnless(BINARY is not None,"compiled Rust binary supplied on CLI")
    def test_fail_closed_missing_extra_unknown_no_substitution(self):
        s=synthetic();s["palette"][0]["id"]="example:unregistered"
        s["palette"][7]["properties"]={}
        s["palette"][9]["properties"]={"axis":"x","other":"false"}
        s["palette"][64]["properties"]={"layers":"01"}
        r=execute(validate(s),BINARY);self.assertEqual(r["status"],"rejected")
        expected=sum(1 for i in s["states"] if i in (0,7,9,64))
        self.assertEqual(r["cells_rejected"],expected);self.assertEqual(set(r["rejection_reasons"]),{"unknown_id","property_keys","property_value"})
        self.assertIn("example:unregistered",r["unsupported_ids"]);self.assertNotIn("save_roundtrip_bytes",r)
    def test_python_independent_echo_check(self):
        import json
        s=synthetic();meta={"status":"pass","scope":"typed_storage_only","registry_version":1,"registry_states":72,
              "section_cells_verified":4096,"state_bytes":4096,"save_roundtrip_bytes":4120,"distinct_states":72}
        lines=[json.dumps(meta),"MCSR1\t-32\t96\t16"]+[canonical(s["palette"][i]) for i in s["states"]]
        lines[2]="minecraft:cave_air" if lines[2]!="minecraft:cave_air" else "minecraft:air"
        with patch("typed_adapter.subprocess.run",return_value=subprocess.CompletedProcess(["fake"],0,"\n".join(lines)+"\n","")):
            with self.assertRaises(Invalid):execute(validate(s),Path(sys.executable))
    def test_preflight_before_canonical_join(self):
        s=synthetic()
        # Valid source JSON fields individually; repetition expands to >2MiB.
        s["palette"]=[{"id":"minecraft:stone","properties":{f"k{i:02}":"v"*128 for i in range(64)}}]
        s["states"]=[0]*4096
        with patch("typed_adapter.canonical") as canon, patch("typed_adapter.subprocess.run") as run:
            with self.assertRaisesRegex(Invalid,"expanded protocol limit"):execute(validate(s),Path(sys.executable))
            canon.assert_not_called();run.assert_not_called()
    def test_reject_native_numeric_type_and_duplicate_keys(self):
        import json
        s=synthetic();meta={"status":"pass","scope":"typed_storage_only","registry_version":1,"registry_states":72,
              "section_cells_verified":4096,"state_bytes":4096,"save_roundtrip_bytes":4120,"distinct_states":72}
        tail=["MCSR1\t-32\t96\t16"]+[canonical(s["palette"][i]) for i in s["states"]]
        malformed=[]
        for key,value in [("registry_version",True),("registry_states",72.0),("section_cells_verified",4096.0),("state_bytes",4096.0),("distinct_states",72.0)]:
            changed=dict(meta);changed[key]=value;malformed.append(json.dumps(changed))
        malformed.append(json.dumps(meta)[:-1]+',"registry_version":1}')
        malformed.append(json.dumps(meta).replace('"state_bytes": 4096','"state_bytes": NaN'))
        for line in malformed:
            with patch("typed_adapter.subprocess.run",return_value=subprocess.CompletedProcess(["fake"],0,"\n".join([line]+tail)+"\n","")):
                with self.assertRaises((Invalid,ValueError)):execute(validate(s),Path(sys.executable))
        for line in ['{"status":"unsupported","cells_rejected":true}','{"status":"unsupported","cells_rejected":1.0}',
                     '{"status":"unsupported","cells_rejected":1,"cells_rejected":1}']:
            with patch("typed_adapter.subprocess.run",return_value=subprocess.CompletedProcess(["fake"],2,line+"\n0\tunknown_id\n","")):
                with self.assertRaises((Invalid,ValueError)):execute(validate(s),Path(sys.executable))
    @unittest.skipUnless(BINARY is not None,"compiled Rust binary supplied on CLI")
    def test_unused_unknown_palette_not_used(self):
        s=synthetic();s["palette"].append({"id":"example:unused","properties":{}})
        self.assertEqual(execute(validate(s),BINARY)["status"],"pass")
if __name__=="__main__":unittest.main(argv=[sys.argv[0]])
