#!/usr/bin/env python3
"""Local preview-event triage; does not access the network or deploy anything."""
import argparse
import csv
import json
import pathlib
import re
import statistics
import sys
import unicodedata
from collections import Counter, defaultdict

MAX_FILE=16*1024*1024
MAX_EVENT=64*1024
MAX_EVENTS=5000
VERSION='0.1.0'
DAY_MS=86400000
DAY_NS=DAY_MS*1_000_000
UUID=re.compile(r'[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}\Z')
HERE=pathlib.Path(__file__).resolve().parent

def renderer_module():
    # Same repo integration layout: native-evaluation/launcher-preview/triage and
    # native-evaluation/renderer-bench/report-qa. Development scratch fallback.
    for p in [HERE.parent.parent/'renderer-bench'/'report-qa',
              HERE.parent.parent/'launcher-core'/'native-evaluation'/'renderer-bench'/'report-qa']:
        if (p/'validate_report.py').is_file():
            sys.path.insert(0,str(p))
            import validate_report as v
            return v
    raise RuntimeError('verified renderer-bench/report-qa directory is required')
v=renderer_module()

class Invalid(ValueError):
    pass
def need(ok,reason):
    if not ok:raise Invalid(reason)
def exact(o,fields,reason):
    need(type(o)is dict and set(o)==set(fields.split()),reason)
def intval(x,lo,hi):
    return type(x)is int and lo<=x<=hi
def canonical(o):
    try:return json.dumps(o,sort_keys=True,ensure_ascii=False,separators=(',',':'),allow_nan=False).encode('utf-8')
    except (TypeError,ValueError,UnicodeError,RecursionError):raise Invalid('invalid_json')

def validate_benchmark(p):
    exact(p,'suite profile thermal_start thermal_end benchmark','performance_fields')
    suite,profile=p['suite'],p['profile']
    need(type(suite)is str and suite in ('padding','sides') and type(profile)is str and profile in ('quick','full'),'performance_profile')
    therm=(p['thermal_start'],p['thermal_end'])
    need(all(x is None or intval(x,0,6) for x in therm),'performance_thermal')
    b=p['benchmark']
    need(type(b)is dict and b.get('profile')==profile,'performance_profile')
    try:
        # No manufactured handset/device wrapper. Reuse verified inner source and fixture validators.
        if suite=='padding':
            stats,total=v.summarize_padding(b,False)
            for row in b["results"]:
                for sample in row["samples"]:
                    for k in ('a_ns','b_ns'):v.num(sample[k],1,DAY_NS,'worker timing bound')
        else:
            v.fieldset(b,'schema_version status kind target_arch target_os profile clock upstream harness_sha256 elapsed_wall_ms oracle csv','Sides native report')
            for k,t in {'schema_version':1,'status':'ok','kind':'standalone_sides_cpu','target_arch':'aarch64','target_os':'android','clock':'thread_cpu_ns','upstream':v.SIDES_UPSTREAM,'harness_sha256':v.SIDES_HARNESS}.items():
                v.need(type(b[k]) is type(t) and b[k]==t,'native source marker')
            v.fieldset(b['oracle'],'mask_triples view_and_every_triples mixed_fixture_triples','Sides oracle')
            for k,i in v.EXPECTED_ORACLE.items():v.num(b['oracle'][k],i,i,'Sides oracle count')
            raw=b['csv']
            v.need(type(raw)is str and '\r' not in raw and '"' not in raw and all(raw.removesuffix('\n').split('\n')),'native CSV LF layout')
            rows=v.load_sides_text(raw);v.sides_rows(rows,profile=profile)
            for row in rows.values():
                for t in ('a_thread_ns','b_thread_ns','c_thread_ns'):v.sides.number(row[t],1,DAY_NS)
            stats,total=v.summarize_sides(rows)
        wall=v.num(b['elapsed_wall_ms'],1,DAY_MS,'native wall')
        v.need(total<=(wall+1)*1000000,'native wall vs CPU')
    except (OSError,UnicodeError,ValueError,RecursionError,csv.Error) as e:
        # Never echo arbitrary IDs/strings from malformed input into summary.
        raise Invalid('benchmark_fixture_or_timing') from None
    # Device identity/model deliberately absent from protocol. Architecture is a coarse category only.
    category=b['target_os']+'/'+b['target_arch']
    cool=therm==(0,0)
    return dict(suite=suite,profile=profile,category=category,cool=cool,thermal='cool_endpoints' if cool else ('unknown_endpoint' if None in therm else 'nonzero_endpoint'),stats=stats)

