"""Check pinned save/from-wire/mutation code is not textually changed by the resident patch."""
from pathlib import Path
a = Path("paletted.rs.orig").read_text()
b = Path("paletted.rs").read_text()
# Remove the one inserted helper and substitute the old constructor back.
added_start = b.index("/// Stop as soon as this section")
added_end = b.index("/// Words holding", added_start)
reduced = b[:added_start] + b[added_end:]
old_start = a.index("    pub fn from_values(")
old_end = a.index("    /// A container over a distinct", old_start)
new_start = reduced.index("    pub fn from_values(")
new_end = reduced.index("    /// A container over a distinct", new_start)
assert a == reduced[:new_start] + a[old_start:old_end] + reduced[new_end:]
print("Scope parity: apart from resident_ids and from_values, complete pinned module unchanged.")
