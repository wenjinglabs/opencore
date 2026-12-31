#!/usr/bin/env python3
"""Only in-memory synthetic fixtures and local host-native reference bytes. Never upload or use a real handset report."""
import copy,json,pathlib,subprocess,sys,tempfile,unittest,uuid
import triage as t
HERE=pathlib.Path(__file__).resolve().parent
VER=t.v.HERE.parent/'verification'
if not VER.is_dir(): VER=HERE.parent.parent/'renderer-inputs'
def event(kind,payload):return dict(schema_version=1,event_id=str(uuid.uuid4()),kind=kind,app_version=t.VERSION,payload=payload)
def perf(suite='padding',profile='quick',thermal=(0,0)):
    short='pad' if suite=='padding' else 'sides'
    b=json.loads((VER/f'{short}-{profile}.json').read_text())
    # Synthetic wire-format fixture ONLY: not measured Android data. Never emitted externally.
    b.update(target_arch='aarch64',target_os='android')
    return event('performance',dict(suite=suite,profile=profile,thermal_start=thermal[0],thermal_end=thermal[1],benchmark=b))
def feedback(message='synthetic issue'):return event('feedback',dict(category='bug',message=message))
def crash(code='java_uncaught',component='launcher'):return event('crash',dict(component=component,error_code=code,fatal=(code=='java_uncaught')))
class Contract(unittest.TestCase):
    def test_fixture_profiles_and_no_identity(self):
        e=[perf(s,p) for s in ('padding','sides') for p in ('quick','full')]
        e += [feedback('Never expose this synthetic text'),crash(),crash('prior_run_unclean','diagnostics')]
        out=t.triage(e);self.assertEqual(out['accepted_unique_events'],7)
        self.assertEqual(len(out['performance']),38);self.assertEqual(sum(x['raw_paired_groups'] for x in out['performance']),426)
        g=out['builds'][0];self.assertIsNone(g['crash_rate']);self.assertEqual(g['java_uncaught_report_counts'],{'launcher':1});self.assertEqual(g['prior_run_unclean_observation_counts'],{'diagnostics':1})
        text=json.dumps(out)
        self.assertNotIn('Never expose',text)
        for x in e:self.assertNotIn(x['event_id'],text)
    def test_thermal_filtered_not_relabelled(self):
        out=t.triage([perf(thermal=(0,1)),perf(thermal=(None,0)),perf(thermal=(0,0))])
        self.assertEqual(out['accepted_unique_events'],3);self.assertEqual(sum(p['reports'] for p in out['thermal_exclusions']),2)
        self.assertTrue(all(p['cool_reports']==1 and p['device_model_available'] is False for p in out['performance']))
    def test_dedupe_and_conflict_exclude_all(self):
        a=feedback();mut=copy.deepcopy(a);mut['payload']['message']='different synthetic issue'
        b=crash()
        out=t.triage([a,copy.deepcopy(a),mut,copy.deepcopy(a),b,copy.deepcopy(b)])
        self.assertEqual(out['accepted_unique_events'],1);self.assertEqual(out['duplicate_repeated_records'],2);self.assertEqual(out['conflicting_event_ids_excluded'],1)
        self.assertEqual(out['builds'][0]['feedback_counts'],{})
    def test_invalid_events(self):
        changes=[lambda e:e.update(event_id='not-id'),lambda e:e.update(schema_version=True),lambda e:e.update(app_version='0.2.0'),lambda e:e.update(kind='future'),lambda e:e.update(extra='x'),
                 lambda e:e['payload'].update(thermal_start=-1),lambda e:e['payload'].update(thermal_end=True),lambda e:e['payload'].update(interrupted_foreground=True),
                 lambda e:e['payload'].update(profile='full'),lambda e:e['payload']['benchmark'].update(target_arch='x86_64'),
                 lambda e:e['payload']['benchmark'].update(status='error'),lambda e:e['payload']['benchmark']['results'].pop(),lambda e:e['payload']['benchmark'].update(elapsed_wall_ms=86400001),
                 lambda e:e['payload']['benchmark']['results'][0].update(oracle_ok=False),lambda e:e['payload']['benchmark']['results'][0]['samples'][0].update(a_ns=0),
                 lambda e:e['payload']['benchmark']['results'][0].update(output_digest_hex='f'*16)]
        invalid=[]
        for fn in changes:
            e=perf();fn(e);invalid.append(e)
        for msg in ['','x'*1001,'synthetic person@example.invalid','https://example.invalid','/home/fixture/file','x'*40,'hi\x00','ftp://fixture.invalid','token: abc','call 12345678901','hidden\u202e']:
            invalid.append(feedback(msg))
        e=crash();e['payload']['fatal']=False;invalid.append(e)
        e=crash('prior_run_unclean');e['payload']['fatal']=True;invalid.append(e)
        e=crash();e['payload']['stack']='private artificial';invalid.append(e)
        out=t.triage(invalid);self.assertEqual(out['accepted_unique_events'],0);self.assertEqual(sum(out['rejected_records'].values()),len(invalid))
    def test_cli_json_ndjson_and_bad_document(self):
        with tempfile.TemporaryDirectory() as tmp:
            d=pathlib.Path(tmp);a=d/'events.json';b=d/'second.ndjson';c=d/'bad.json'
            first=feedback();a.write_text(json.dumps([first,crash()]))
            b.write_text(json.dumps(first)+'\n'+json.dumps(crash('prior_run_unclean'))+'\n'+ '{"kind":"feedback","kind":"crash"}'+'\n')
            c.write_text('{"kind":"feedback","kind":"crash"}')
            for opt in ([],['-O']):
                proc=subprocess.run([sys.executable,*opt,str(HERE/'triage.py'),str(a),str(b)],capture_output=True,text=True,check=True)
                out=json.loads(proc.stdout);self.assertEqual(out['accepted_unique_events'],3);self.assertEqual(out['duplicate_repeated_records'],1);self.assertEqual(out['rejected_records']['event_fields'],1)
                bad=subprocess.run([sys.executable,*opt,str(HERE/'triage.py'),str(a),str(c)],capture_output=True,text=True)
                self.assertNotEqual(bad.returncode,0);self.assertEqual(bad.stdout,'')
    def test_d1_body_only_export(self):
        with tempfile.TemporaryDirectory() as tmp:
            p=pathlib.Path(tmp)/"export.json";f=feedback()
            p.write_text(json.dumps([{"success":True,"results":[{"body":json.dumps(f)},{"body":json.dumps(f)},{"body":"{"},{"body":json.dumps(crash()),"other":"private field"}],"meta":{}}]))
            out=t.triage(t.read(p,d1_results=True));self.assertEqual(out['accepted_unique_events'],1);self.assertEqual(out['duplicate_repeated_records'],1);self.assertEqual(out['rejected_records']['event_fields'],2)
if __name__=='__main__':unittest.main(verbosity=2)