# Same privacy pattern as Worker schema.mjs. This is not guaranteed PII anonymization.
PRIVACY=re.compile(r"""(?:[A-Za-z0-9_.%+-]+@[A-Za-z0-9_.-]+\.[a-z]{2,}|\b(?:https?|ftp|file)://|\bwww\.|[a-z]:[\\/]|(?:^|[\s("''])/(?:[^\s/]+/)+[^\s]*|\b(?:bearer|token|password|api[_ -]?key|private[_ -]?key)\s*[:=]\s*\S|[A-Za-z0-9_+/=-]{40,}|(?:\+?[0-9][ -]?){11,})""",re.I)
def validate_feedback(p):
    exact(p,'category message','feedback_fields')
    need(type(p['category'])is str and p['category'] in ('bug','performance','other'),'feedback_category')
    m=p['message'];need(type(m)is str and 1<=len(m)<=1000 and len(m.strip())>0,'feedback_message_length')
    need(not any((ord(c)<32 and c not in '\n\t') or 127<=ord(c)<=159 or unicodedata.category(c) in ('Cf','Cs') for c in m),'feedback_control_character')
    need(PRIVACY.search(m) is None,'feedback_privacy_guard')
def validate_event(e):
    exact(e,'schema_version event_id kind app_version payload','event_fields')
    need(intval(e['schema_version'],1,1),'event_schema_version')
    need(type(e['event_id'])is str and UUID.fullmatch(e['event_id'])is not None,'event_id_format')
    need(type(e['app_version'])is str and e['app_version']==VERSION,'unsupported_build')
    need(len(canonical(e))<=MAX_EVENT,'oversize_event')
    kind,p=e['kind'],e['payload']
    need(type(kind)is str and kind in ('feedback','performance','crash'),'event_kind')
    if kind=='performance':return validate_benchmark(p)
    if kind=='feedback':validate_feedback(p);return None
    exact(p,'component error_code fatal','crash_fields')
    need(type(p['component'])is str and p['component'] in ('launcher','diagnostics'),'crash_component')
    need(type(p['error_code'])is str and p['error_code'] in ('java_uncaught','prior_run_unclean') and type(p['fatal'])is bool and p['fatal']==(p['error_code']=='java_uncaught'),'crash_type_or_fatality')
    return None

def read(path, *, d1_results=False):
    with path.open('rb') as f: raw=f.read(MAX_FILE+1)
    need(len(raw)<=MAX_FILE,'oversize_file')
    try:text=raw.decode('utf-8')
    except UnicodeError:raise Invalid('invalid_utf8') from None
    parse=lambda s:json.loads(s,object_pairs_hook=v.pad.object_pairs,parse_constant=v.pad.invalid_constant)
    if d1_results:
        # Accept the JSON result of a read-only D1 SELECT body ... export, not live SQL access.
        try:wrapped=parse(text)
        except (ValueError,RecursionError):raise Invalid('invalid_d1_export') from None
        need(type(wrapped)is list and wrapped and all(type(x)is dict and x.get('success') is True and type(x.get('results')) is list for x in wrapped),'invalid_d1_export')
        events=[]
        for statement in wrapped:
            for row in statement['results']:
                need(len(events)<MAX_EVENTS,'too_many_events')
                if type(row)is not dict or set(row)!={'body'} or type(row['body'])is not str or len(row['body'])>MAX_EVENT:
                    events.append(None);continue
                try:events.append(parse(row['body']))
                except (ValueError,RecursionError):events.append(None)
        return events
    if path.suffix.lower() in ('.ndjson','.jsonl'):
        events=[]
        for line in text.splitlines():
            if not line.strip():continue
            need(len(events)<MAX_EVENTS,'too_many_events')
            try:events.append(parse(line))
            except (ValueError,RecursionError):events.append(None) # reject record, don't echo malformed input.
        return events
    try:o=parse(text)
    except (ValueError,RecursionError):raise Invalid('invalid_json_document') from None
    return o if type(o)is list else [o]

