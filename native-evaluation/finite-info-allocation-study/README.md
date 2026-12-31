# Isolated selected .26 Java immutable Info256 transfer experiment (WIP)

Source-only. Same actual pinned F256 binder/native closure as .25; prior
first-key F was rejected and **neither this A nor B uses F**. Goal quantify
actual Java allocation of fresh JNI result + mandatory immutable snapshot;
checked(raw,lease) remains defensive-copy for all arbitrary or fake input.
Candidate takes only an array freshly allocated by actual selected native
JNI NewLongArray/SetLongArrayRegion, never accepts a caller array into the
transfer. NativeRead is private-constructed, exact lease/same thread,
single-use; owns fresh result until consumed under the same route
synchronization/authorization and full strict validation; no array escapes.
No pooling/reuse/current-authority shortcut and no native ABI or behavior
changes. Source route still distinguishes missing raw/null vs present
invalid, retains actual native call count/exception semantics, raw/fake
interface unchanged. No production/default changes.
