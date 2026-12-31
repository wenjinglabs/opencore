"""Synthetic local-only independent parity with exact offline Python validator."""
import copy,json,random,sys
from pathlib import Path
sys.path.insert(0,sys.argv[2])
from streaming_snapshot import parse
from triage import Invalid
r=json.loads(Path(sys.argv[1]).read_text())
cases=[]
def add(x):
    # Unknown is intentionally local-only; exact eight released versions.
    try:parse(x);ok=x["app_version"] in ("0.17.0","0.18.0","0.19.0","0.20.0","0.21.0","0.22.0","0.23.0","0.24.0")
    except (Invalid,ValueError,TypeError,KeyError,OverflowError):ok=False
    cases.append({"input":json.dumps(x,separators=(",",":")),"accepted":ok})
add(r)
for section in [None,"last_draw","logical_bytes"]:
    fields=r if section is None else r[section]
    for k in fields:
        for v in [None,True,False,-1,0,1,9,10,144,73728,2**53-1,2**53+1,2**63-1,2**63,"bad",[],{}]:
            x=copy.deepcopy(r);o=x if section is None else x[section];o[k]=v;add(x)
        x=copy.deepcopy(r);o=x if section is None else x[section];del o[k];add(x)
    x=copy.deepcopy(r);o=x if section is None else x[section];o["device"]="no";add(x)
for version in ["unknown","0.18.0","0.17.0","0.19.0","0.20.0","0.21.0","0.22.0","0.23.0","0.24.0","0.25.0"]:
    x=copy.deepcopy(r);x["app_version"]=version;add(x)
rng=random.Random(20271231)
for _ in range(512):
    x=copy.deepcopy(r)
    for _ in range(rng.randrange(1,4)):
        m=x[rng.choice(["last_draw","logical_bytes"])]
        k=rng.choice(list(m));m[k]=rng.randrange(0,300000)
    add(x)
for x in cases:print(json.dumps(x,separators=(",",":")))
print(f"Python snapshot expected verdicts: {len(cases)}, accepted {sum(x['accepted'] for x in cases)}",file=sys.stderr)
