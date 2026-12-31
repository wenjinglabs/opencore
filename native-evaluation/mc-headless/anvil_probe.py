#!/usr/bin/env python3
"""Read-only Java Edition modern Anvil subset, for tiny local block-ID probes only.

No launcher, assets, game binaries, world export or network. Counts refer only
to block palettes/sections present in successfully decoded requested chunks.
Missing sections are explicit, not inferred as air. Tiny coordinate queries
ignore properties; the explicit local-only one-section export preserves palette
indices and property strings. Supports stock 1.21.x padded block-state long arrays, not legacy
layouts, external .mcc chunks, or LZ4 (unsupported compression is explicit).
"""
import argparse
import json
import os
import stat
import re
import struct
import zlib
from pathlib import Path
from collections import defaultdict

SECTOR = 4096
MAX_NBT = 8 * 1024 * 1024
MAX_NODES = 200_000
MAX_DEPTH = 64
MAX_SECTIONS = 128
MAX_QUERIES = 64
MAX_COUNTS = 16
RESOURCE = re.compile(r"[a-z0-9_.-]+:[a-z0-9/._-]+\Z")

class ProbeError(Exception):
    """Bounded error code; never contains source data."""
    def __init__(self, code):
        super().__init__(code)
        self.code = code

def require(condition, code):
    if not condition:
        raise ProbeError(code)

def read_region(path, cx, cz):
    """Read one validated sector allocation only, without touching .mcc."""
    require(path.name == f"r.{cx//32}.{cz//32}.mca", "region_coordinate_mismatch")
    try:
        # Local regular files only. O_NONBLOCK avoids hanging on a FIFO; it
        # does not change regular-file I/O semantics.
        fd = os.open(path, os.O_RDONLY | getattr(os, "O_NONBLOCK", 0))
        with os.fdopen(fd, "rb") as f:
            st = os.fstat(f.fileno())
            require(stat.S_ISREG(st.st_mode), "region_not_regular_file")
            size = st.st_size
            require(size >= 2*SECTOR, "short_region_header")
            f.seek(0)
            header = f.read(SECTOR)
            require(len(header) == SECTOR, "short_region_header")
            slot = 4*((cx % 32) + 32*(cz % 32))
            loc = int.from_bytes(header[slot:slot+4], "big")
            if loc == 0:
                raise ProbeError("missing_chunk")
            start, sectors = loc >> 8, loc & 255
            require(start >= 2 and sectors > 0, "invalid_sector_location")
            end = start + sectors
            require(end*SECTOR <= size, "truncated_chunk_sectors")
            # Another allocation must not overlap the requested chunk.
            for i in range(0, SECTOR, 4):
                if i == slot:
                    continue
                other = int.from_bytes(header[i:i+4], "big")
                s, n = other >> 8, other & 255
                require(not (n and s < end and s+n > start), "overlapping_sectors")
            f.seek(start*SECTOR)
            length = f.read(4)
            require(len(length) == 4, "truncated_chunk_length")
            n = int.from_bytes(length, "big")
            require(1 < n <= sectors*SECTOR-4, "invalid_chunk_length")
            encoding = f.read(1)
            require(len(encoding) == 1, "missing_compression")
            encoding = encoding[0]
            require(not encoding & 128, "external_chunk_unsupported")
            require(encoding in (1,2,3), "compression_unsupported")
            body = f.read(n-1)
            require(len(body) == n-1, "truncated_chunk_body")
    except FileNotFoundError:
        raise ProbeError("missing_region")
    except OSError:
        raise ProbeError("region_io")
    if encoding == 3:
        return body
    try:
        decoder = zlib.decompressobj(31 if encoding == 1 else 15)
        out = decoder.decompress(body, MAX_NBT+1)
        require(len(out) <= MAX_NBT and not decoder.unconsumed_tail, "nbt_size_limit")
        require(decoder.eof and not decoder.unused_data, "invalid_compressed_stream")
        return out
    except zlib.error:
        raise ProbeError("invalid_compressed_stream")

