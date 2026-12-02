# Spec 1673 US2, #1734's shape: a sub-project installed into the build root
# itself, so Sub_DIR = <build>/lib/cmake/Sub, and the top project's own
# generated header under <build>/include. Configure, build, configure again
# (the second configure finds Sub).
cmake_minimum_required(VERSION 3.24)
project(top LANGUAGES C)
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)
include(ExternalProject)
ExternalProject_Add(sub
  SOURCE_DIR ${CMAKE_SOURCE_DIR}/sub
  INSTALL_DIR ${CMAKE_BINARY_DIR}
  CMAKE_ARGS -DCMAKE_INSTALL_PREFIX=<INSTALL_DIR>)
find_package(Sub CONFIG PATHS ${CMAKE_BINARY_DIR} NO_DEFAULT_PATH)
configure_file(config.h.in ${CMAKE_BINARY_DIR}/include/gen/config.h)
add_library(app STATIC app.c)
target_include_directories(app PRIVATE ${CMAKE_BINARY_DIR}/include)
add_dependencies(app sub)
