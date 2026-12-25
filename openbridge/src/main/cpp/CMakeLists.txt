cmake_minimum_required(VERSION 3.22.1)
project(openbridge_native C)

set(CMAKE_C_STANDARD 11)
set(CMAKE_C_STANDARD_REQUIRED ON)

add_library(openbridge SHARED openbridge_bridge.c)
target_compile_options(openbridge PRIVATE -Wall -Wextra -Werror)
target_link_libraries(openbridge log)