class Reader:
    """Big-endian NBT cursor. Skip all unrelated payloads, never retain them."""
    def __init__(self, data):
        require(len(data) <= MAX_NBT, "nbt_size_limit")
        self.data = memoryview(data)
        self.pos = 0
        self.nodes = 0
    def take(self, n):
        require(0 <= n <= len(self.data)-self.pos, "truncated_nbt")
        p = self.pos
        self.pos += n
        return self.data[p:p+n]
    def u8(self):
        return self.take(1)[0]
    def i8(self):
        v = self.u8()
        return v-256 if v >= 128 else v
    def i32(self):
        return struct.unpack(">i", self.take(4))[0]
    def string(self):
        n = struct.unpack(">H", self.take(2))[0]
        return bytes(self.take(n))
    def length(self):
        n = self.i32()
        require(n >= 0, "negative_nbt_length")
        return n
    def tick(self, depth, count=1):
        self.nodes += count
        require(depth <= MAX_DEPTH and self.nodes <= MAX_NODES, "nbt_structure_limit")
    def compound(self, depth):
        while True:
            t = self.u8()
            if t == 0:
                return
            self.tick(depth)
            require(1 <= t <= 12, "unknown_nbt_tag")
            yield t, self.string()
    def skip(self, t, depth):
        self.tick(depth)
        fixed = {1:1,2:2,3:4,4:8,5:4,6:8}
        if t in fixed:
            self.take(fixed[t])
        elif t in (7,11,12):
            unit = {7:1,11:4,12:8}[t]
            self.take(self.length()*unit)
        elif t == 8:
            self.string()
        elif t == 9:
            item = self.u8()
            n = self.length()
            require((item == 0 and n == 0) or 1 <= item <= 12, "invalid_list_type")
            if item in fixed:
                self.take(n*fixed[item])
            else:
                # Even an empty compound item needs one byte.
                require(n <= MAX_NODES and n <= len(self.data)-self.pos, "nbt_structure_limit")
                for _ in range(n):
                    self.skip(item, depth+1)
        elif t == 10:
            for typ, name in self.compound(depth+1):
                self.skip(typ, depth+1)
        else:
            raise ProbeError("unknown_nbt_tag")

def id_ok(name):
    return isinstance(name, str) and 0 < len(name) <= 256 and RESOURCE.fullmatch(name) is not None

def properties(r):
    """Preserve bounded string-valued block-state properties, including unknowns."""
    out = {}
    for typ, field in r.compound(6):
        require(typ == 8 and len(out) < 64 and 0 < len(field) <= 256,
                "invalid_block_state_property")
        value = r.string()
        require(len(value) <= 256, "invalid_block_state_property")
        try:
            key, val = field.decode("utf-8"), value.decode("utf-8")
        except UnicodeError:
            raise ProbeError("invalid_block_state_property")
        require(key not in out, "duplicate_block_state_property")
        out[key] = val
    return out

def palette(r):
    require(r.u8() == 10, "invalid_palette_type")
    count = r.length()
    require(1 <= count <= 4096, "invalid_palette_size")
    out = []
    for _ in range(count):
        name = props = None
        for typ, field in r.compound(5):
            if field == b"Name":
                require(typ == 8 and name is None, "invalid_palette_name")
                b = r.string()
                try:
                    name = b.decode("ascii")
                except UnicodeError:
                    raise ProbeError("invalid_palette_name")
                require(id_ok(name), "invalid_palette_name")
            elif field == b"Properties":
                require(typ == 10 and props is None, "invalid_properties_tag")
                props = properties(r)
            else:
                r.skip(typ, 6)
        require(name is not None, "missing_palette_name")
        out.append({"id": name, "properties": props if props is not None else {}})
    return out

