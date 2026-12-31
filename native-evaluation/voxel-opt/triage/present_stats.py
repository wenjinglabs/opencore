"""Offline selected GL SurfaceView presentation histogram, not callback timing.
No ADB, device access, transport, or inference from ambiguous layer names."""
import argparse, json, os, re, stat
from decimal import Decimal
from pathlib import Path
MAX_BYTES=8*1024*1024
MAX_COUNT=10_000_000
PACKAGE="io.opencore.voxelpreview"
# AOSP 85-bucket format, dense 1ms then coarser, final bucket saturates.
BUCKETS=tuple(range(35))+tuple(range(36,51,2))+tuple(range(54,151,4))+tuple(range(200,1001,50))
assert len(BUCKETS)==85
LAYER=re.compile(r"^layerName = (.{1,512})$")
HIST={"present2present histogram is as below:","presentToPresent histogram is as below:"}
TOKEN=re.compile(r"([0-9]{1,4})ms=([0-9]{1,8})")
ACTIVITY=re.compile(r"^(?:MainActivity|TypedSectionViewerActivity|StreamingPreviewActivity)$")
class Invalid(ValueError): pass
def need(value):
    if not value:raise Invalid("missing, ambiguous or unsupported presentation evidence")
def one(lines,field,pattern):
    selected=[line for line in lines if line.startswith(field)]
    need(len(selected)==1)
    match=re.fullmatch(pattern,selected[0]);need(match is not None);return match[1]
def parse(text,layer,activity):
    need(type(text)is str and len(text.encode("utf-8"))<=MAX_BYTES)
    need(ACTIVITY.fullmatch(activity) is not None and type(layer)is str and 0<len(layer)<=512)
    # Exact caller selection and package/activity identity, not guessing
    # by highest FPS or similarly named UI/BLAST parent.
    need(layer.startswith("SurfaceView[") and re.fullmatch(
        r"SurfaceView\["+re.escape(PACKAGE)+r"/(?:"+re.escape(PACKAGE)+r"\.|\.)?"+activity+r"\](?:@[0-9]{1,6})?(?:\(BLAST\))?(?:#[0-9]{1,12})?",layer) is not None)
    lines=text.splitlines();need(lines and lines[0].strip()=="SurfaceFlinger TimeStats:")
    starts=[]
    for i,line in enumerate(lines):
        stripped=line.strip()
        if stripped.startswith("layerName"):
            m=LAYER.fullmatch(stripped);need(m is not None);starts.append((i,m[1]))
    matches=[k for k,(_,name) in enumerate(starts)if name==layer]
    # Refresh/render-rate slices may repeat an exact name. Do not
    # combine independently scoped records or multiple generations.
    need(len(matches)==1)
    k=matches[0];start=starts[k][0]+1
    end=starts[k+1][0]if k+1<len(starts)else len(lines)
    section=[x.strip()for x in lines[start:end]]
    need(one(section,"packageName",r"packageName = (.+)")==PACKAGE)
    total=int(one(section,"totalFrames",r"totalFrames = ([0-9]{1,8})"));need(1<=total<=MAX_COUNT)
    hs=[i for i,line in enumerate(section)if line.startswith(("present2present histogram","presentToPresent histogram"))];need(len(hs)==1 and section[hs[0]] in HIST)
    # Histogram may be wrapped, but only all-token lines. Never use
    # global display histogram or similarly named delta histogram.
    tokens=[]
    for line in section[hs[0]+1:]:
        if not line:continue
        parts=line.split()
        if not parts or not all(TOKEN.fullmatch(x)for x in parts):
            # Only a genuine next histogram or next-layer rate preamble
            # can terminate token parsing, including wrapped lines.
            need(re.fullmatch(r"[A-Za-z][A-Za-z0-9_]* histogram is as below:",line) is not None or
                 re.fullmatch(r"displayRefreshRate = [0-9]{1,4} fps",line)is not None)
            break
        tokens.extend(parts);need(len(tokens)<=len(BUCKETS))
    values=[tuple(map(int,TOKEN.fullmatch(x).groups()))for x in tokens]
    need(tuple(x for x,_ in values)==BUCKETS)
    counts=[y for _,y in values];n=sum(counts);need(1<=n<=total)
    mean_lines=[line for line in section if line.startswith("averageFPS")]
    need(len(mean_lines)<=1)
    mean=None
    if mean_lines:
        match=re.fullmatch(r"averageFPS = ([0-9]{1,5}\.[0-9]{3})",mean_lines[0])
        need(match is not None)
        mean=match[1]
        # AOSP reported FPS is derived from bucket labels, not exact
        # interval timestamps. Require approximate consistency.
        weighted=sum(k*v for k,v in values)
        expected=Decimal(1000*n)/Decimal(weighted) if weighted>=n else Decimal(0)
        need(abs(Decimal(mean)-expected)<=Decimal("0.01"))
    def quantile(percent):
        rank=(n*percent+99)//100;cum=0
        for i,(bucket,count)in enumerate(values):
            cum+=count
            if cum>=rank:
                # For observed integer-millisecond AOSP delta: first
                # bucket >= value, saturating final bucket (unbounded).
                lower=0 if i==0 else BUCKETS[i-1]+1
                upper=None if i==len(BUCKETS)-1 else bucket
                return {"rank":rank,"bucket_label_ms":bucket,"integer_delta_ms_lower":lower,"integer_delta_ms_upper":upper}
        raise Invalid("missing quantile")
    return {"schema_version":1,"scope":"selected_surfaceflinger_layer_present_intervals",
        "layer":layer,"activity":activity,"layer_total_frames":total,"interval_count":n,
        "interval_coverage":f"{n}/{total}","last_bucket_saturated_count":counts[-1],
        "p50":quantile(50),"p90":quantile(90),"p95":quantile(95),"p99":quantile(99),
        "histogram_counts":counts,"histogram_ms":list(BUCKETS),
        "bucket_derived_average_fps_reported":mean,"note":"Histogram integer-ms bounds only; physical timestamps, full session, FPS, power and causal attribution not established."}
def read(path):
    fd=os.open(path,os.O_RDONLY|os.O_NOFOLLOW|os.O_NONBLOCK)
    with os.fdopen(fd,"rb")as f:
        a=os.fstat(f.fileno());need(stat.S_ISREG(a.st_mode) and 0<a.st_size<=MAX_BYTES)
        b=f.read(MAX_BYTES+1);z=os.fstat(f.fileno())
        need((a.st_dev,a.st_ino,a.st_size,a.st_mtime_ns,a.st_ctime_ns)==(z.st_dev,z.st_ino,z.st_size,z.st_mtime_ns,z.st_ctime_ns)and len(b)==a.st_size)
    return b.decode("utf-8",errors="strict")
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("dump",type=Path);p.add_argument("--layer",required=True);p.add_argument("--activity",required=True)
    a=p.parse_args()
    try:r=parse(read(a.dump),a.layer,a.activity)
    except (Invalid,OSError,UnicodeError,ValueError):
        print(json.dumps({"schema_version":1,"scope":"selected_surfaceflinger_layer_present_intervals","status":"unmeasured"}));return 1
    print(json.dumps(r,sort_keys=True));return 0
if __name__=="__main__":raise SystemExit(main())
