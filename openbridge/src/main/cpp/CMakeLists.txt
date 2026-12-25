cmake_minimum_required(VERSION 3.22.1)
project(openbridge_native C)

set(CMAKE_C_STANDARD 11)
set(CMAKE_C_STANDARD_REQUIRED ON)

# Android 15+ 16 KB page-size devices require ELF PT_LOAD alignment >= 16 KB.
add_link_options("-Wl,-z,max-page-size=16384")

add_library(openbridge SHARED openbridge_bridge.c)
target_compile_options(openbridge PRIVATE -Wall -Wextra -Werror)
target_link_libraries(openbridge log)
