# Spec 1673 US1: a package search the installed-library reader also records.
# `foo` is installed in-tree under sysroot/, with a version file, so the scan
# has a cmake-package-version record named `foo` and pairing absorbs the search.
cmake_minimum_required(VERSION 3.24)
project(paired LANGUAGES C)
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)
list(APPEND CMAKE_PREFIX_PATH "${CMAKE_SOURCE_DIR}/sysroot")
find_package(Foo 1.2 CONFIG REQUIRED)
add_library(app STATIC app.c)
target_link_libraries(app PRIVATE Foo::foo)