def triage(events):
    seen={};invalid=Counter();duplicate=0;conflict=set();conflicted_records=0;total=0
    for e in events:
        total+=1;need(total<=MAX_EVENTS,'too_many_events')
        try:report=validate_event(e)
        except (Invalid,ValueError,OSError,UnicodeError,RecursionError,csv.Error) as err:
            # Only our predefined error codes; arbitrary data never included.
            invalid[str(err) if isinstance(err,Invalid) else 'invalid_event']+=1;continue
        ident=e['event_id'];canon=canonical(e)
        if ident in conflict:
            conflicted_records+=1;continue
        if ident in seen:
            if seen[ident][0]==canon:duplicate+=1
            else:seen.pop(ident);conflict.add(ident);conflicted_records+=2
            continue
        seen[ident]=(canon,e,report)
    bybuild=defaultdict(lambda:{'feedback':Counter(),'crash':Counter(),'unclean':Counter(),'total':0,'phases':Counter()})
    perf=defaultdict(list);warm=Counter()
    for _,e,report in seen.values():
        build=e['app_version'];kind=e['kind'];p=e['payload'];group=bybuild[build];group['total']+=1
        if kind=='feedback':
            group['feedback'][p['category']]+=1;group['phases']['feedback']+=1
        elif kind=='crash':
            dest='crash' if p['error_code']=='java_uncaught' else 'unclean'
            group[dest][p['component']]+=1;group['phases']['crash_or_exit_observation']+=1
        else:
            group['phases'][report['suite']+'/'+report['profile']]+=1
            scope=(build,report['suite'],report['profile'],report['category'])
            if not report['cool']:
                warm[scope+(report['thermal'],)]+=1
                continue
            for r in report['stats']:
                # Each admitted report contributes one paired median per case/arm comparand.
                perf[scope+(r['case'],)].append(r)
    perf_out=[]
    for (build,suite,profile,category,case),rows in sorted(perf.items()):
        # Identical known fixture/profile/architecture. Pair ratios were measured in the same report.
        first=rows[0];pairs=first['paired_delta_pct']
        out={"app_version":build,"phase":suite,"profile":profile,"device_category":category,
             "device_model_available":False,"case":case,"cool_reports":len(rows),
             "raw_paired_groups":sum(r['groups'] for r in rows),"operations_per_group":first['operations_per_group'],
             "median_of_per_report_paired_delta_pct":{k:statistics.median(r['paired_delta_pct'][k] for r in rows) for k in pairs},
             "report_medians_favor_candidate":{k:sum(r['paired_delta_pct'][k]<0 for r in rows) for k in pairs}}
        perf_out.append(out)
    builds=[]
    for build,g in sorted(bybuild.items()):
        builds.append(dict(app_version=build,valid_unique_events=g['total'],feedback_counts=dict(g['feedback']),
                           java_uncaught_report_counts=dict(g['crash']),prior_run_unclean_observation_counts=dict(g['unclean']),
                           phase_counts=dict(g['phases']),crash_rate=None,crash_rate_denominator=None))
    return dict(schema_version=1,status='triaged',received_records=total,accepted_unique_events=len(seen),rejected_records=dict(invalid),
                duplicate_repeated_records=duplicate,conflicting_event_ids_excluded=len(conflict),conflicted_records_excluded=conflicted_records,
                builds=builds,performance=perf_out,thermal_exclusions=[
                    dict(app_version=k[0],phase=k[1],profile=k[2],device_category=k[3],thermal=k[4],reports=n) for k,n in sorted(warm.items())],
                constraints={"provenance":"self-reported, not attested","device_category":"native OS/architecture only; no phone model, install or session identifier",
                             "performance":"within-report paired synthetic CPU only; no cross-device causal claims, whole-game FPS, energy, RSS or rollout conclusion",
                             "crashes":"fatal Java reports and previous unclean-run observations counted separately; session/time/consent denominator unknown",
                             "interruption":"client enqueues only fully valid foreground runs; protocol omits outer interruption flags, so no independent re-attestation of foreground status",
                             "feedback":"counts only; no excerpts, event IDs or user identities; no automatic changes or deployment"})

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('exports',type=pathlib.Path,nargs='+');p.add_argument('--d1-results',action='store_true',help='local Wrangler JSON output from read-only SELECT body; no live D1 access')
    a=p.parse_args()
    try:
        all_events=[]
        for path in a.exports:
            records=read(path,d1_results=a.d1_results);need(len(records)<=MAX_EVENTS-len(all_events),'too_many_events');all_events.extend(records)
        print(json.dumps(triage(all_events),ensure_ascii=False,indent=2,allow_nan=False))
    except (Invalid,OSError,ValueError,UnicodeError,RecursionError):
        # Do not reveal path or source text (may contain private feedback).
        print('invalid export or input exceeds bounds; no summary emitted',file=sys.stderr);return 1
    return 0
if __name__=='__main__':raise SystemExit(main())
