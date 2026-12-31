# Original Rust voxel launcher preview 0.11.0

Six selectable original construction materials using the existing game
controller, world layout and renderer. The default is unchanged; the UI
confirms selection via native getter and preserves pending placement order.
A selection request must come from the exact current game EGL context.
Original VXL1 saves are unchanged; typed world-slot and water-grid work
remain separate source prototypes, not live game behavior.

Private signed APK 631,399 B:
SHA-256 `f24977dd02be3177f780ca94f7110a70bc4aedd5ddf4e2015377d10865f4d892`.
Native 521,432 B:
SHA-256 `e81adf9220d66f4753e3de050f54e6d5c2dc03cbf56b87d2414c004f4985d4a4`.
Original signer `d7675c29f28d59e09f9185dcc945882fb328ae78d8f37bca4d4186fcf992a2e6`;
source commit `2558e68429e42c42e8bc8653d5b9e2fc4327544b`.
VersionCode 11, min29/target35, 15 JNI exports, four 16 KiB ELF load
segments, aligned ZIP, no permissions, only launcher exported. Native
file growth 3,064 B (+0.591% vs 0.10), not runtime memory use.

100,000 immutable-baseline replay steps bitwise identical, 1,672 save
comparisons, 2,887 placements, 6,824 removals. Actual host EGL/JNI context
and six valid/54 invalid IDs, 24 Rust tests, Java material 173 assertions
and 20,000 concurrent epochs, all previous contract categories pass.
Independent exact-package verification. See
[creative materials regression notes](creative-material-qa/README.md).
[Android emulator limitation](ANDROID-LIFECYCLE-EMULATOR.md): no APK
installed/launched in either software-emulator attempt, no physical phone
test, no whole-game FPS or Java modpack claim.
