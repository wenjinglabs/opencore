#!/usr/bin/env python3
"""Integrate exact frozen bridge as-is with child trusted store adapter."""
from pathlib import Path
import hashlib
h=Path(__file__).resolve().parent
pins={
 '../streaming-edit-bridge/section_play.rs':'9f1e79dcee3fac1e301e1d6e6a68d33ae35ace608fd7f5a9bf4fae3817ab4bc4',
 '../streaming-edit-bridge/controller.rs':'c57564e82e56422dbfc7c8b3e2ba2a0928b14e72889b49831302a79e1006613d',
 '../streaming-edit-bridge/generator.rs':'bdb491296c7024bb12cfd60d3e14f34d82c1fadd52a0765e9573efc90ff4e39f',
 '../streaming-edit-bridge/generator_exact.rs':'ace18d7eec4cabc7ec406877aae5854759418614d000a6858e2767f1fdd1c94e',
 '../streaming-world-delta-store/src/store.rs':'e882cd0271fbec66e3f8e97043822fea1222f0af526705e6f416efa7ce7a2cab',
 '../streaming-world-delta-filesdir/src/lib.rs':'af8df721eaa01251a80bfe37fdcb9d6f5b8686ed2148535e7f031c815d584121',
 '../streaming-world-delta/delta.rs':'8b262a8c04313db30cb64659c6e2274cfc869a240cde0c186f35bba7193a6088',
 '../streaming-world-delta/prepared.rs':'d763ca0489fd14bf405443eb28ccfeb8a1795e4815a305baaa5b26e33692d0a2',
}
for path,d in pins.items():assert hashlib.sha256((h/path).read_bytes()).hexdigest()==d,path
s=(h/'../streaming-edit-bridge/section_play.rs').read_text()
assert s.count('#[path="bridge_tests.rs"]')==1
s=s.replace('#[path="bridge_tests.rs"]','#[path="../streaming-edit-bridge/bridge_tests.rs"]')
# Child module can invoke parent's private exact-readback acknowledgement;
# no public synthetic/unchecked clean bypass, no change to bridge code.
s+='\n#[path="durable.rs"]pub mod durable;\n'
(h/'section_play.rs').write_text('// Exact frozen bridge with private trusted durable child attached by generate.py.\n'+s)
