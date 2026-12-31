#!/usr/bin/env python3
"""Synthetic exact section/property mutations only; no game files used."""
import copy
import unittest
from verify_typed_section import validate,parse,TYPED_STATES,TYPED_SECTION_ORIGIN

def fixture():
    palette=[{"id":"minecraft:air","properties":{}}]
    states=[0]*4096
    origin=TYPED_SECTION_ORIGIN
    for p,b in TYPED_STATES:
        name,prop=parse(b);row={"id":name,"properties":dict(prop)}
        if row not in palette:palette.append(row)
        x,y,z=(p[i]-origin[i] for i in range(3));states[x+z*16+y*256]=palette.index(row)
    return dict(schema_version=1,origin=list(origin),dimensions=[16,16,16],order="x-fastest,z-next,y-last",palette=palette,states=states,properties_preserved=True)
class TypedSection(unittest.TestCase):
    def test_exact(self):
        out=validate(fixture());self.assertEqual(out['all_cells_verified'],4096);self.assertEqual(out['non_air_positions'],21);self.assertEqual(out['distinct_states'],13)
    def test_reject_mutation_preserving_block_id(self):
        for ident,key,value in [('minecraft:oak_log','axis','wrong'),('minecraft:grass_block','snowy','wrong'),
           ('minecraft:lever','powered','wrong'),('minecraft:oak_leaves','distance','wrong'),('minecraft:snow','layers','2')]:
            r=fixture();row=next(x for x in r['palette'] if x['id']==ident);row['properties'][key]=value
            with self.subTest(ident=ident),self.assertRaises(ValueError):validate(r)
    def test_reject_spatial_shuffle_even_same_counts(self):
        r=fixture();a=next(i for i,v in enumerate(r['states']) if v!=0);b=0
        r['states'][a],r['states'][b]=r['states'][b],r['states'][a]
        with self.assertRaises(ValueError):validate(r)
    def test_reject_schema_and_indices(self):
        mutations=[lambda r:r.update(origin=[0,80,0]),lambda r:r.update(properties_preserved=False),
            lambda r:r.update(dimensions=[16,15,16]),lambda r:r['states'].pop(),lambda r:r['states'].__setitem__(0,-1),
            lambda r:r['states'].__setitem__(0,True),lambda r:r['palette'][1].update(properties={'extra':'x'}),
            lambda r:r['states'].__setitem__(0,1)]
        for f in mutations:
            r=fixture();f(r)
            with self.assertRaises(ValueError):validate(r)
if __name__=='__main__':unittest.main(verbosity=2)
