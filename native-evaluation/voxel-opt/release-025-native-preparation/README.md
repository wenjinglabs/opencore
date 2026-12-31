# WIP isolated .25 F256 native integration preparation (source-only)

The previous .24 native Core was recovered exactly from the authorized
Library ZIP, SHA-256 7cbdb3dc… and shipped preview 8fc74158… old100.
Its 272 native source leaves exactly match the old frozen manifest. The
cloud scratch reset removed unpublished intermediate build artifacts;
they will be rebuilt from exact source, not treated as retained binaries.

prepare.py takes that exact extracted .24 Core source directory and
an empty external scratch destination, plus common or separate. It
checks every old native leaf and exact frozen F256 three manifests;
copies 41 additional bounded source leaves (313 total), changes only
the staged native builder and JNI export map, appends exact26 finite
JNI names and retains previous100 byte-for-byte. Both static closure
variants and exact export set are recorded. No production edits, APK,
signing, native link or performance/compatibility claim yet.

Common variant compiles the previously audited D224/F256 shared52
engine crate (same original controller/renderer, separate exact
per-route native states). The previous RO3D stays separately compiled
because the attempted RO3D+D224 common layout showed cold/tail
regressions. Separate control retains every old100 archive and adds
one F256 archive. Actual full ARM/host regression and paired code-path
measurements are still pending. Shared process mode gate/UI already
separately reviewed, but no new Activity integrated from this WIP.
