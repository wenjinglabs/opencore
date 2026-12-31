#!/usr/bin/env python3
"""Static check of QA signed-output key contract, no QA gate execution."""
import ast,hashlib,importlib.util,json
from pathlib import Path
h=Path(__file__).resolve().parent;qp=h.parent/'release-025-next-package/gate.py';raw=qp.read_bytes();tree=ast.parse(raw)
functions={x.name:x for x in tree.body if isinstance(x,ast.FunctionDef)}
signed=[x for x in ast.walk(functions['signed'])if isinstance(x,ast.Return)]
assert len(signed)==1 and isinstance(signed[0].value,ast.Dict)
base={x.value for x in signed[0].value.keys if isinstance(x,ast.Constant)and isinstance(x.value,str)}
bindings=[x for x in ast.walk(functions['review_binding'])if isinstance(x,ast.Return)]
assert len(bindings)==1 and isinstance(bindings[0].value,ast.Dict)
literal={x.value for x in bindings[0].value.keys if isinstance(x,ast.Constant)and isinstance(x.value,str)}
comps=[x for x in ast.walk(bindings[0].value)if isinstance(x,ast.DictComp)]
assert len(comps)==1 and len(comps[0].generators)==1 and isinstance(comps[0].generators[0].iter,ast.Tuple)
derived={x.value for x in comps[0].generators[0].iter.elts};add=literal|derived
assert len(add)==13 and len(base)==21 and not base&add
spec=importlib.util.spec_from_file_location('core',h/'assemble.py');core=importlib.util.module_from_spec(spec);spec.loader.exec_module(core)
assert core.AUDIT_KEYS==base|add
print(json.dumps({'status':'pass','scope':'static_signed_output_key_contract_only','qa_gate_source_sha256':hashlib.sha256(raw).hexdigest(),'base_keys':len(base),'review_binding_keys':sorted(add),'exact_total_keys':len(base|add)},sort_keys=True))
