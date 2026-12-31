#!/usr/bin/env python3
"""Authored synthetic saved NBT cross-format and denial tests, no official data."""
import argparse,collections,struct,subprocess,tempfile,unittest
from pathlib import Path
import cross as c
from test_typed_import import region,packed_source
from test_nbt_oracle import state,block,sec,chunk,S

def e(name,**props):return {'id':name,'properties':props}
def nbt_entry(v):return state(v['id'].encode('ascii'),tuple((8,k.encode('ascii'),S(x.encode('ascii')))for k,x in reversed(list(v['properties'].items()))))
def build(palette,indices,y,cx,cz,absent=True):
    n=len(palette);bs=block(tuple(nbt_entry(x)for x in palette),None if n==1 else packed_source(n,indices));ss=(sec(y,bs),sec(y+1,None))if absent else (sec(y,bs),)
    return chunk(ss,x=cx,z=cz)
class Test(unittest.TestCase):
    def inspect(self,nbt,x,z):
        with tempfile.TemporaryDirectory()as d:
            p=Path(d)/f'r.{x//32}.{z//32}.mca';p.write_bytes(region(nbt,x,z));return c.inspect_chunk(self.atis,self.legacy,p,x,z)
    def test_all72_negative_boundaries_and_unused_identity(self):
        palette=c.all_v1();idx=[(i*17+i//72)%72 for i in range(4096)]
        # Original two duplicate exact keys + unsupported unused key remain
        # represented by ATIS local identity; legacy v1 only projects used
        # cells. Coordinates straddle negative region boundaries and extremes.
        p=palette+[palette[0],e('example:unused')];idx=[72 if v==0 and i%2 else v for i,v in enumerate(idx)]
        for x,z,y in [(-33,-32,-4),(-32,-33,-1),(-1,0,0),(0,-1,1),(-1875000,1874999,-128),(1874999,-1875000,126)]:
            out=self.inspect(build(p,idx,y,x,z),x,z)
            self.assertEqual(out['sections'],1);self.assertEqual(out['absent_payload_sections'],1);self.assertEqual(out['legacy_sections_roundtrip'],1);self.assertEqual(out['legacy_cells_roundtrip_exact'],4096);self.assertEqual(out['v2_exact_builtin_cells'],4096);self.assertEqual(out['unused_palette_entries'],1);self.assertEqual(out['stored_palette_entries'],74);self.assertEqual(out['local_palette_entries'],73)
    def test_mixed_unknown_and_invalid_legacy_properties(self):
        palette=[e('minecraft:air'),e('minecraft:grass_block',snowy='false'),e('minecraft:water',level='0'),e('example:air'),e('minecraft:grass_block'),e('minecraft:oak_log',axis='q'),e('minecraft:stone',extra='x'),e('minecraft:snow',layers='01'),e('minecraft:lever',face='wall',facing='north',powered='false'),e('example:multi',a='1',b='2',c='3',d='4')]
        idx=[i%len(palette)for i in range(4096)];out=self.inspect(build(palette,idx,-2,-65,-31),-65,-31);n=collections.Counter(idx)
        expected_reason={2:'unknown_id',3:'unknown_id',4:'property_keys',5:'property_value',6:'property_keys',7:'property_value',9:'property_keys'}
        self.assertEqual(out['legacy_sections_unsupported_refused'],1);self.assertEqual(out['legacy_cells_roundtrip_exact'],0);self.assertEqual(out['legacy_cells_rejection_indices_exact'],sum(n[i]for i in expected_reason));self.assertEqual(out['legacy_cells_supported_but_not_projected'],4096-sum(n[i]for i in expected_reason))
        for reason in set(expected_reason.values()):self.assertEqual(out['legacy_reject_'+reason],sum(n[i]for i,r in expected_reason.items()if r==reason))
        # Water 0 is exact v2 storage builtin while legacy72 refuses it;
        # this is not evidence of gameplay water behavior.
        self.assertEqual(out['v2_exact_builtin_cells'],sum(n[i]for i in (0,1,2,8)));self.assertEqual(out['v2_exact_unsupported_cells'],sum(n[i]for i in (3,4,5,6,7,9)))
    def test_printable_delimiter_identity_no_lossy_tsv_projection(self):
        palette=[e('minecraft:air'),{'id':'example:ambiguity','properties':{'a=b':'c'}},{'id':'example:ambiguity','properties':{'a':'b=c'}}];idx=[i%3 for i in range(4096)];out=self.inspect(build(palette,idx,-10,-64,31),-64,31)
        self.assertEqual(out['local_palette_entries'],3);self.assertEqual(out['legacy_sections_text_preflight_refused'],1);self.assertEqual(out['legacy_cells_not_attempted'],4096);self.assertEqual(out['legacy_cells_roundtrip_exact'],0);self.assertEqual(out['v2_exact_unsupported_cells'],sum(v!=0 for v in idx))
    def test_malformed_nbt_and_coordinate_negative_no_partial_native_output(self):
        x,z=-33,-1;air=nbt_entry(e('minecraft:air'));stone=nbt_entry(e('minecraft:stone'))
        badidx=[0]*4096;badidx[-1]=2
        wrong_index=chunk((sec(-4,block((air,stone),packed_source(2,badidx))),),x=x,z=z)
        dup_prop=state(b'minecraft:oak_log',((8,b'axis',S(b'x')),(8,b'axis',S(b'y'))))
        valid=build([e('minecraft:air')],[0]*4096,-4,x,z)
        cases=[(wrong_index,x,z),(chunk((sec(-4,block((dup_prop,))),),x=x,z=z),x,z),(valid[:-1],x,z),(valid+b'\0',x,z),(chunk((sec(-4,block((air,))),sec(-4,None)),x=x,z=z),x,z),(valid,x-1,z),(build([e('minecraft:air')],[0]*4096,0,1875000,0),1875000,0),(build([e('minecraft:air')],[0]*4096,0,-1875001,0),-1875001,0)]
        for n,(nbt,cx,cz) in enumerate(cases):
            with self.subTest(n=n),tempfile.TemporaryDirectory()as d:
                rx,rz=cx//32,cz//32;p=Path(d)/f'r.{rx}.{rz}.mca';p.write_bytes(region(nbt,cx,cz))
                got=subprocess.run([str(self.atis),'roundtrip',str(p),str(rx),str(rz),str(cx),str(cz)],capture_output=True,timeout=15)
                self.assertNotEqual(got.returncode,0);self.assertEqual(got.stdout,b'')
    def test_independent_oracle_detects_false_native_rejection_row(self):
        # Trusted checker rejecting a forged result, with no new actual CLI.
        from unittest.mock import patch
        import json
        p=[e('minecraft:air'),e('example:other')];idx=[0]*4096;idx[-1]=1
        class Source:
            entries=p
            def index_at(self,i):return idx[i]
        fixture=b'{"status":"unsupported","cells_rejected":1}\n4094\tunknown_id\n'
        with patch('cross.subprocess.run',return_value=subprocess.CompletedProcess(['fake'],2,fixture,b'')):
            with self.assertRaises(ValueError):c.legacy_section(Path('fake'),Source(),(-16,-64,-16))
        for line in (b'4095\tproperty_keys\n',b'4095\tunknown_id\n4095\tunknown_id\n',b'4095\tunknown_id\n0\tunknown_id\n'):
            with patch('cross.subprocess.run',return_value=subprocess.CompletedProcess(['fake'],2,b'{"status":"unsupported","cells_rejected":1}\n'+line,b'')):
                with self.assertRaises(ValueError):c.legacy_section(Path('fake'),Source(),(-16,-64,-16))
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--atis',type=Path,required=True);p.add_argument('--legacy',type=Path,required=True);a=p.parse_args();Test.atis=a.atis.resolve();Test.legacy=a.legacy.resolve()
    res=unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Test));print(__import__('json').dumps({'scope':'authored_synthetic_cross_format_saved_nbt_only','tests':res.testsRun,'passed':res.wasSuccessful(),'all72_supported_negative_boundary_cases':6,'mixed_legacy_refusal_cases':1,'lossless_delimiter_vs_legacy_refusal_cases':1,'malformed_native_zero_stdout_refusals':8,'forged_legacy_response_refusals':4,'native_gameplay_activated':False},sort_keys=True));return 0 if res.wasSuccessful()else 1
if __name__=='__main__':raise SystemExit(main())
