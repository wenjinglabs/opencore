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

# Clean-room Android GLFW C API layer for official LWJGL runtime jars
# (implements standard GLFW C ABI on top of opencore_bridge).
add_library(opencore_glfw SHARED opencore_glfw.c opencore_glfw_stubs.c)
target_include_directories(opencore_glfw PRIVATE ${CMAKE_CURRENT_SOURCE_DIR})
target_compile_options(opencore_glfw PRIVATE -Wall -Wextra -Werror)
set_source_files_properties(opencore_glfw_stubs.c PROPERTIES COMPILE_OPTIONS "-Wno-unused-parameter")
target_link_libraries(opencore_glfw opencore_bridge EGL dl log)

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
