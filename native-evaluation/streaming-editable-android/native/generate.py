#!/usr/bin/env python3
"""Verify exact frozen durable source, attach Android-specific child."""
from pathlib import Path
import hashlib
h=Path(__file__).resolve().parent
d=h.parent.parent/'streaming-edit-durable'
pins={'section_play.rs': 'ffbac44fd6f37c23aad88076f675767ec04946277859babe5f40433589725b94', 'durable.rs': '8fd81d3a468f1939b1bfed72e27b8b6fde4861b82b15c75d807077b0d697e6bf', 'modules.rs': '87301c7ee2b6b7dac32b4d968d6f355141155548e36969816042a1003923f5db', 'recovery.rs': 'a4db1c60f1bc4c34fd4fb36f26f311fcdc96f24bcb6daaf810b0862d9e104888'}
for name,expected in pins.items():
 assert hashlib.sha256((d/name).read_bytes()).hexdigest()==expected,name
# Generated only: adjust include paths for new physical source tree.
s=(d/'section_play.rs').read_text()
s=s.replace('../streaming-edit-bridge/bridge_tests.rs','../../streaming-edit-bridge/bridge_tests.rs')
(h/'section_play.rs').write_text(s)
s=(d/'durable.rs').read_text()
s=s.replace('path="recovery.rs"','path="../../streaming-edit-durable/recovery.rs"')
# Actual durable tests are re-run unchanged as separate crate in prior proof.
s=s.replace('#[cfg(test)]#[path="durable_tests.rs"]mod tests;','')
s+='\n#[path="android.rs"]pub mod android;\n'
(h/'durable.rs').write_text(s)
s=(d/'modules.rs').read_text()
s=s.replace('path="../','path="../../')
(h/'modules.rs').write_text(s)
