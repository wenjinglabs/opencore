#!/usr/bin/env python3
"""Test-only offline validation of six freshly emitted host corpus reports."""
import copy
import hashlib
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / 'triage'))
from streaming_plan_replay import parse, strict_json, Invalid

version, plan_dir, report_dir = sys.argv[1:]
plans = Path(plan_dir)
reports = Path(report_dir)
assert version in ('0.18.0','0.19.0','0.20.0','0.21.0','0.22.0','0.23.0','0.24.0')
paths = sorted(plans.glob('*.json'))
assert len(paths) == 3 and len(list(reports.glob('*.json'))) == 6
n = 0
for path in paths:
    raw = path.read_bytes()
    doc = json.loads(raw)
    digest = hashlib.sha256(raw).hexdigest()
    assert doc['app_version'] == version
    expected = [(x['action'], x['ticks'], x.get('expect','none')) for x in doc['steps']]
    moves = sum(a in ('shift','teleport') for a,_,_ in expected)
    ticks = sum(t for _,t,_ in expected)
    if version == '0.21.0':
        prior = (plans.parent/'plans-020'/path.name).read_bytes()
        assert prior.count(b'"app_version": "0.20.0"')==1
        assert raw == prior.replace(b'"app_version": "0.20.0"',b'"app_version": "0.21.0"',1)
    if version == '0.22.0':
        prior = (plans.parent/'plans-021'/path.name).read_bytes()
        assert prior.count(b'"app_version": "0.21.0"')==1
        assert raw == prior.replace(b'"app_version": "0.21.0"',b'"app_version": "0.22.0"',1)
    if version == '0.23.0':
        prior = (plans.parent/'plans-022'/path.name).read_bytes()
        assert prior.count(b'"app_version": "0.22.0"')==1
        assert raw == prior.replace(b'"app_version": "0.22.0"',b'"app_version": "0.23.0"',1)
    if version == '0.24.0':
        prior = (plans.parent/'plans-023'/path.name).read_bytes()
        assert prior.count(b'"app_version": "0.23.0"')==1
        assert raw == prior.replace(b'"app_version": "0.23.0"',b'"app_version": "0.24.0"',1)
    for arm in ('a','b'):
        row = strict_json((reports/(arm+'-'+path.name)).read_bytes())
        entry = parse(row)
        assert entry.valid and entry.key==(version,doc['native_variant'],doc['native_contract'],digest,0,ticks,len(expected),moves)
        assert entry.frames==ticks and entry.verified==len(expected)
        assert [s.signature for s in entry.steps]==expected
        future=copy.deepcopy(row);future['app_version']='0.25.0'
        try:
            parse(future)
        except Invalid:
            pass
        else:
            raise AssertionError('future report improperly accepted')
        n += 1
assert n == 6
print('PASS 6 actual host replay reports: strict local schema, authored exact digest, action/count proof, 0.25 refused; no phone or network')
