cmake_minimum_required(VERSION 3.22.1)
project(opencore_native C)

set(CMAKE_C_STANDARD 11)
set(CMAKE_C_STANDARD_REQUIRED ON)

# Android 15+ 16 KB page-size devices require ELF PT_LOAD alignment >= 16 KB.
add_link_options("-Wl,-z,max-page-size=16384")

add_library(opencore_bridge SHARED
    jni_bridge.c
    jvm_launcher.c
    surface_bridge.c
    input_bridge.c
    egl_glfw_bridge.c
)
target_compile_options(opencore_bridge PRIVATE -Wall -Wextra -Werror)
target_link_libraries(opencore_bridge android EGL GLESv3 log dl)

# Clean-room compatibility ABI entry for external Android LWJGL3 runtime packs
# (forwards strictly to opencore_bridge; zero third-party source).
add_library(pojavexec SHARED glfw_compat.c)
target_compile_options(pojavexec PRIVATE -Wall -Wextra -Werror)
target_link_libraries(pojavexec opencore_bridge log)

# Minecraft's NarratorLinux resolves these symbols by library name via JNA.
# Both names are provided by our own clean-room 4-symbol shim (no Flite source).
add_library(flite SHARED tts_bridge.c)
target_compile_options(flite PRIVATE -Wall -Wextra -Werror)
target_link_libraries(flite log)

add_library(fliteWrapper SHARED tts_bridge.c)
target_compile_options(fliteWrapper PRIVATE -Wall -Wextra -Werror)
target_link_libraries(fliteWrapper log)

add_library(flite_cmu_us_kal16 SHARED tts_bridge.c)
target_compile_options(flite_cmu_us_kal16 PRIVATE -Wall -Wextra -Werror)
target_link_libraries(flite_cmu_us_kal16 log)
