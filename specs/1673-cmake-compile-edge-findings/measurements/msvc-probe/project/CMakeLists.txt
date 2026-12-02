# Spec 1673 US5 (T021): one library compiled against an installed package,
# its include passed plain or as SYSTEM (PROBE_SYSTEM). The prefix lies outside
# this source directory, so a scan of the source sees a package search only.
cmake_minimum_required(VERSION 3.24)
project(msvcprobe C)
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)
option(PROBE_SYSTEM "pass the dependency's include as SYSTEM" OFF)
find_package(Dep CONFIG REQUIRED)
add_library(app STATIC app.c)
target_include_directories(app PRIVATE inc)
if(PROBE_SYSTEM)
  target_include_directories(app SYSTEM PRIVATE "${Dep_PREFIX}/include")
else()
  target_include_directories(app PRIVATE "${Dep_PREFIX}/include")
endif()
