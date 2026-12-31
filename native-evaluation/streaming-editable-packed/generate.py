#!/usr/bin/env python3
"""Pin reviewed float/packed renderer; add identical resource metrics only."""
from pathlib import Path
import hashlib
h=Path(__file__).resolve().parent
pins={'../streaming-playable-host/mesh.rs': '5416ae1571b3b1ebef7ceb8c245c158d9a75ac8895d2b840a891553134fa7e67', '../streaming-playable-host/renderer.rs': '743a7dc5d3fb4751092c5086f12ebb32967e55fce93f5cb3e53e6e6001f93415', '../streaming-playable-host/gl_common.rs': '330b2bb0b74525bb8a0949e8d9614219a187aee9ecf0d3e666966bc409c75e77', '../compact-streaming-vertices/compact_mesh.rs': '19b4468a0e6e65e5b9ce4f9ea31ed051f39fa13b40f68664579cf6977100076a', '../compact-streaming-vertices/compact_renderer.rs': 'eaf97c008e41559a77d23693c296c6c239518b42bb22419e9f77dae1962b8107', '../compact-streaming-vertices/compact_gl.rs': 'afd1274ae59cb6f1903ce93976a3b19e7282a6afbf0a8510af4b8c1c7dbb89ce', '../streaming-edit-durable/modules.rs': '87301c7ee2b6b7dac32b4d968d6f355141155548e36969816042a1003923f5db', '../streaming-edit-durable/section_play.rs': 'ffbac44fd6f37c23aad88076f675767ec04946277859babe5f40433589725b94', '../streaming-edit-durable/durable.rs': '8fd81d3a468f1939b1bfed72e27b8b6fde4861b82b15c75d807077b0d697e6bf', '../streaming-edit-bridge/controller.rs': 'c57564e82e56422dbfc7c8b3e2ba2a0928b14e72889b49831302a79e1006613d', '../streaming-edit-bridge/generator.rs': 'bdb491296c7024bb12cfd60d3e14f34d82c1fadd52a0765e9573efc90ff4e39f', '../streaming-edit-bridge/generator_exact.rs': 'ace18d7eec4cabc7ec406877aae5854759418614d000a6858e2767f1fdd1c94e'}
for rel,d in pins.items():
    assert hashlib.sha256((h/rel).read_bytes()).hexdigest()==d,rel
def change(s,a,b):
    assert s.count(a)==1,a
    return s.replace(a,b)
for name,src,palette in [
 ('float','../streaming-playable-host/renderer.rs',0),
 ('packed','../compact-streaming-vertices/compact_renderer.rs',48*3*4),
]:
    s=(h/src).read_text()
    if name=='float':
        s=change(s,'include!("gl_common.rs");','include!("../streaming-playable-host/gl_common.rs");')
        s=change(s,'pub scratch_backing_bytes:usize,','pub scratch_backing_bytes:usize,\n    pub peak_gpu_with_old_and_incoming:usize,pub peak_scratch_backing:usize,pub palette_uniform_source_bytes:usize,')
    else:
        s=change(s,'include!("compact_gl.rs");','include!("../compact-streaming-vertices/compact_gl.rs");')
    s=change(s,'_thread:std::marker::PhantomData<std::rc::Rc<()>>,','peak_gpu_with_old_and_incoming:usize,peak_scratch_backing:usize,\n    _thread:std::marker::PhantomData<std::rc::Rc<()>>,')
    s=change(s,'scratch:Vec::new(),_thread','scratch:Vec::new(),peak_gpu_with_old_and_incoming:0,peak_scratch_backing:0,_thread')
    s=change(s,'scratch_backing_bytes:self.scratch.capacity()*STRIDE}','scratch_backing_bytes:self.scratch.capacity()*STRIDE,peak_gpu_with_old_and_incoming:self.peak_gpu_with_old_and_incoming,peak_scratch_backing:self.peak_scratch_backing,palette_uniform_source_bytes:'+str(palette)+'}')
    # At this successful mesh build before upload, count currently retained
    # cache+old transient+incoming data. No inference about driver deferred
    # deletion or actual memory; old cache pruning done by original code.
    s=change(s,'let bytes=self.scratch.len()*STRIDE;','let bytes=self.scratch.len()*STRIDE;\n            self.peak_scratch_backing=self.peak_scratch_backing.max(self.scratch.capacity()*STRIDE);\n            self.peak_gpu_with_old_and_incoming=self.peak_gpu_with_old_and_incoming.max(self.cached_bytes+self.transient.bytes()+bytes);')
    (h/('renderer_'+name+'.rs')).write_text('// Generated from exact reviewed renderer with only logical peak instrumentation.\n'+s)
