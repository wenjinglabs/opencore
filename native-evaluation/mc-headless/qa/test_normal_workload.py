#!/usr/bin/env python3
"""Authored synthetic parser/occupancy/face and aggregate mutation tests.
No official JAR, world generation, network access or fake actual reports.
"""
import copy,gzip,os,random,struct,tempfile,unittest,sys
from pathlib import Path
HERE=Path(__file__).resolve().parent;sys.path.insert(0,str(HERE.parent))
import normal_world_workload as w
from anvil_probe import BlockStates,ProbeError,read_region
from verify_normal_workload import check_workload
from dominant_palette_aggregate import dominant_count,bucket

def sn(v):b=v.encode();return struct.pack('>H',len(b))+b
def tag(t,k,v):return bytes([t])+sn(k)+v
def comp(*tags):return b''.join(tags)+b'\0'
def i(v):return struct.pack('>i',v)
def long(v):return struct.pack('>q',v)
def root(*tags):return b'\x0a'+sn('')+comp(*tags)
def palette_payload(names):return b'\x0a'+i(len(names))+b''.join(comp(tag(8,'Name',sn(n)))for n in names)
def section_payload(y,blocks=None,blocklight=None,sky=None):
    t=[tag(1,'Y',struct.pack('>b',y))]
    if blocks is not None:t.append(tag(10,'block_states',blocks))
    if blocklight is not None:t.append(tag(7,'BlockLight',i(len(blocklight))+blocklight))
    if sky is not None:t.append(tag(7,'SkyLight',i(len(sky))+sky))
    return comp(*t)
def chunk(*secs):return root(tag(3,'DataVersion',i(4440)),tag(3,'xPos',i(0)),tag(3,'zPos',i(0)),tag(8,'Status',sn('minecraft:full')),tag(1,'isLightOn',b'\x01'),tag(9,'sections',b'\x0a'+i(len(secs))+b''.join(secs)))
def level(seed):
    bio=comp(tag(8,'type',sn('minecraft:multi_noise')),tag(8,'preset',sn('minecraft:overworld')));gen=comp(tag(8,'type',sn('minecraft:noise')),tag(8,'settings',sn('minecraft:overworld')),tag(10,'biome_source',bio));over=comp(tag(8,'type',sn('minecraft:overworld')),tag(10,'generator',gen));dims=comp(tag(10,'minecraft:overworld',over));g=comp(tag(4,'seed',long(seed)),tag(10,'dimensions',dims));return root(tag(10,'Data',comp(tag(10,'WorldGenSettings',g))))
def tickets(points):
    ts=[comp(tag(11,'chunk_pos',i(2)+i(x)+i(z)),tag(3,'level',i(31)),tag(8,'type',sn('minecraft:forced')))for x,z in points];return root(tag(3,'DataVersion',i(4440)),tag(10,'data',comp(tag(9,'tickets',b'\x0a'+i(len(ts))+b''.join(ts)))))

