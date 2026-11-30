# Spec 1673 US2 positive control, TheRock's shape: the sub-project is staged in
# a dedicated directory beneath the build root, and a unit includes its headers.
cmake_minimum_required(VERSION 3.24)
project(top LANGUAGES C)
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)
include(ExternalProject)
set(SUB_STAGE ${CMAKE_BINARY_DIR}/stage/sub)
ExternalProject_Add(sub
  SOURCE_DIR ${CMAKE_SOURCE_DIR}/sub
  INSTALL_DIR ${SUB_STAGE}
  CMAKE_ARGS -DCMAKE_INSTALL_PREFIX=<INSTALL_DIR>)
find_package(Sub CONFIG PATHS ${SUB_STAGE} NO_DEFAULT_PATH)
configure_file(config.h.in ${CMAKE_BINARY_DIR}/include/gen/config.h)
add_library(app STATIC app.c)
target_include_directories(app PRIVATE ${CMAKE_BINARY_DIR}/include ${SUB_STAGE}/include)
add_dependencies(app sub)
