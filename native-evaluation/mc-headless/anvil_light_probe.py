#!/usr/bin/env python3
"""Strict read-only saved Anvil light array extraction for the pinned 1.21.8 reference.

Reuses the closed-region sector/decompression and bounded NBT/block-state parser.
Never interprets an absent light array as a measured all-zero layer. Sky light
stays separate and is not a block-light correctness measurement.
"""
import argparse
import json
from pathlib import Path
from anvil_probe import (Reader, ProbeError, require, read_region, block_states,
                         MAX_SECTIONS, id_ok)

DATA_VERSION_1218=4440
LIGHT_BYTES=2048
ENCODING="nibble-low-even"

def light_bytes(r,typ):
    require(typ==7,"invalid_light_array_tag")
    require(r.length()==LIGHT_BYTES,"incorrect_light_array_size")
    return bytes(r.take(LIGHT_BYTES))

def sections_with_light(r):
    item=r.u8();n=r.length()
    require(item==10 or (item==0 and n==0),"invalid_sections_type")
    require(n<=MAX_SECTIONS,"sections_limit")
    out={}
    for _ in range(n):
        y=blocks=None
        arrays={}
        for typ,key in r.compound(3):
            if key==b"Y":
                require(typ==1 and y is None,"invalid_section_y");y=r.i8()
            elif key==b"block_states":
                require(typ==10 and blocks is None,"invalid_block_states_tag")
                blocks=block_states(r)
            elif key in (b"BlockLight",b"SkyLight"):
                require(key not in arrays,"duplicate_light_array")
                arrays[key]=light_bytes(r,typ)
            else:r.skip(typ,4)
        require(y is not None and y not in out,"missing_or_duplicate_section_y")
        out[y]={"blocks":blocks,"block_light":arrays.get(b"BlockLight"),"sky_light":arrays.get(b"SkyLight")}
    return out

def parse_light_chunk(data,cx,cz):
    r=Reader(data);require(r.u8()==10,"invalid_nbt_root");r.string()
    parts=None;coords={};meta={}
    for typ,key in r.compound(1):
        if key==b"sections":
            require(typ==9 and parts is None,"invalid_sections_tag")
            parts=sections_with_light(r)
        elif key in (b"xPos",b"zPos"):
            require(typ==3 and key not in coords,"invalid_chunk_coordinates");coords[key]=r.i32()
        elif key==b"DataVersion":
            require(typ==3 and key not in meta,"invalid_data_version")
            meta[key]=r.i32()
        elif key==b"Status":
            require(typ==8 and key not in meta,"invalid_chunk_status")
            text=r.string()
            try:status=text.decode("ascii")
            except UnicodeError:raise ProbeError("invalid_chunk_status") from None
            require(id_ok(status),"invalid_chunk_status")
            meta[key]=status
        elif key==b"isLightOn":
            require(typ==1 and key not in meta,"invalid_light_flag");flag=r.u8()
            require(flag in (0,1),"invalid_light_flag");meta[key]=bool(flag)
        else:r.skip(typ,2)
    require(r.pos==len(r.data),"trailing_nbt")
    require(coords=={b"xPos":cx,b"zPos":cz},"chunk_coordinate_mismatch")
    require(parts is not None,"modern_sections_required")
    return {"sections":parts,"data_version":meta.get(b"DataVersion"),
            "chunk_status":meta.get(b"Status"),"is_light_on":meta.get(b"isLightOn")}

def load_chunk(source,cx,cz):
    path=Path(source)
    region=path if path.suffix==".mca" else path/f"r.{cx//32}.{cz//32}.mca"
    return parse_light_chunk(read_region(region,cx,cz),cx,cz)

def require_reference_metadata(chunk):
    require(type(chunk["data_version"]) is int and chunk["data_version"]==DATA_VERSION_1218,"unexpected_light_data_version")
    require(chunk["chunk_status"]=="minecraft:full","chunk_not_full")
    require(chunk["is_light_on"] is True,"chunk_light_not_marked_complete")

def decoded_light(raw):
    if raw is None:return {"present":False,"encoding":ENCODING,"packed_hex":None,"values":None}
    require(type(raw) is bytes and len(raw)==LIGHT_BYTES,"incorrect_light_array_size")
    values=[]
    for b in raw:
        values.extend((b&15,b>>4))
    return {"present":True,"encoding":ENCODING,"packed_hex":raw.hex(),"values":values}

def section_dict(chunk,origin):
    ox,oy,oz=origin
    require(ox%16==0 and oy%16==0 and oz%16==0,"section_origin_alignment")
    require_reference_metadata(chunk)
    part=chunk["sections"].get(oy//16)
    require(part is not None and part["blocks"] is not None,"missing_section_block_states")
    b=part["blocks"];require(b is not None,"missing_section_block_states")
    return {"schema_version":1,"origin":list(origin),"dimensions":[16,16,16],
            "order":"x-fastest,z-next,y-last","palette":b.entries,"states":[b.index_at(i) for i in range(4096)],
            "properties_preserved":True,"data_version":chunk["data_version"],"chunk_status":chunk["chunk_status"],
            "is_light_on":chunk["is_light_on"],"block_light":decoded_light(part["block_light"]),
            "sky_light":decoded_light(part["sky_light"])}

def export_section(source,position):
    x,y,z=position
    require(all(type(c)is int and -(1<<31)<=c<(1<<31) for c in position),"coordinate_limit")
    o=(x//16*16,y//16*16,z//16*16)
    return section_dict(load_chunk(source,x//16,z//16),o)

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("source",type=Path)
    p.add_argument("--section",nargs=3,type=int,required=True,metavar=("X","Y","Z"))
    a=p.parse_args()
    try:
        print(json.dumps(export_section(a.source,a.section),ensure_ascii=True,separators=(",",":")))
    except ProbeError as e:
        print(json.dumps({"error":e.code}));return 2
    return 0
if __name__=="__main__":raise SystemExit(main())
