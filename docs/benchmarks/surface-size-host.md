# Coherent surface dimensions on the GLFW and SDL frame paths

The Android surface size is a pair. On baseline f1f2e50, GLFW's
`glfwPollEvents` and `glfwSwapBuffers` each synchronize the logical window
dimensions using two independent surface-mutex acquisitions. SDL's
`SDL_GL_SwapWindow` does likewise. A resize/detach between the two calls can
publish an old width with a new height and cause a spurious resize callback.
This is independent of the existing lock-free generation readiness check
described in [surface-wait-host.md](surface-wait-host.md).

The paired query computes both logical dimensions under one existing mutex,
using the existing scaling/rounding rule; it takes no Android window reference.
The old scalar exports are retained. Both GLFW entry points still check their
pending callbacks: polling and swapping have not been merged or reordered.
The SDL null-window swap no longer queries unused dimensions; a null-window
size getter still falls back to 1280×720 only when a surface isn't available.

## Host checks (not performance timings)

On Linux x86-64/GCC, the test instruments real surface-mutex calls and can inject
one resize immediately after an unlock. The transition from **1441×811** to
**541×961** deterministically produced **1441×961** using the old two scalar
calls. The paired call returned the whole prior pair, followed by the whole
new pair on the next call. A stable pair query used **one mutex acquisition
instead of two**. When both GLFW poll and swap run once, the two size queries
therefore use two acquisitions combined rather than four; this is not the lock
count for the entire frame.

- 40,000 alternating resize/detach publications with two reader threads:
  each reader checked at least 40,000 pairs; only old, new or detached
  dimensions were accepted. Scaled rounding, optional outputs and unchanged
  native-window reference ownership were also checked.
- Existing surface-wait lifecycle, real pthread wake/timeout and concurrent
  publication regressions passed unchanged.
- Production GLFW/SDL shim integration with host EGL/window and empty-input stand-ins:
  getters did not consume pending callbacks; window and framebuffer callbacks
  fired exactly once per new size on swap or poll. After detach the last window size
  was retained, and the null SDL getter returned 1280×720.

Run on Linux with GCC, a JDK with JNI headers, and the Khronos EGL/Vulkan
development headers (standard include path or `C_INCLUDE_PATH`):

```sh
python3 -B scripts/check_surface_size_host.py
# Without EGL/Vulkan headers: surface/concurrency tests only
python3 -B scripts/check_surface_size_host.py --surface-only
```

These checks count locks and verify behavior. They do not run OpenGL, Minecraft
or Android, compare FPS, or measure ARM instruction latency. A real-device
follow-up should compare frame times and check rotation/background/restore and
touch coordinates with the same shaders, resolution and driver.

## Android ARM64 cross-build (compile/link/disassembly, no device)

Built the three production DSOs with the official Google NDK r27
(27.0.12077973, Android clang 18.0.1, Linux x86-64 archive SHA-256
`2f17eb8bcbfdc40201c0b36e9a70826fcd2524ab7a2a235e2c71186c302da1dc`),
Android API 29, `-O2 -Wall -Wextra -Werror`, `--no-undefined`, and 16 KiB
maximum page size. The bridge exports the new query **and** both old getters;
both shim ELFs import the new symbol and declare the bridge as a dependency.
All 12 PT_LOAD segments across the three DSOs have `p_align=0x4000`. Four
existing executables (sdl_clock, input_burst, display_rate, controller_abi)
also cross-linked. Disassembly showed one call to the paired query in each
of GLFW's sync_window_size and SDL_GL_SwapWindow. The helper contained one
mutex lock and one tail branch to unlock; opencore_surface_wait still used
LDAR followed by CBNZ bypassing the lock. No AArch64 runtime or APK packaging
test was performed.

To repeat the manual CMake-equivalent check from the repository root
(Linux/Bash, `ANDROID_NDK_HOME` set to the NDK directory):

```bash
set -eu
B="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
O="$(mktemp -d)"
F=(--target=aarch64-linux-android29 -std=gnu11 -O2 -fPIC -Wall -Wextra -Werror -Inative)
L=(-shared -Wl,--no-undefined -Wl,-z,max-page-size=16384)
"$B/clang" "${F[@]}" "${L[@]}" -Wl,-soname,libopencore_bridge.so \
  native/{jni_bridge,jvm_launcher,surface_bridge,egl_glfw_bridge,input_bridge,gamepads}.c \
  -landroid -lEGL -lGLESv3 -llog -ldl -o "$O/libopencore_bridge.so"
"$B/clang" "${F[@]}" "${L[@]}" -Wl,-soname,libopencore_glfw.so \
  native/{opencore_glfw,gamepads_glfw}.c -L"$O" -lopencore_bridge -lEGL -ldl -llog -o "$O/libopencore_glfw.so"
"$B/clang" "${F[@]}" "${L[@]}" -Wl,-soname,libopencore_sdl.so \
  native/{opencore_sdl,opencore_sdl_stubs,gamepads_sdl}.c -L"$O" -lopencore_bridge -lEGL -lGLESv3 -ldl -llog -o "$O/libopencore_sdl.so"
for t in sdl_clock input_burst display_rate controller_abi; do
  "$B/clang" "${F[@]}" -Wl,-z,max-page-size=16384 "native/tests/$t.c" \
    -L"$O" -lopencore_glfw -lopencore_sdl -lopencore_bridge -o "$O/$t"
done
for so in "$O"/*.so; do readelf -lWd --dyn-syms "$so"; done
"$B/llvm-objdump" -d --disassemble-symbols=opencore_surface_size,opencore_surface_wait "$O/libopencore_bridge.so"
"$B/llvm-objdump" -d --disassemble-symbols=sync_window_size "$O/libopencore_glfw.so"
"$B/llvm-objdump" -d --disassemble-symbols=SDL_GL_SwapWindow "$O/libopencore_sdl.so"
```

As the new GLFW/SDL shims import the new bridge symbol, ship all three
native DSOs from the same AAR build; do not swap a new shim into an old
bridge installation independently. Existing scalar bridge exports are kept.
