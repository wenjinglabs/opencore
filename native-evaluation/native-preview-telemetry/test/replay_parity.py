"""Exact Java 0.18/0.19/0.20/0.21/0.22/0.23/0.24 synthetic report/hostile mutation verdicts."""
from pathlib import Path
import copy,json,random,sys
sys.path.insert(0,sys.argv[2])
from streaming_plan_replay import parse,strict_json,Invalid
root=Path(sys.argv[1])
cases=[]
def add(x):
    raw=x if type(x) is str else json.dumps(x,separators=(",",":"))
    try:yes=parse(strict_json(raw.encode("utf-8"))).key[0] in ("0.18.0","0.19.0","0.20.0","0.21.0","0.22.0","0.23.0","0.24.0")
    except (Invalid,ValueError,TypeError,OverflowError,UnicodeError,RecursionError,KeyError):yes=False
    cases.append({"input":raw,"accepted":yes})
files=sorted(root.glob("replay018-*.json"))+sorted(root.glob("replay019-*.json"))+sorted(root.glob("replay020-*.json"))+sorted(root.glob("replay021-local-*.json"))+sorted(root.glob("replay022-local-*.json"))+sorted(root.glob("replay023-local-*.json"))+sorted(root.glob("replay024-local-*.json"))
assert len(files)==56
for f in files:add(f.read_text())
v=json.loads((root/"replay018-valid.json").read_text())
i=json.loads((root/"replay018-prescope-start_proof.json").read_text())
partial=json.loads((root/"replay018-partial.json").read_text())
values=[None,True,False,-5,-1,0,1,2,30,60,128,500,6000,120000000000,120000000001,2**63,"bad",[],{},"0.17.0","0.18.0","0.19.0","0.20.0","0.21.0","0.22.0","0.23.0","0.24.0","0.25.0"]
for template in (v,i,partial,json.loads((root/"replay019-valid.json").read_text()),json.loads((root/"replay019-prescope-start_proof.json").read_text()),json.loads((root/"replay019-partial.json").read_text()),json.loads((root/"replay020-valid.json").read_text()),json.loads((root/"replay020-prescope-start_proof.json").read_text()),json.loads((root/"replay020-partial.json").read_text()),json.loads((root/"replay021-local-valid.json").read_text()),json.loads((root/"replay021-local-prescope-start_proof.json").read_text()),json.loads((root/"replay021-local-partial.json").read_text()),json.loads((root/"replay022-local-valid.json").read_text()),json.loads((root/"replay022-local-prescope-start_proof.json").read_text()),json.loads((root/"replay022-local-partial.json").read_text()),json.loads((root/"replay023-local-valid.json").read_text()),json.loads((root/"replay023-local-prescope-start_proof.json").read_text()),json.loads((root/"replay023-local-partial.json").read_text()),json.loads((root/"replay024-local-valid.json").read_text()),json.loads((root/"replay024-local-prescope-start_proof.json").read_text()),json.loads((root/"replay024-local-partial.json").read_text())):
    for k in template:
        if k=="steps":continue
        for x in values:
            y=copy.deepcopy(template);y[k]=x;add(y)
        y=copy.deepcopy(template);del y[k];add(y)
for index in range(len(v["steps"])):
    for k in v["steps"][index]:
        if k=="last_verified_draw":continue
        for x in values:
            y=copy.deepcopy(v);y["steps"][index][k]=x;add(y)
        y=copy.deepcopy(v);del y["steps"][index][k];add(y)
    for k in v["steps"][index]["last_verified_draw"]:
        for x in values:
            y=copy.deepcopy(v);y["steps"][index]["last_verified_draw"][k]=x;add(y)
for reason in ("none","start_proof","clock","interrupted","deadline","native_status","target_bound","state_proof","receipt"):
    for target in (None,0,30,60):
        for original in (i,partial):
            y=copy.deepcopy(original);y["reason"]=reason
            y.pop("callback_target_hz",None)
            if target is not None:y["callback_target_hz"]=target
            add(y)
rng=random.Random(20270101)
for _ in range(512):
    y=copy.deepcopy(i)
    y["planned_steps"]=rng.randrange(1,8);y["planned_ticks"]=rng.randrange(1,2500)
    y["planned_window_calls"]=rng.randrange(0,8);y["observed_ok_frame_calls"]=rng.randrange(0,3000)
    y["verified_steps"]=rng.randrange(0,8);y["callback_target_hz"]=rng.choice([0,30,60]);y["reason"]="interrupted";add(y)
j=json.dumps(v,separators=(",",":"))
for x in [j.replace('"schema_version":1','"schema_version":1,"schema_\\u0076ersion":1'),
          j.replace('"schema_version":1','"schema_version":1.0'),j.replace('"schema_version":1','"schema_version":1e0'),
          j.replace('"planned_window_calls":1','"planned_window_calls":-0'),j+'{}','\ufeff'+j,
          '['*15+'0'+']'*15,'['+','.join('0' for _ in range(129))+']',
          j.replace(v["plan_sha256"],v["plan_sha256"]+'\\n')]:add(x)
for case in cases:print(json.dumps(case,separators=(",",":")))
print(f"Python replay expected verdicts: {len(cases)}, accepted {sum(x['accepted'] for x in cases)}",file=sys.stderr)
