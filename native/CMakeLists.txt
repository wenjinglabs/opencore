cmake_minimum_required(VERSION 3.22.1)
project(opencore_native C)


# Experimental pre-VM size readiness only. Default OFF keeps the poll path.
option(OPENCORE_EXPERIMENTAL_SURFACE_READY "Wake JVM startup on a valid Surface width" OFF)

set(CMAKE_C_STANDARD 11)
set(CMAKE_C_STANDARD_REQUIRED ON)

# Android 15+ 16 KB page-size devices require ELF PT_LOAD alignment >= 16 KB.
add_link_options("-Wl,-z,max-page-size=16384")

# Compile-time OBJECT modules for the single runtime bridge library.
# Keeping one shared object at runtime avoids Android JNI load-order and APK
# size regressions while still enforcing per-module compilation boundaries.
function(opencore_bridge_object target)
    add_library(${target} OBJECT ${ARGN})
    target_include_directories(${target} PRIVATE ${CMAKE_CURRENT_SOURCE_DIR})
    target_compile_options(${target} PRIVATE -Wall -Wextra -Werror)
endfunction()

opencore_bridge_object(opencore_jni jni_bridge.c)
opencore_bridge_object(opencore_jvm jvm_launcher.c)
opencore_bridge_object(opencore_surface surface_bridge.c)
opencore_bridge_object(opencore_egl egl_glfw_bridge.c)
opencore_bridge_object(opencore_input input_bridge.c gamepads.c)

# Only the launcher and its internal implementation need the definition.
if(OPENCORE_EXPERIMENTAL_SURFACE_READY)
    target_compile_definitions(opencore_jvm PRIVATE OPENCORE_EXPERIMENTAL_SURFACE_READY=1)
    target_compile_definitions(opencore_surface PRIVATE OPENCORE_EXPERIMENTAL_SURFACE_READY=1)
endif()

add_library(opencore_bridge SHARED
    $<TARGET_OBJECTS:opencore_jni>
    $<TARGET_OBJECTS:opencore_jvm>
    $<TARGET_OBJECTS:opencore_surface>
    $<TARGET_OBJECTS:opencore_egl>
    $<TARGET_OBJECTS:opencore_input>
)
target_link_libraries(opencore_bridge android EGL GLESv3 log dl)

# Clean-room SDL3 C API compatibility layer for Minecraft 26.3+ (LWJGL SDL
# bindings) backed by the opencore surface/EGL/input bridge.
add_library(opencore_sdl SHARED opencore_sdl.c opencore_sdl_stubs.c gamepads_sdl.c)
target_include_directories(opencore_sdl PRIVATE ${CMAKE_CURRENT_SOURCE_DIR})
target_compile_options(opencore_sdl PRIVATE -Wall -Wextra -Werror)
target_link_libraries(opencore_sdl opencore_bridge EGL GLESv3 dl log)

# Clean-room Android GLFW C API layer for official LWJGL runtime jars
# (implements standard GLFW C ABI on top of opencore_bridge).
add_library(opencore_glfw SHARED opencore_glfw.c gamepads_glfw.c)
target_include_directories(opencore_glfw PRIVATE ${CMAKE_CURRENT_SOURCE_DIR})
target_compile_options(opencore_glfw PRIVATE -Wall -Wextra -Werror)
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

# Fastpipe guest graphics on the x86_64 test runner only.
if(ANDROID_ABI STREQUAL "x86_64")
    add_library(opencore_gl_log SHARED gl_log.c)
    target_compile_options(opencore_gl_log PRIVATE -Wall -Wextra -Werror)
    target_link_libraries(opencore_gl_log dl log)
endif()
