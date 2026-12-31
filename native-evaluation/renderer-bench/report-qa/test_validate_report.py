#!/usr/bin/env python3
"""All fixtures are exact historical host data or synthetic in-memory shape tests, never handset evidence."""
import copy
import csv
import io
import json
import pathlib
import subprocess
import sys
import tempfile
import unittest

import validate_report as q

def padding(profile="quick"):
    b=json.loads((q.REF/"host-padding-quick.json").read_text())
    if profile=="full":
        # Deliberately synthetic shape-only fixture. No actual speed estimate.
        b["profile"]="full";b["elapsed_wall_ms"]*=12
        for r in b["results"]:
            r["section_fills"]=1024;r["samples"]=r["samples"]*2
    return b

def sides(profile="quick",cycles=None):
    if cycles is None: cycles=16 if profile=="quick" else 256
    n=42 if cycles in (16,32) else 168
    return dict(schema_version=1,status="ok",kind="standalone_sides_cpu",target_arch="x86_64",target_os="linux",profile=profile,
        clock="thread_cpu_ns",upstream=q.SIDES_UPSTREAM,harness_sha256=q.SIDES_HARNESS,elapsed_wall_ms=100000,oracle=q.EXPECTED_ORACLE.copy(),csv=q.REFS[(n,cycles*2000)].read_text())

def host(b):
    return dict(report_schema_version=1,app_version="0.1.0",report_valid=True,interrupted_foreground=False,
        suite="padding" if "results" in b else "sides",profile=b["profile"],device={"manufacturer":"Synthetic validation fixture","model":"Not a physical phone","abis":["x86_64"],"android_release":"host-fixture","api_level":35},
        thermal_status_start=None,thermal_status_end=None,benchmark=b,elapsed_wall_ms=max(b.get("elapsed_wall_ms",1),100000))
def synthetic_shape_only(b):
    # Valid Android-format shape, explicitly synthetic; no persisted or printed device evidence.
    r=host(b);r["device"]["abis"]=["arm64-v8a","armeabi-v7a"];r["benchmark"].update(target_arch="aarch64",target_os="android")
    r["thermal_status_start"]=r["thermal_status_end"]=0
    return r

def edit_csv(s, fn):
    rows=list(csv.DictReader(io.StringIO(s)))
    header=list(rows[0]);fn(rows); out=io.StringIO(newline="");w=csv.DictWriter(out,fieldnames=header,lineterminator="\n")
    w.writeheader();w.writerows(rows);return out.getvalue()

