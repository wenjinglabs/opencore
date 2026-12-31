#!/usr/bin/env python3
"""Privacy-minimized paired sustained-session experiment comparison, no auto adoption."""
from fractions import Fraction
from statistics import median
from pathlib import Path
import json
from triage import Parser,Invalid,need,read_report_with_identity,MIN_METRIC_REPORTS
from sustained_triage import parse,NAMES,PCTS
MIN_PAIRS=5
MAX_PAIRS=32
AXES={"version":0,"renderer":2,"target":5}


def floor_milli(f):
    return (f.numerator*100000)//f.denominator
def ceil_milli(f):
    return -((-f.numerator*100000)//f.denominator)

def compare(pairs,axis):
    need(axis in AXES and MIN_PAIRS<=len(pairs)<=MAX_PAIRS)
    axis_i=AXES[axis]
    data=[];design=None;seen_files=set()
    for pa,pb in pairs:
        a_obj,ai=read_report_with_identity(pa);b_obj,bi=read_report_with_identity(pb)
        for identity in (ai,bi):
            need(identity not in seen_files);seen_files.add(identity)
        a,b=parse(a_obj),parse(b_obj)
        # Deliberately target-complete only; manual early stop/interruption
        # isn't equal-duration controlled evidence. Device/route and quality
        # are not encoded; caller must control them externally.
        need(a.valid and b.valid and a.reason==b.reason=="target_reached" and a.elapsed==b.elapsed)
        need(a.key[8]==b.key[8] and (a.resource is None)==(b.resource is None))
        need(a.key[axis_i]!=b.key[axis_i])
        if axis=="version":need(a.key[0]!="unknown" and b.key[0]!="unknown")
        need(all(a.key[i]==b.key[i]for i in range(9)if i!=axis_i))
        pair_design=(a.key,b.key,a.resource is not None)
        if design is None:design=pair_design
        need(design==pair_design)
        data.append((a,b))
    measures={}
    for i,name in enumerate(NAMES):
        pcts={}
        for j,p in enumerate(PCTS):
            lows=[];highs=[]
            for a,b in data:
                am,bm=a.metrics[i][3],b.metrics[i][3]
                if am is None or bm is None:continue
                al,ah=am[j];bl,bh=bm[j]
                lows.append(Fraction(bl,ah)-1);highs.append(Fraction(bh,al)-1)
            n=len(lows)
            # Thresholds are diagnostic, not an acceptance or automatic
            # control policy. Counts use exact interval separation.
            summary={"ready_pair_count":n}
            if n>=MIN_METRIC_REPORTS:
                summary.update(median_relative_change_millipercent_bracket=[floor_milli(median(lows)),ceil_milli(median(highs))],
                    definitely_lower_pairs=sum(h<0 for h in highs),definitely_higher_pairs=sum(l>0 for l in lows),
                    at_least_5pct_lower_pairs=sum(h<=Fraction(-5,100)for h in highs),
                    at_least_5pct_higher_pairs=sum(l>=Fraction(5,100)for l in lows),
                    overlapping_or_equal_pairs=sum(l<=0<=h for l,h in zip(lows,highs)))
            else:summary["median_relative_change_millipercent_bracket"]=None
            pcts["p"+str(p)]=summary
        measures[name]=pcts
    akey,bkey,opted_in=design
    return {"schema_version":1,"status":"ok","scope":"offline_paired_sustained_diagnostics",
        "comparison_axis":axis,"baseline_value":akey[axis_i],"candidate_value":bkey[axis_i],
        "submitted_pair_count":len(data),"thermal_observation_group":akey[8],"target_seconds":akey[6],"resource_observation_opt_in":opted_in,
        "interpretation":"percent_change_interval_milli_percent_not_raw_frame_quantiles_or_fps; same_phone_route_quality_pair_order_and_independent_repeats_not_verified",
        "thermal_limit":"sparse_max_observation_not_thermal_history_or_power_measurement",
        "measurements":measures,"automatic_adoption":False}

def main(argv=None):
    p=Parser(description=__doc__)
    p.add_argument("--axis",choices=tuple(AXES),required=True)
    p.add_argument("--pair",nargs=2,type=Path,action="append",required=True)
    try:a=p.parse_args(argv);r=compare(a.pair,a.axis)
    except(Invalid,OSError,ValueError,UnicodeError,RecursionError,OverflowError,TypeError):
        print('{"schema_version":1,"status":"rejected","reason":"invalid_or_unmatched_sustained_pairs"}');return 1
    print(json.dumps(r,ensure_ascii=True,sort_keys=True,allow_nan=False));return 0
if __name__=="__main__":raise SystemExit(main())
