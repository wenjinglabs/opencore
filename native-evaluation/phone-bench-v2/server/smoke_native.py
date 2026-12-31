#!/usr/bin/env python3
"""Optional: run this build's host benchmark through a localhost receiver with synthetic device metadata."""
import http.client
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import uuid
from receiver import LocalServer
from test_receiver import fixture


def main(binary):
    token = uuid.uuid4().hex
    with tempfile.TemporaryDirectory() as directory, LocalServer(0, directory, token) as srv:
        thread = threading.Thread(target=lambda:srv.serve_forever(.03),daemon=True)
        thread.start()
        try:
            for profile, mask, multiplier in [(0,65,2),(1,511,1)]:
                benchmark = json.loads(subprocess.check_output([str(Path(binary).resolve()),str(profile),str(mask),str(multiplier)],timeout=50))
                e=fixture(profile=benchmark['profile'])
                e['report'].update(benchmark=benchmark,case_mask=mask,operation_multiplier=multiplier,config_version=1)
                data=json.dumps(e).encode()
                headers={'Authorization':'Bearer '+token,'Idempotency-Key':e['report_id'],'Content-Type':'application/json'}
                for expected in [201,200]:
                    con=http.client.HTTPConnection(*srv.server_address,timeout=5)
                    try:
                        con.request('POST','/v1/reports',body=data,headers=headers)
                        response=con.getresponse();ack=json.loads(response.read())
                        assert (response.status,ack['report_id'],ack['status']) == (expected,e['report_id'],'stored' if expected==201 else 'duplicate')
                    finally:con.close()
                print(f'{benchmark["profile"]} mask={mask} multiplier={multiplier}: native output accepted, duplicate ACK stable')
        finally:
            srv.shutdown()
            thread.join()


if __name__ == '__main__':
    if len(sys.argv)!=2: raise SystemExit('usage: python3 smoke_native.py /path/to/host/phone-bench-host')
    main(sys.argv[1])