class ReportContract(unittest.TestCase):
    def test_all_pinned_legacy_references(self):
        for key,path in q.REFS.items():
            with self.subTest(key=key):
                out=q.legacy_csv(path)
                self.assertEqual(out["rows"],key[0]);self.assertEqual(out["queries_per_group"],key[1])
                self.assertFalse(out["eligible_for_normal_device_comparison"])
    def test_host_padding_and_sides_complete_profiles(self):
        for suite in (padding,sides):
            for p in ("quick","full"):
                with self.subTest(suite=suite.__name__,profile=p):
                    b=suite(p);r=host(b)
                    with self.assertRaises(ValueError):q.validate(r)
                    out=q.validate(r,host=True)
                    self.assertEqual(out["status"],"validated");self.assertEqual(out["provenance"],"host fixture (not phone)")
                    self.assertFalse(out["eligible_for_normal_device_comparison"])
                    # Host nested target marks must not be accepted as phone data based solely on Android ABI field.
                    r["device"]["abis"]=["arm64-v8a"]
                    with self.assertRaises(ValueError):q.validate(r)
    def test_legacy32_is_not_shipped_apk_quick(self):
        with self.assertRaises(ValueError):q.validate(host(sides(cycles=32)),host=True)
    def test_thermal_policy_for_synthetic_device_shapes(self):
        for suite in (padding,sides):
            r=synthetic_shape_only(suite())
            out=q.validate(r)
            self.assertEqual(out["provenance"],"device self-reported (not attested)")
            self.assertTrue(out["eligible_for_normal_device_comparison"])
            # Device markers can be forged; shape checking never attests hardware or truthfulness.
            for start,end in [(None,None),(0,1),(2,0),(6,6),(None,0)]:
                with self.subTest(suite=suite.__name__,thermal=(start,end)):
                    r["thermal_status_start"]=start;r["thermal_status_end"]=end
                    out=q.validate(r);self.assertFalse(out["eligible_for_normal_device_comparison"]);self.assertNotIn("summary",out)
                    self.assertIn("summary",q.validate(r,allow_non_cool=True))
            for invalid in [-1,7,True,"0",1.0]:
                r["thermal_status_end"]=invalid
                with self.assertRaises(ValueError):q.validate(r)
    def test_invalid_outer_fields(self):
        changes=[
            ("bad-schema",lambda r:r.update(report_schema_version=2)),
            ("schema-bool",lambda r:r.update(report_schema_version=True)),
            ("stale-version",lambda r:r.update(app_version="0.2.0")),
            ("suite",lambda r:r.update(suite="other")),
            ("suite-conflict",lambda r:r.update(suite="padding")),
            ("profile",lambda r:r.update(profile="full")),
            ("interrupted",lambda r:r.update(interrupted_foreground=True)),
            ("incomplete",lambda r:r.update(report_valid=False)),
            ("truthy-number",lambda r:r.update(report_valid=1)),
            ("missing-wall",lambda r:r.pop("elapsed_wall_ms")),
            ("cpu-wall-impossible",lambda r:r.update(elapsed_wall_ms=1)),
            ("unwanted-private-device-data",lambda r:r["device"].update(email="synthetic")),
            ("old-android",lambda r:r["device"].update(api_level=28)),
            ("device-control-char",lambda r:r["device"].update(model="fixture\x00")),
            ("non-array-abis",lambda r:r["device"].update(abis="x86_64")),
            ("duplicate-abis",lambda r:r["device"].update(abis=["x86_64","x86_64"])),
            ("wrong-abi",lambda r:r["device"].update(abis=["armeabi-v7a"])),
            ("unknown-key",lambda r:r.update(extra="synthetic")),
        ]
        for name,fn in changes:
            with self.subTest(name=name):
                r=host(sides());fn(r)
                with self.assertRaises(ValueError):q.validate(r,host=True)
    def test_invalid_padding_native_payload(self):
        changes=[
            ("upstream",lambda b:b.update(upstream="0"*40)),
            ("target",lambda b:b.update(target_os="android")),
            ("oracle",lambda b:b.update(oracle_cases=7679)),
            ("digest",lambda b:b["results"][0].update(output_digest_hex="0"*16)),
            ("result-id",lambda b:b["results"][0].update(id="not-pinned")),
            ("duplicate-id",lambda b:b["results"][1].update(id=b["results"][0]["id"])),
            ("missing-case",lambda b:b["results"].pop()),
            ("sample-order",lambda b:b["results"][0]["samples"][0].update(order="BA")),
            ("samples",lambda b:b["results"][0]["samples"].pop()),
            ("section-fills",lambda b:b["results"][0].update(section_fills=193)),
            ("clock",lambda b:b.update(clock="wall")),
            ("negative",lambda b:b["results"][0]["samples"][0].update(a_ns=-1)),
            ("bool",lambda b:b["results"][0]["samples"][0].update(b_ns=True)),
            ("u64-overflow",lambda b:b["results"][0]["samples"][0].update(a_ns=1<<64)),
            ("native-wall",lambda b:b.update(elapsed_wall_ms=1)),
            ("outer-wall",lambda b:b.update(elapsed_wall_ms=100001*10)),
        ]
        for name,fn in changes:
            with self.subTest(name=name):
                b=padding();fn(b);r=host(padding());r["benchmark"]=b
                with self.assertRaises(ValueError):q.validate(r,host=True)
    def test_invalid_sides_payload_and_rows(self):
        for name,fn in [
            ("wrong-mask",lambda b:b["oracle"].update(mask_triples=1)),
            ("wrong-clock",lambda b:b.update(clock="elapsed_ns")),
            ("wrong-source",lambda b:b.update(upstream="0"*40)),
            ("wrong-harness",lambda b:b.update(harness_sha256="0"*64)),
            ("native-wall",lambda b:b.update(elapsed_wall_ms=1)),
            ("wrong-os",lambda b:b.update(target_os="android")),
            ("extra-oracle-key",lambda b:b["oracle"].update(extra=1)),
            ("missing-fixtures",lambda b:b.update(csv="")),
            ("length-cap",lambda b:b.update(csv="x"*131073)),
            ("CSV-header",lambda b:b.update(csv=b["csv"].replace("case,round","case,case",1))),
            ("duplicate",lambda b:b.update(csv=edit_csv(b["csv"],lambda rows:rows.append(rows[0])))),
            ("missing",lambda b:b.update(csv=edit_csv(b["csv"],lambda rows:rows.pop()))),
            ("reordered",lambda b:b.update(csv=edit_csv(b["csv"],lambda rows: rows.reverse()))),
            ("CRLF",lambda b:b.update(csv=b["csv"].replace("\n","\r\n"))),
        ]:
            with self.subTest(name=name):
                b=sides();fn(b)
                with self.assertRaises(ValueError):q.validate(host(b),host=True)
        for field,val in [
            ("order","AAA"),("order","ABC"),("case","extra-case"),("queries","64000"),("round","24"),
            ("a_thread_ns","0"),("a_thread_ns",str(1<<64)),("a_thread_ns","1.2"),("a_thread_ns","-1"),
            ("callbacks_per_cycle","0"),("fixture_checksum","0"*16),("trace_checksum","0"*16),
        ]:
            with self.subTest(field=field,value=val):
                b=sides();b["csv"]=edit_csv(b["csv"],lambda rows:rows[0].update({field:val}))
                with self.assertRaises(ValueError):q.validate(host(b),host=True)
    def test_fail_closed_cli_per_input_and_mixed(self):
        script=q.HERE/"validate_report.py"
        with tempfile.TemporaryDirectory() as tmp:
            d=pathlib.Path(tmp);good=d/"host.json";bad=d/"bad.json"
            good.write_text(json.dumps(host(padding())))
            raw=good.read_text()
            malformed=['{"report_schema_version":1,"report_schema_version":1}',raw.replace('"report_schema_version": 1','"report_schema_version": NaN'),raw[:-1],'"'+"x"*(q.LIMIT+1)+'"']
            for optimized in ([],["-O"]):
                def run(args):
                    return subprocess.run([sys.executable,*optimized,str(script),*map(str,args)],capture_output=True,text=True,timeout=15)
                self.assertEqual(run(["--host",good]).returncode,0)
                r=run([good]);self.assertNotEqual(r.returncode,0);self.assertEqual(r.stdout,"")
                for text in malformed:
                    bad.write_text(text);r=run(["--host",good,bad]);self.assertNotEqual(r.returncode,0);self.assertEqual(r.stdout,"")
                bad.write_bytes(b'\xff');r=run([bad]);self.assertNotEqual(r.returncode,0);self.assertEqual(r.stdout,"")

if __name__=="__main__":unittest.main(verbosity=2)
