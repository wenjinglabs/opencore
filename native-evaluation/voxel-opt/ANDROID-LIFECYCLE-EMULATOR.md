# Android lifecycle smoke: attempted, not completed

During the isolated Dot-cloud development sprint, we attempted to validate
source-derived Android x86_64 emulator-only versions 0.8.0 and 0.9.0, including
in-place update of a test world, same-package save preservation and the
backup picker cancellation path. This was not a physical ARM64 device test.

The cloud host has no KVM or Binder device. Official Android Emulator 37.3.10,
platform-tools 37.0.3, AOSP API35 x86_64 system image and matching Rust 1.97
x86_64 Android standard library were obtained through checked official
metadata. The emulator's actual runtime help states TCG software CPU
emulation is unsupported; a documented debug software mode still runs.
No privileged kernel/container workaround was attempted.

Both source-derived x86_64 APKs compiled with the official NDK API29
toolchain. They use a separate ephemeral emulator-only signing key and
debuggable test manifest; they are not the delivered ARM64 release artifacts.
Same lab package, monotonic versionCode8→9, x86_64 ABI and signature
verified. No real user signing key or account was used in the emulator.

Two bounded headless software-emulator boots were attempted:
- First cold boot: approximately 600.62 seconds, ADB online at ~403s,
  Android zygote/boot animation started. Framework ActivityManager not
  registered, sys.boot_completed remained empty.
- Normal no-wipe reattempt preserving only explicitly created isolated AVD:
  approximately 602.47 seconds; earlier initialization was faster, ADB
  online, SwiftShader OpenGL ES3 and zygote present, but framework still
  not ready and sys.boot_completed remained empty.

Both processes were stopped. **No APK was installed or launched in either
attempt.** The planned previous-APK edit/save/export → install update
without uninstall → continue/reopen/cancel backup picker smoke remains
unverified. Do not treat a passing APK signature/ABI check as proof of
Android upgrade data preservation. No physical phone FPS, thermal, battery,
or Android document-provider behavior measured here.

Official reference: [Android Emulator command-line options](https://developer.android.com/studio/run/emulator-commandline).
Current binary behavior controls over potentially older documentation.

Host Rust, Java/JNI, actual Mesa EGL, strict native save roundtrips and ARM64
cross-build evidence remain valid for their stated scope. A future suitable
Android runtime should prioritize the above in-place update test first,
with matching signer and never uninstalling a user's existing installation
to bypass a signature mismatch.