def brute(occ):
    out={k:{'interior_proxy_faces':0,'cross_section_proxy_faces':0,'unknown_boundary_other_neighbor_tests':0}for k in occ}
    for (cx,sy,cz),a in occ.items():
        q=out[(cx,sy,cz)]
        for y in range(16):
            for z in range(16):
                for x in range(16):
                    if not a[(y*16+z)*16+x]:continue
                    for dx,dy,dz in ((1,0,0),(-1,0,0),(0,1,0),(0,-1,0),(0,0,1),(0,0,-1)):
                        gx=x+dx;gy=y+dy;gz=z+dz;k=(cx+gx//16,sy+gy//16,cz+gz//16);b=occ.get(k)
                        if b is None:q['unknown_boundary_other_neighbor_tests']+=1
                        elif not b[((gy%16)*16+gz%16)*16+gx%16]:q['interior_proxy_faces'if k==(cx,sy,cz)else 'cross_section_proxy_faces']+=1
    return out
class Workload(unittest.TestCase):
    def test_known_air_not_renderability(self):
        names=['minecraft:cave_air','minecraft:void_air','minecraft:air','minecraft:water','minecraft:stone'];entries=[{'id':n,'properties':{}}for n in names]
        # Store only palette index0 across a nontrivial stored palette.
        b=BlockStates(entries,b'\0'*(256*8));o,m=w.occupancy_for(b);self.assertEqual(m['stored_palette_entries'],5);self.assertEqual(m['used_distinct_typed_states'],1);self.assertEqual(m['occupancy_class'],'known_air_only');self.assertEqual(m['known_air_cells'],4096);self.assertEqual(m['packed_state_long_bytes'],2048)
        # Pack index3 in every cell: water is "other", not claimed solid.
        raw=struct.pack('>Q',int('3'*16,16))*256;o,m=w.occupancy_for(BlockStates(entries,raw));self.assertEqual(m['other_typed_cells'],4096);self.assertEqual(m['occupancy_class'],'other_only');self.assertTrue(m['uniform_typed'])
        b=BlockStates([{'id':'minecraft:air','properties':{}}],None);o,m=w.occupancy_for(b);self.assertEqual(m['packed_state_long_bytes'],0)
    def test_face_proxy_independent_brute(self):
        rng=random.Random(521);occ={(0,0,0):bytes(rng.randrange(2)for _ in range(4096)),(1,0,0):bytes(rng.randrange(2)for _ in range(4096)),(0,1,0):bytes([1])*4096,(0,0,-1):bytes(4096)}
        self.assertEqual(w.face_proxy(occ),brute(occ));self.assertEqual(w.face_proxy({(0,0,0):bytes([1])*4096})[(0,0,0)],{'interior_proxy_faces':0,'cross_section_proxy_faces':0,'unknown_boundary_other_neighbor_tests':1536});self.assertEqual(w.face_proxy({(0,0,0):bytes([1])*4096,(1,0,0):bytes(4096)})[(0,0,0)]['cross_section_proxy_faces'],256)
    def test_measured_payload_and_light_absence(self):
        bs=comp(tag(9,'palette',palette_payload(['minecraft:air'])));a=section_payload(0,bs,blocklight=bytes(2048));b=section_payload(1,None,sky=bytes(2048));c=section_payload(2,bs);parts,flag=w.parse_measured_chunk(chunk(a,b,c),0,0);self.assertIs(flag,True);self.assertEqual(parts[0]['section_nbt_payload_bytes'],len(a));self.assertEqual(parts[0]['block_states_nbt_payload_bytes'],len(bs));self.assertTrue(parts[0]['block_light_present']);self.assertFalse(parts[0]['sky_light_present']);self.assertIsNone(parts[1]['blocks']);self.assertTrue(parts[1]['sky_light_present']);self.assertFalse(parts[2]['sky_light_present']);self.assertFalse(parts[2]['block_light_present'])
        for bad in (chunk(a,a),chunk(section_payload(0,bs,blocklight=bytes(2047))),chunk(a)[:-1],chunk(a)+b'\0'):
            with self.assertRaises(ProbeError):w.parse_measured_chunk(bad,0,0)
    def test_world_metadata_forced_grid_and_region_storage(self):
        with tempfile.TemporaryDirectory(prefix='synthetic-normal-metadata-')as tmp:
            rootp=Path(tmp);lp=rootp/'level.dat';tp=rootp/'chunks.dat';lp.write_bytes(gzip.compress(level(w.SEED)));tp.write_bytes(gzip.compress(tickets(w.GRID)));self.assertEqual(w.world_metadata(lp)['generator_type'],'minecraft:noise');self.assertEqual(w.forced_tickets(tp)['forced_ticket_count'],9)
            lp.write_bytes(gzip.compress(level(w.SEED+1)));tp.write_bytes(gzip.compress(tickets(list(w.GRID[:-1])+[w.GRID[0]])))
            with self.assertRaises(ProbeError):w.world_metadata(lp)
            with self.assertRaises(ProbeError):w.forced_tickets(tp)
            path=rootp/'r.0.0.mca';header=bytearray(8192);header[:4]=((2<<8)|1).to_bytes(4,'big');payload=b'authored synthetic';record=(len(payload)+1).to_bytes(4,'big')+b'\x03'+payload;path.write_bytes(bytes(header)+record+bytes(4096-len(record)));self.assertEqual(read_region(path,0,0),payload);self.assertEqual(w.region_storage(path,0,0),{'allocated_region_bytes':4096,'stored_chunk_payload_bytes':len(payload),'compression':3})
    def test_aggregate_independent_and_mutations(self):
        b=BlockStates([{'id':'minecraft:air','properties':{}}],None);o,m=w.occupancy_for(b);r={'build_height_section':True,'block_payload_present':True,'section_nbt_payload_bytes':100,'block_states_nbt_payload_bytes':50,'block_light_present':False,'sky_light_present':False,**m,**w.face_proxy({(0,0,0):o})[(0,0,0)]};missing={'build_height_section':True,'block_payload_present':False,'section_nbt_payload_bytes':2090,'block_states_nbt_payload_bytes':None,'block_light_present':False,'sky_light_present':True};secs=[r,missing];chunks=[{'allocated_region_bytes':4096,'stored_chunk_payload_bytes':100,'compression':2,'uncompressed_chunk_nbt_bytes':3000}for _ in range(9)];s=w.summarize(secs,chunks,[True]*9,214);meta={'seed':w.SEED,'generator_type':'minecraft:noise','generator_settings':'minecraft:overworld','biome_source_type':'minecraft:multi_noise','biome_source_preset':'minecraft:overworld','dimension_type':'minecraft:overworld'};proof={'world_generator':meta,'forced_ticket_proof':{'forced_ticket_count':9,'forced_grid_exact':True},'anonymized_section_records':secs,'anonymized_chunk_storage_records':chunks,'summary':s};self.assertEqual(check_workload(proof)['decoded_block_cells'],4096)
        for fn in (lambda x:x['summary'].update(known_air_cells=4095),lambda x:x['anonymized_section_records'][0].update(known_air_cells=True),lambda x:x['anonymized_section_records'][1].update(block_payload_present=True),lambda x:x['summary'].update(block_light_arrays_present=1),lambda x:x['anonymized_section_records'][0].update(unknown_boundary_other_neighbor_tests=1),lambda x:x['anonymized_chunk_storage_records'][0].update(stored_chunk_payload_bytes=5000)):
            bad=copy.deepcopy(proof);fn(bad)
            with self.assertRaises(ValueError):check_workload(bad)
    def test_dominant_count_combines_exact_duplicate_typed_states(self):
        es=[{'id':'minecraft:air','properties':{}},{'id':'minecraft:air','properties':{}},{'id':'minecraft:stone','properties':{}}]
        raw=struct.pack('>Q',int('1100222200001111',16))*256;b=BlockStates(es,raw)
        self.assertEqual(dominant_count(b),3072);self.assertEqual(bucket(3072),'3072-3583');self.assertEqual(bucket(4096),'4096')
    def test_guard_rejects_parent_namespace_without_exec(self):
        with self.assertRaises(w.Failure):w.namespace_guard(os.readlink('/proc/self/ns/net'),['/bin/false'])
if __name__=='__main__':unittest.main(verbosity=2)
