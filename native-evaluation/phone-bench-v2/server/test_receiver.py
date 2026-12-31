"""Independent protocol tests. Only generated fixtures and loopback TCP, never a real device report."""
import copy
from concurrent.futures import ThreadPoolExecutor
import http.client
import json
import os
from pathlib import Path
import tempfile
import threading
import unittest
import uuid
from receiver import LocalServer, MAX

# Ephemeral test credential; not a deployment secret.
def fixture(key=None, profile='quick'):
    rows = []
    orders = ('ABC','ACB','BAC','BCA','CAB','CBA')
    for idx, name in ((0, 'topk_shuffled'), (8, 'topk_wide_descending')):
        rows.append(dict(id=name, oracle_ok=True, output_digest_hex='0'*16,
                         input_size=8192, operations=12 if profile=='quick' else 24, room=64, key_size_bytes=48 if idx==8 else 24,
                         a_scratch_capacity_bytes=8192, b_scratch_capacity_bytes=64, c_scratch_capacity_bytes=64,
                         samples=[dict(order=s,a_ns=2,b_ns=3,c_ns=1) for s in orders*(1 if profile=='quick' else 2)]))
    bench=dict(schema_version=2,status='ok',profile=profile,clock='thread_cpu_ns',upstream='0'*40,old_candidate='1'*40,
               adaptive_candidate='fixture',results=rows, case_mask=257, operation_multiplier=1)
    report=dict(report_schema_version=2,app_version='0.3.0',report_valid=True,interrupted_foreground=False,profile=profile,
                device=dict(manufacturer='synthetic',model='test',abis=['arm64-v8a'],android_release='12',api_level=31),
                thermal_status_start=None,thermal_status_end=0,elapsed_wall_ms=1, benchmark=bench, config_version=0,case_mask=257,operation_multiplier=1)
    return dict(schema_version=1,report_id=key or str(uuid.uuid4()),report=report)

class Protocol(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory()
        self.d=Path(self.tmp.name)/'out'
        self.token=uuid.uuid4().hex
        self.s=LocalServer(0,self.d,self.token,limit=2)
        self.t=threading.Thread(target=lambda:self.s.serve_forever(poll_interval=.03),daemon=True);self.t.start()
    def tearDown(self):
        self.s.shutdown();self.s.server_close();self.t.join();self.tmp.cleanup()
    def req(self,e,headers=None,path='/v1/reports',body=None,method='POST'):
        b=json.dumps(e).encode() if body is None else body
        h={'Authorization':'Bearer '+self.token,'Idempotency-Key':e['report_id'],'Content-Type':'application/json'}
        h.update(headers or {})
        c=http.client.HTTPConnection(*self.s.server_address,timeout=3)
        try:
            c.request(method,path,b,headers=h);r=c.getresponse()
            return r.status,json.loads(r.read())
        finally:c.close()
    def test_success_ack_and_private_at_rest(self):
        e=fixture(profile='full'); self.assertEqual(self.req(e),(201,dict(status='stored',report_id=e['report_id'])))
        f=self.d/(e['report_id']+'.json')
        self.assertEqual(json.loads(f.read_text()),e);self.assertEqual(f.stat().st_mode&0o777,0o600)
        self.assertEqual(self.d.stat().st_mode&0o777,0o700)
        self.assertNotIn(self.token,f.read_text());self.assertNotIn('Authorization',f.read_text())
    def test_idempotent_even_new_key_order(self):
        e=fixture();self.assertEqual(self.req(e)[0],201)
        self.assertEqual(self.req(e,body=json.dumps(e,sort_keys=True).encode()),(200,dict(status='duplicate',report_id=e['report_id'])))
        other=copy.deepcopy(e);other['report']['elapsed_wall_ms']+=1
        self.assertEqual(self.req(other)[0],409);self.assertEqual(len(list(self.d.glob('*.json'))),1)
    def test_concurrent_retransmission(self):
        e=fixture()
        with ThreadPoolExecutor(max_workers=5) as pool: codes=sorted(pool.map(lambda _:self.req(e)[0],range(5)))
        self.assertEqual(codes,[200,200,200,200,201]);self.assertEqual(len(list(self.d.glob('*.json'))),1)
    def test_no_auth_redirect_reads_or_other_paths(self):
        e=fixture()
        for h in ('', 'Basic xx','Bearer wrong'): self.assertEqual(self.req(e,{'Authorization':h})[0],401)
        self.assertEqual(self.req(e,path='/v1/reports?x=1')[0],404)
        self.assertNotEqual(self.req(e,method='GET')[0],200)
        self.assertEqual(list(self.d.iterdir()),[])
    def test_id_binding_and_caps(self):
        e=fixture();self.assertEqual(self.req(e,{'Idempotency-Key':str(uuid.uuid4())})[0],400)
        e2=copy.deepcopy(e);e2['report_id']='foo';self.assertEqual(self.req(e2)[0],400)
        self.assertEqual(self.req(e,body=b' '*(MAX+1))[0],413)
        self.assertEqual(self.req(e,{'Content-Type':'text/plain'})[0],415)
        for h in ({'Transfer-Encoding':'chunked'},{'Content-Encoding':'gzip'}):
            self.assertEqual(self.req(e,h)[0],400)
    def test_reject_incomplete_untrusted_fields_types_and_config_mismatch(self):
        tests=[lambda r:r.update(report_valid=False),lambda r:r.update(interrupted_foreground=True),
               lambda r:r.update(api_key='redacted-example'),lambda r:r['device'].update(serial='no'),
               lambda r:r['benchmark'].update(case_mask=3),lambda r:r['benchmark'].update(status='error'),
               lambda r:r['benchmark']['results'][0].update(oracle_ok=1),
               lambda r:r['benchmark']['results'][0]['samples'][0].update(a_ns=True),
               lambda r:r['benchmark']['results'][0]['samples'][0].update(order='BCA'),
               lambda r:r['benchmark']['results'][0].update(id='topk_ascending'),
               lambda r:r['benchmark']['results'][0].update(operations=999),
               lambda r:r.update(device={}),lambda r:r.update(thermal_status_end=float('nan'))]
        for edit in tests:
            e=fixture();edit(e['report']);self.assertEqual(self.req(e)[0],400)
        e=fixture();self.assertEqual(self.req(e,body=b'{"schema_version":1,"schema_version":1}')[0],400)
        self.assertEqual(list(self.d.iterdir()),[])
    def test_data_cap_and_dedup_at_cap(self):
        e=fixture();self.assertEqual(self.req(e)[0],201);self.assertEqual(self.req(fixture())[0],201)
        self.assertEqual(self.req(fixture())[0],507);self.assertEqual(self.req(e)[0],200)
    def test_startup_requires_private_dir_and_token(self):
        with self.assertRaises(ValueError): LocalServer(0,self.d,'')
        os.chmod(self.d,0o755)
        with self.assertRaises(ValueError): LocalServer(0,self.d,self.token)
        self.assertEqual(self.s.server_address[0],'127.0.0.1')

if __name__=='__main__':unittest.main()
