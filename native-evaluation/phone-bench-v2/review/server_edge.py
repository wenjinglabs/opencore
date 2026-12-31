"""Synthetic loopback receiver edge checks; never a handset report or real token."""
import copy, http.client, json, os, pathlib, sys, tempfile, threading, uuid
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parents[1]/'server'))
import receiver
from test_receiver import fixture # known contract, synthetic values only
count=0
with tempfile.TemporaryDirectory() as directory:
    d=pathlib.Path(directory)/'private'
    token=uuid.uuid4().hex
    server=receiver.LocalServer(0,d,token,limit=4)
    t=threading.Thread(target=lambda:server.serve_forever(poll_interval=.02),daemon=True);t.start()
    def req(env,extra=(),body=None):
        payload=json.dumps(env).encode() if body is None else body
        c=http.client.HTTPConnection(*server.server_address,timeout=3)
        try:
            c.putrequest('POST','/v1/reports')
            for k,v in [('Authorization','Bearer '+token),('Idempotency-Key',env['report_id']),('Content-Type','application/json'),('Content-Length',str(len(payload))),*extra]:
                c.putheader(k,v)
            c.endheaders(payload)
            r=c.getresponse();b=r.read();return r.status,b
        finally:c.close()
    try:
        e=fixture()
        for k,v in [('Authorization','Bearer '+token),('Content-Length','1'),('Idempotency-Key',e['report_id']),('Transfer-Encoding','identity'),('Content-Encoding','identity')]:
            code,_=req(e,[(k,v)]); assert code in {400,401},(k,code);count+=1
        for mutate in [
            lambda o:o['report']['device'].update(model='fake\r\nsecret'),
            lambda o:o['report']['device'].update(manufacturer='x'*129),
            lambda o:o['report']['device'].update(abis=[]),
            lambda o:o['report']['device'].update(api_level=True),
            lambda o:o['report'].update(config_version=2**63),
            lambda o:o['report'].update(operation_multiplier=-1),
            lambda o:o['report']['benchmark']['results'][0]['samples'][0].update(c_ns=2**64),
            lambda o:o['report']['benchmark']['results'][0]['samples'][0].update(c_ns=1.0),
            lambda o:o['report']['benchmark']['results'][0].update(output_digest_hex='z'*16),
            lambda o:o['report']['benchmark']['results'][0].update(extra='not-whitelisted'),
            lambda o:o['report']['benchmark']['results'][0]['samples'][0].update(extra='not-whitelisted'),
            lambda o:o.update(extra='not-whitelisted'),
        ]:
            x=copy.deepcopy(e);mutate(x);assert req(x)[0]==400;count+=1
        nested_dup=json.dumps(e).replace('"case_mask": 257','"case_mask": 257,"case_mask": 257',1).encode()
        assert req(e,body=nested_dup)[0]==400;count+=1
        bad_utf=json.dumps(e).encode().replace(b'synthetic',b'\xff');assert req(e,body=bad_utf)[0]==400;count+=1
        assert not list(d.iterdir())
        # Allow idempotent retries only for complete valid canonical data; no conflict overwrite.
        assert req(e)[0]==201;count+=1
        fname=d/(e['report_id']+'.json')
        data=fname.read_bytes();assert token.encode() not in data;count+=1
        bad=copy.deepcopy(e);bad['report']['device']['manufacturer']='other'
        assert req(bad)[0]==409 and data==fname.read_bytes();count+=1
        assert req(e)[0]==200;count+=1
        assert len(list(d.glob('*.json')))==1
    finally:
        server.shutdown();server.server_close();t.join()
print('independent synthetic loopback assertions',count)