class BlockStates:
    def __init__(self, entries, words):
        self.entries = entries
        names = self.names = [p["id"] for p in entries]
        self.bits = max(4, (len(names)-1).bit_length())
        self.per = 64 // self.bits
        self.mask = (1 << self.bits)-1
        if len(names) == 1 and (words is None or len(words) == 0):
            self.words = None
        else:
            require(words is not None and len(words) == 8*((4096+self.per-1)//self.per),
                    "incorrect_state_array_size")
            self.words = tuple(v[0] for v in struct.iter_unpack(">Q", words))
            # Never trust any invalid palette index, including unqueried cells.
            left = 4096
            for word in self.words:
                for _ in range(min(left, self.per)):
                    require(word & self.mask < len(names), "invalid_palette_index")
                    word >>= self.bits
                left -= self.per
    def index_at(self, i):
        if self.words is None:
            return 0
        return (self.words[i//self.per] >> (self.bits*(i % self.per))) & self.mask
    def at(self, x, y, z):
        i = (y % 16)*256 + (z % 16)*16 + (x % 16)
        return self.names[self.index_at(i)]
    def add_counts(self, counts):
        if self.words is None:
            name = self.names[0]
            if name in counts:
                counts[name] += 4096
            return
        # A name can be repeated for distinct states/properties.
        per_index = [0] * len(self.names)
        remain = 4096
        for word in self.words:
            n = min(remain, self.per)
            for _ in range(n):
                per_index[word & self.mask] += 1
                word >>= self.bits
            remain -= n
        for name,n in zip(self.names,per_index):
            if name in counts:
                counts[name] += n

def block_states(r):
    names = words = None
    data_seen = False
    for typ,name in r.compound(4):
        if name == b"palette":
            require(typ == 9 and names is None, "invalid_palette_tag")
            names = palette(r)
        elif name == b"data":
            require(typ == 12 and not data_seen, "invalid_state_data_tag")
            data_seen = True
            n = r.length()
            # 4096 entries, even one per long would not exceed 4096 words.
            require(n <= 4096, "state_data_limit")
            words = r.take(n*8)
        else:
            r.skip(typ,5)
    require(names is not None, "missing_palette")
    return BlockStates(names, words)

def sections(r):
    item = r.u8()
    n = r.length()
    require(item == 10 or (item == 0 and n == 0), "invalid_sections_type")
    require(n <= MAX_SECTIONS, "sections_limit")
    out = {}
    for _ in range(n):
        y = blocks = None
        for typ,name in r.compound(3):
            if name == b"Y":
                require(typ == 1 and y is None, "invalid_section_y")
                y = r.i8()
            elif name == b"block_states":
                require(typ == 10 and blocks is None, "invalid_block_states_tag")
                blocks = block_states(r)
            else:
                r.skip(typ,4)
        require(y is not None and y not in out, "missing_or_duplicate_section_y")
        out[y] = blocks  # light/biome-only sections explicitly have no block payload
    return out

def parse_chunk(data, cx, cz):
    r = Reader(data)
    require(r.u8() == 10, "invalid_nbt_root")
    r.string()
    out = None
    coords = {}
    for typ,name in r.compound(1):
        if name == b"sections":
            require(typ == 9 and out is None, "invalid_sections_tag")
            out = sections(r)
        elif name in (b"xPos",b"zPos"):
            require(typ == 3 and name not in coords, "invalid_chunk_coordinates")
            coords[name] = r.i32()
        else:
            r.skip(typ,2)
    require(r.pos == len(r.data), "trailing_nbt")
    require(coords == {b"xPos":cx,b"zPos":cz}, "chunk_coordinate_mismatch")
    require(out is not None, "modern_sections_required")
    return out

def probe(source, positions, names=()):
    require(0 < len(positions) <= MAX_QUERIES, "query_limit")
    require(len(names) <= MAX_COUNTS and all(id_ok(name) for name in names), "count_limit_or_invalid_id")
    groups = defaultdict(list)
    for i,(x,y,z) in enumerate(positions):
        require(all(isinstance(c,int) and -(1<<31) <= c < (1<<31) for c in (x,y,z)), "coordinate_limit")
        groups[(x//16,z//16)].append((i,x,y,z))
    answers = [None] * len(positions)
    counts = dict.fromkeys(names,0)
    decoded = blocks_sections = 0
    failed = 0
    source = Path(source)
    for (cx,cz), points in groups.items():
        path = source if source.suffix == ".mca" else source / f"r.{cx//32}.{cz//32}.mca"
        try:
            sections_map = parse_chunk(read_region(path,cx,cz),cx,cz)
        except ProbeError as e:
            failed += 1
            for i,x,y,z in points:
                answers[i] = {"position":[x,y,z],"error":e.code}
            continue
        decoded += 1
        for section in sections_map.values():
            if section is not None:
                blocks_sections += 1
                if counts:
                    section.add_counts(counts)
        for i,x,y,z in points:
            section = sections_map.get(y//16)
            if section is None:
                answers[i] = {"position":[x,y,z],"error":"missing_section_block_states"}
            else:
                answers[i] = {"position":[x,y,z],"id":section.at(x,y,z)}
    return {"schema_version":1, "queries":answers, "counts":counts,
            "coverage":{"decoded_chunks":decoded,"failed_chunks":failed,
                        "sections_with_block_states":blocks_sections,
                        "counted_cells":4096*blocks_sections if counts else 0},
            "count_scope":"block-state cells in decoded requested chunks only; properties ignored"}

def export_section(source, position):
    """Explicit local-only one-section extraction. Position is a block coordinate."""
    x,y,z = position
    require(all(isinstance(c,int) and -(1<<31) <= c < (1<<31) for c in position), "coordinate_limit")
    cx,sy,cz = x//16,y//16,z//16
    source = Path(source)
    path = source if source.suffix == ".mca" else source / f"r.{cx//32}.{cz//32}.mca"
    data = parse_chunk(read_region(path,cx,cz),cx,cz).get(sy)
    require(data is not None, "missing_section_block_states")
    return {"schema_version":1,"origin":[cx*16,sy*16,cz*16],
            "dimensions":[16,16,16],"order":"x-fastest,z-next,y-last",
            "palette":data.entries,"states":[data.index_at(i) for i in range(4096)],
            "properties_preserved":True}

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("source", type=Path, help="local region directory or matching r.X.Z.mca")
    mode = p.add_mutually_exclusive_group(required=True)
    mode.add_argument("--block", type=int, nargs=3, metavar=("X","Y","Z"), action="append")
    mode.add_argument("--section", type=int, nargs=3, metavar=("X","Y","Z"),
                      help="explicit local-only one saved 16³ block-state section")
    p.add_argument("--count", action="append", default=[], metavar="ID")
    a = p.parse_args()
    try:
        if a.section is not None:
            require(not a.count, "count_requires_block_mode")
            result = export_section(a.source,a.section)
            print(json.dumps(result,ensure_ascii=True,separators=(",",":")))
            return 0
        result = probe(a.source,a.block,a.count)
        print(json.dumps(result,ensure_ascii=True,indent=2))
        return 2 if any("error" in q for q in result["queries"]) else 0
    except ProbeError as e:
        print(json.dumps({"error":e.code}))
        return 2

if __name__ == "__main__":
    raise SystemExit(main())
